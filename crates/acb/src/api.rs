//! Loopback page, one-time login and authenticated v1 endpoints.
use crate::{Page, control, service::Shared, setup};
use acb_core::{Clock, RealClock, Result, atomic, excluded, mask};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::{self, Next},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, patch, post},
};
use serde_json::{Value, json};
use std::{collections::HashMap, convert::Infallible, time::Duration};
use uuid::Uuid;

#[derive(Default)]
pub struct Auth {
    code: String,
    deadline: u64,
    cookie: String,
    csrf: String,
}
fn token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
impl Auth {
    pub fn issue(&mut self) -> String {
        self.code = token();
        self.deadline = RealClock.now_ms() + 30000;
        self.code.clone()
    }
    fn exchange(&mut self, code: &str) -> bool {
        if code.is_empty() || self.code != code || RealClock.now_ms() >= self.deadline {
            return false;
        }
        self.code.clear();
        self.cookie = token();
        self.csrf = token();
        true
    }
    fn valid(&self, h: &HeaderMap, write: bool) -> bool {
        !self.cookie.is_empty()
            && field(h, "cookie")
                .split(';')
                .any(|p| p.trim().strip_prefix("acb=") == Some(&self.cookie))
            && (!write || field(h, "x-acb-token") == self.csrf)
    }
}
fn field<'a>(h: &'a HeaderMap, k: &str) -> &'a str {
    h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("")
}
fn origin(h: &HeaderMap, port: u16, write: bool) -> bool {
    let expected = format!("127.0.0.1:{port}");
    field(h, "host") == expected
        && h.get_all("host").iter().count() == 1
        && ((!write && !h.contains_key("origin"))
            || (field(h, "origin") == format!("http://{expected}")
                && h.get_all("origin").iter().count() == 1))
}
fn err(status: StatusCode, code: &str, msg: &str) -> Response {
    (
        status,
        Json(json!({"v":1,"error":{"code":code,"message":msg}})),
    )
        .into_response()
}
fn denied() -> Response {
    err(
        StatusCode::FORBIDDEN,
        "forbidden_origin",
        "Open the board again with acb open.",
    )
}
fn login_needed() -> Response {
    err(
        StatusCode::UNAUTHORIZED,
        "not_logged_in",
        "Run acb open to sign in.",
    )
}
fn down() -> Response {
    err(
        StatusCode::SERVICE_UNAVAILABLE,
        "database_down",
        "Database unavailable. Changes are paused.",
    )
}
fn missing() -> Response {
    err(StatusCode::NOT_FOUND, "not_found", "Item not found.")
}
fn bad() -> Response {
    err(
        StatusCode::BAD_REQUEST,
        "invalid_input",
        "Check the submitted fields.",
    )
}
fn conflict() -> Response {
    err(
        StatusCode::CONFLICT,
        "already_answered",
        "This request has closed or returned to the terminal.",
    )
}
fn ok() -> Response {
    Json(json!({"v":1,"ok":true})).into_response()
}

async fn guard(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let write = !matches!(*req.method(), Method::GET | Method::HEAD);
    if !origin(req.headers(), s.port, write)
        || (req.uri().path().starts_with("/v1/") && req.uri().path().contains('%'))
    {
        return denied();
    }
    let path = req.uri().path();
    if path.starts_with("/v1/") && path != "/v1/login" {
        let auth = s.auth.lock().await;
        if !auth.valid(req.headers(), false) {
            return login_needed();
        }
        if !auth.valid(req.headers(), write) {
            return denied();
        }
    }
    if (path.starts_with("/v1/agents/")
        || path.starts_with("/v1/requests/")
        || path.starts_with("/v1/sessions/"))
        && s.waking().await
    {
        return down();
    }
    // Exclusions apply to direct links and mutations too, including already-open tabs.
    let mut parts = path.split('/');
    if let (Some(""), Some("v1"), Some(resource @ ("agents" | "sessions" | "requests")), Some(id)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
        && s.home
            .join("excluded")
            .metadata()
            .is_ok_and(|m| m.len() > 0)
    {
        let Ok(cards) = s.store.cards().await else {
            return down();
        };
        let number = id.parse::<i64>().ok();
        if cards.iter().any(|c| {
            let matches = match resource {
                "agents" => c["no"].as_i64() == number,
                "requests" => c["request"]["id"].as_i64() == number,
                _ => c["session_id"]
                    .as_str()
                    .is_some_and(|value| value.eq_ignore_ascii_case(id)),
            };
            matches && excluded(&s.home, c["cwd"].as_str().unwrap_or(""))
        }) {
            return missing();
        }
    }
    let mut r = next.run(req).await;
    for (k, v) in [
        (
            "content-security-policy",
            "default-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'",
        ),
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
    ] {
        r.headers_mut()
            .insert(k, header::HeaderValue::from_static(v));
    }
    r
}
async fn login(State(s): State<Shared>, Json(body): Json<Value>) -> Response {
    let mut auth = s.auth.lock().await;
    if !auth.exchange(body["code"].as_str().unwrap_or("")) {
        return login_needed();
    }
    let cookie = format!("acb={}; HttpOnly; SameSite=Strict; Path=/", auth.cookie);
    (
        [(header::SET_COOKIE, cookie)],
        Json(json!({"v":1,"token":auth.csrf})),
    )
        .into_response()
}
async fn stream(State(s): State<Shared>) -> impl IntoResponse {
    let rx = s.activity.subscribe();
    let generation = s.auth.lock().await.cookie.clone();
    let events = futures_util::stream::unfold(
        (rx, true, s, generation),
        |(mut rx, first, s, generation)| async move {
            if !first {
                rx.changed().await.ok()?
            }
            if s.auth.lock().await.cookie != generation {
                return None;
            }
            let id = *rx.borrow_and_update();
            Some((
                Ok::<_, Infallible>(
                    Event::default()
                        .event("reload")
                        .id(id.to_string())
                        .data("{}"),
                ),
                (rx, false, s, generation),
            ))
        },
    );
    Sse::new(events).keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
}
async fn visible_cards(s: &Shared) -> (Vec<Value>, bool) {
    if s.waking().await {
        return (vec![], true);
    }
    let (mut cards, offline) = match s.store.cards().await {
        Ok(cards) => {
            *s.cache.write().await = cards.clone();
            (cards, false)
        }
        Err(_) => (s.cache.read().await.clone(), true),
    };
    cards.retain(|c| !excluded(&s.home, c["cwd"].as_str().unwrap_or("")));
    if !offline {
        let ids = cards
            .iter()
            .filter_map(|c| c["no"].as_i64())
            .collect::<Vec<_>>();
        if let Ok(hints) = s.store.hints(&ids).await {
            for card in &mut cards {
                if let Some(h) = hints.iter().find(|h| h["no"] == card["no"]) {
                    card["stop"] = h["stop"].clone();
                    card["conflicts"] = h["conflicts"].clone();
                }
            }
        }
    }
    let config = s.config.read().await;
    let broker = s.broker.lock().await;
    for c in &mut cards {
        let adapter = c["brand"].as_str().and_then(acb_core::brands::by_id);
        c["brand_name"] = json!(adapter.map(|entry| entry.label));
        if !adapter.is_some_and(|entry| entry.controls) {
            c["can"] = json!({"answer":"no","open_terminal":"no","checkout":"no"});
            continue;
        }
        let answer = !offline
            && c["request"]["id"]
                .as_i64()
                .is_some_and(|id| broker.active(id));
        let open = !offline
            && config["terminal"]["enabled"] == true
            && if c["kind"] == "background" {
                config["sessions"]["attach"] == true && !c["request"].is_object()
            } else {
                matches!(
                    c["terminal_app"].as_str(),
                    Some("ghostty" | "Ghostty" | "Apple_Terminal")
                )
            };
        c["can"] = json!({
            "answer":if answer {"yes"} else if config["answers"]["hold_seconds"]==0 {"untested"} else {"no"},
            "open_terminal":if open {"yes"} else if config["terminal"]["enabled"]!=true {"untested"} else {"no"},
            "checkout":"untested"
        });
    }
    (cards, offline)
}
async fn board(State(s): State<Shared>) -> Response {
    let (cards, offline) = visible_cards(&s).await;
    let brands = acb_core::brands::ALL
        .iter()
        .map(|a| (a.id, a.label))
        .collect::<std::collections::BTreeMap<_, _>>();
    Json(json!({"v":1,"brands":brands,"cards":cards,"offline":offline,"token":s.auth.lock().await.csrf,"failures":*s.failures.lock().await})).into_response()
}
async fn requests(State(s): State<Shared>) -> Response {
    let (mut cards, offline) = visible_cards(&s).await;
    if offline {
        return down();
    }
    cards.retain(|c| c["request"].is_object());
    Json(json!({"v":1,"requests":cards})).into_response()
}
async fn agent(State(s): State<Shared>, Path(no): Path<i64>) -> Response {
    let (cards, offline) = visible_cards(&s).await;
    if offline {
        return down();
    }
    match cards.into_iter().find(|c| c["no"] == no) {
        Some(card) => Json(json!({"v":1,"agent":card})).into_response(),
        None => missing(),
    }
}
async fn events(
    State(s): State<Shared>,
    Path(no): Path<i64>,
    Query(q): Query<HashMap<String, i64>>,
) -> Response {
    match s
        .store
        .events(no, *q.get("before").unwrap_or(&i64::MAX))
        .await
    {
        Ok(events) => Json(json!({"v":1,"events":events})).into_response(),
        Err(_) => down(),
    }
}
async fn versions(State(s): State<Shared>, Path(no): Path<i64>) -> Response {
    match s.store.versions(no).await {
        Ok(versions) => Json(json!({"v":1,"versions":versions})).into_response(),
        Err(_) => down(),
    }
}
fn changed(s: &Shared, r: Result<bool>) -> Response {
    match r {
        Ok(true) => {
            s.changed();
            ok()
        }
        Ok(false) => missing(),
        Err(_) => down(),
    }
}
async fn seen(State(s): State<Shared>, Path(no): Path<i64>) -> Response {
    changed(&s, s.store.seen(no).await)
}
async fn ticket(
    State(s): State<Shared>,
    Path(sid): Path<String>,
    Json(b): Json<Value>,
) -> Response {
    let Some(key) = b["ticket"].as_str() else {
        return bad();
    };
    if Uuid::parse_str(&sid).is_err()
        || key.len() > 40
        || !key
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    {
        return bad();
    }
    changed(&s, s.store.ticket(&sid, key).await)
}
async fn delete(State(s): State<Shared>, Path(sid): Path<String>) -> Response {
    if Uuid::parse_str(&sid).is_err() {
        return bad();
    }
    changed(&s, s.store.delete(&sid).await)
}
async fn open(State(s): State<Shared>, Path(no): Path<i64>) -> Response {
    match control::open(&s, no).await {
        Ok(()) => ok(),
        Err(_) => err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "not_possible_here",
            "Could not verify a unique terminal. Return to the session manually.",
        ),
    }
}
pub(crate) async fn answer(
    State(s): State<Shared>,
    Path(id): Path<i64>,
    Json(b): Json<Value>,
) -> Response {
    let outcome = match b["answer"].as_str() {
        Some("allow") => "allowed",
        Some("deny") => "denied",
        _ => return bad(),
    };
    let reason = b["message"].as_str().unwrap_or("");
    if reason.len() > 4096 {
        return bad();
    }
    let mut updated = Value::Null;
    if outcome == "allowed" {
        let Ok(cards) = s.store.cards().await else {
            return down();
        };
        if let Some(card) = cards
            .iter()
            .find(|c| c["request"]["id"] == id && c["brand"] == "claude_code")
        {
            let req = &card["request"];
            if matches!(
                req["tool"].as_str(),
                Some("AskUserQuestion" | "ExitPlanMode")
            ) {
                updated = req["detail"]["input"].clone();
                if req["tool"] == "AskUserQuestion" {
                    let Some(questions) = updated["questions"].as_array() else {
                        return bad();
                    };
                    let mut answers = json!({});
                    for q in questions {
                        let Some(key) = q["question"].as_str() else {
                            return bad();
                        };
                        let Some(label) = b["answers"][key].as_str() else {
                            return bad();
                        };
                        if !q["options"]
                            .as_array()
                            .is_some_and(|opts| opts.iter().any(|o| o["label"] == label))
                        {
                            return bad();
                        }
                        answers[key] = json!(label);
                    }
                    updated["answers"] = answers;
                }
            }
        }
    }
    let Some(tx) = s.broker.lock().await.take(id) else {
        return conflict();
    };
    let mut audit = json!({"by":"you","where":"board","request":id,"message":reason});
    mask(&mut audit);
    let reply = match s.store.answer(id, outcome, &audit).await {
        Ok(true) => {
            if tx
                .send(json!({"v":1,"decision":b["answer"],"message":reason,"updatedInput":updated}))
                .is_ok()
            {
                ok()
            } else {
                conflict()
            }
        }
        Ok(false) => conflict(),
        Err(_) => down(),
    };
    s.changed();
    reply
}
async fn dismiss(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    match s
        .store
        .answer(
            id,
            "dismissed",
            &json!({"by":"you","where":"board","request":id}),
        )
        .await
    {
        Ok(true) => {
            s.changed();
            ok()
        }
        Ok(false) => conflict(),
        Err(_) => down(),
    }
}
async fn health(State(s): State<Shared>) -> Response {
    let h = setup::health(&s.home, s.store.ready().await);
    Json(json!({"v":1,"health":h,"failures":*s.failures.lock().await})).into_response()
}
async fn settings(State(s): State<Shared>) -> Response {
    Json(json!({"v":1,"settings":*s.config.read().await})).into_response()
}
async fn update(State(s): State<Shared>, Json(b): Json<Value>) -> Response {
    let mut cfg = s.config.write().await;
    let mut next = cfg.clone();
    let Some(after) = b["notify"]["after_seconds"]
        .as_u64()
        .filter(|n| *n <= 86400)
    else {
        return bad();
    };
    let Some(paths) = b["excluded"].as_array() else {
        return bad();
    };
    let mut list = vec![];
    for path in paths {
        let Some(p) = path
            .as_str()
            .filter(|p| p.starts_with('/') && !p.contains(['\n', '\r']))
        else {
            return bad();
        };
        list.push(p)
    }
    next["excluded"] = json!(list);
    next["notify"]["after_seconds"] = json!(after);
    for k in ["quiet_start", "quiet_end"] {
        if !b["notify"][k].is_null() {
            let Some(h) = b["notify"][k].as_u64().filter(|h| *h < 24) else {
                return bad();
            };
            next["notify"][k] = json!(h);
        }
    }
    let Ok(toml) = toml::to_string(&next) else {
        return bad();
    };
    if atomic(&s.home.join("excluded"), list.join("\n").as_bytes()).is_err()
        || atomic(&s.home.join("config.toml"), toml.as_bytes()).is_err()
    {
        return err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "settings",
            "Could not save settings.",
        );
    }
    *cfg = next;
    s.changed();
    ok()
}
async fn page(uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("v1/") {
        return missing();
    }
    let (file, mime) = if path.starts_with("assets/") {
        (
            path,
            if path.ends_with(".css") {
                "text/css"
            } else {
                "text/javascript"
            },
        )
    } else {
        ("index.html", "text/html; charset=utf-8")
    };
    match Page::get(file) {
        Some(data) => ([(header::CONTENT_TYPE, mime)], data.data.into_owned()).into_response(),
        None => missing(),
    }
}
async fn launch_options(State(s): State<Shared>) -> Response {
    Json(crate::launch::options(&s.home, &*s.config.read().await)).into_response()
}
async fn launch(State(s): State<Shared>, Json(b): Json<Value>) -> Response {
    if s.config.read().await["terminal"]["enabled"] != true {
        return err(
            StatusCode::FORBIDDEN,
            "disabled",
            "Terminal launch is disabled.",
        );
    }
    if s.waking().await || !s.store.ready().await {
        return down();
    }
    match crate::launch::start(&s, &b).await {
        Ok(id) => (
            StatusCode::ACCEPTED,
            Json(json!({"v":1,"launch_id":id.to_string()})),
        )
            .into_response(),
        Err(e) => err(StatusCode::BAD_REQUEST, "launch", &e.to_string()),
    }
}
async fn conversations(State(s): State<Shared>, Query(q): Query<HashMap<String, i64>>) -> Response {
    conversation(State(s), Path("page".into()), Json(json!(q))).await
}
async fn conversation(
    State(s): State<Shared>,
    Path(op): Path<String>,
    Json(b): Json<Value>,
) -> Response {
    if s.waking().await {
        return down();
    }
    match crate::workspace::human(&s, &op, b).await {
        Ok(reply) if reply["error"].is_object() => {
            (StatusCode::CONFLICT, Json(reply)).into_response()
        }
        Ok(reply) => Json(reply).into_response(),
        Err(_) => bad(),
    }
}
async fn workspace(State(s): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let (cards, offline) = visible_cards(&s).await;
    if offline {
        return down();
    }
    let visible = cards
        .iter()
        .filter_map(|c| c["no"].as_i64())
        .collect::<Vec<_>>();
    match s.store.work_page(&visible, &json!(q)).await {
        Ok(mut data) => {
            data["v"] = json!(1);
            Json(data).into_response()
        }
        Err(_) => down(),
    }
}
async fn protection(State(s): State<Shared>) -> Response {
    let (cards, offline) = visible_cards(&s).await;
    if offline {
        return down();
    }
    let visible = cards
        .iter()
        .filter_map(|c| c["no"].as_i64())
        .collect::<Vec<_>>();
    let Ok(mut page) = s.store.work_page(&visible, &json!({})).await else {
        return down();
    };
    let Ok(actions) = acb_core::checkout::catalog() else {
        return down();
    };
    let home = s.home.clone();
    let Ok(hooks) = tokio::task::spawn_blocking(move || setup::hooks(&home)).await else {
        return down();
    };
    let brands = acb_core::brands::ALL
        .iter()
        .map(|b| json!({"id":b.id,"label":b.label,"controls":b.controls}))
        .collect::<Vec<_>>();
    let cfg = s.config.read().await;
    Json(json!({"v":1,"actions":actions,"brands":brands,"hooks":hooks,
        "evidence":page["protection"].take(),"exemptions":page["exemptions"].take(),
        "wait_seconds":crate::service::number(&cfg,"checkout","wait_seconds",90).min(530),
        "messages":cfg["checkout"]["messages"]==true,"typing":cfg["checkout"]["typing"]==true && cfg["terminal"]["enabled"]==true})).into_response()
}
async fn mutate_work(
    State(s): State<Shared>,
    Path(op): Path<String>,
    Json(mut b): Json<Value>,
) -> Response {
    if s.waking().await {
        return down();
    }
    if !b.is_object() {
        return bad();
    }
    if op.starts_with("delivery.") || op.starts_with("hook.") || op.starts_with("chat.") {
        return denied();
    }
    if matches!(op.as_str(), "prompt.send" | "rule.add" | "exemption.add") {
        let (cards, offline) = visible_cards(&s).await;
        if offline
            || !cards
                .iter()
                .any(|c| c["no"] == b["id"] && c["can"]["checkout"] != "no")
        {
            return missing();
        }
    }
    mask(&mut b);
    if op == "draft.changes"
        && b["note"].as_str().is_none_or(|note| {
            note.contains("[masked]")
                || note.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
        })
    {
        return bad();
    }
    if op == "rule.add"
        && b["action"]
            .as_str()
            .is_none_or(|v| v.contains("[masked]") || v.chars().any(char::is_control))
    {
        return bad();
    }
    match s.store.work(None, &op, &b).await {
        Ok(mut reply) => {
            reply["v"] = json!(1);
            if reply["error"].is_object() {
                return (StatusCode::CONFLICT, Json(reply)).into_response();
            }
            s.changed();
            Json(reply).into_response()
        }
        Err(_) => bad(),
    }
}
async fn resume(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    mutate_work(State(s), Path("task.resume".into()), Json(json!({"id":id}))).await
}
async fn stop(State(s): State<Shared>, Json(b): Json<Value>) -> Response {
    mutate_work(State(s), Path("chain.stop".into()), Json(b)).await
}
pub async fn listen(s: Shared) -> Result<()> {
    let app = Router::new()
        .route("/v1/login", post(login))
        .route("/v1/board", get(board))
        .route("/v1/protection", get(protection))
        .route("/v1/launch", get(launch_options).post(launch))
        .route("/v1/workspace", get(conversations))
        .route("/v1/workspace/{op}", post(conversation))
        .route("/v1/work", get(workspace))
        .route("/v1/work/{op}", post(mutate_work))
        .route("/v1/tasks", get(workspace))
        .route("/v1/tasks/{id}/resume", post(resume))
        .route("/v1/chains/stop", post(stop))
        .route("/v1/tickets", get(workspace))
        .route("/v1/chains", get(workspace))
        .route("/v1/search", get(workspace))
        .route("/v1/catch-up", get(workspace))
        .route("/v1/stream", get(stream))
        .route("/v1/agents/{no}", get(agent))
        .route("/v1/agents/{no}/events", get(events))
        .route("/v1/agents/{no}/versions", get(versions))
        .route("/v1/agents/{no}/seen", post(seen))
        .route("/v1/agents/{no}/open", post(open))
        .route("/v1/requests", get(requests))
        .route("/v1/requests/{id}/answer", post(answer))
        .route("/v1/requests/{id}/dismiss", post(dismiss))
        .route("/v1/sessions/{id}", patch(ticket).delete(delete))
        .route("/v1/health", get(health))
        .route("/v1/settings", get(settings).put(update))
        .fallback(get(page))
        .layer(DefaultBodyLimit::max(65536))
        .layer(middleware::from_fn_with_state(s.clone(), guard))
        .with_state(s.clone());
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, s.port)).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn require_host_origin_login_and_token() {
        let mut h = HeaderMap::new();
        let mut a = Auth::default();
        assert!(!origin(&h, 7420, true));
        h.insert("host", "127.0.0.1:7420".parse().unwrap());
        h.insert("origin", "https://invalid.example".parse().unwrap());
        assert!(!origin(&h, 7420, false));
        h.insert("origin", "http://127.0.0.1:7420".parse().unwrap());
        assert!(origin(&h, 7420, true));
        assert!(!a.valid(&h, false));
        let code = a.issue();
        assert!(!a.exchange("bad"));
        assert!(a.exchange(&code));
        assert!(!a.exchange(&code));
        h.insert("cookie", format!("acb={}", a.cookie).parse().unwrap());
        assert!(a.valid(&h, false));
        assert!(!a.valid(&h, true));
        h.insert("x-acb-token", a.csrf.parse().unwrap());
        assert!(a.valid(&h, true));
        h.insert("host", "other:7420".parse().unwrap());
        assert!(!origin(&h, 7420, true));
    }
}
