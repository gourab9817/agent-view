// Disposable PostgreSQL only. Enter after peer verification, with an in-process fake hook.
use crate::{
    api, intake,
    service::{Service, Shared},
};
use acb_core::{Clock, RealClock};
use axum::{
    Json,
    extract::{Path, State},
};
use serde_json::{Value, json};
use tokio::{
    io::AsyncReadExt,
    net::UnixStream,
    time::{Duration, timeout},
};
use uuid::Uuid;

fn event(s: &Shared, brand: &str, kind: &str) -> Value {
    let mut raw = acb_testkit::fake_event(brand, kind);
    raw["input"]["cwd"] = json!(s.home);
    raw["at"] = json!(RealClock.now_ms());
    raw["event_key"] = json!(Uuid::new_v4().to_string());
    raw["pid"] = json!(std::process::id());
    raw["birth"] = json!(1700000000000000i64);
    raw
}
async fn record(s: &Shared, raw: &Value) -> Value {
    s.store
        .record(&acb_adapters::adapt(raw).unwrap())
        .await
        .unwrap()
}
async fn permission(s: &Shared, brand: &str, choice: &str) {
    let (mut client, server) = UnixStream::pair().unwrap();
    let mut input = event(s, brand, "PermissionRequest");
    input["input"]["tool_name"] = json!("Bash");
    input["input"]["tool_input"] = json!({"command":"echo test"});
    let mut rx = s.activity.subscribe();
    let task = tokio::spawn(intake::receive(s.clone(), server, input));
    timeout(Duration::from_secs(3), rx.changed())
        .await
        .unwrap()
        .unwrap();
    let cards = s.store.cards().await.unwrap();
    let card = cards
        .iter()
        .find(|c| c["brand"] == brand && c["request"].is_object())
        .unwrap();
    let id = card["request"]["id"].as_i64().unwrap();
    assert_eq!(card["column"], "waiting_for_response");
    assert!(s.broker.lock().await.active(id));
    assert!(s.store.notifications(30).await.unwrap().is_empty());
    // The container clock may trail the host clock that stamped the event.
    let due = timeout(Duration::from_secs(3), async {
        loop {
            let rows = s.store.notifications(0).await.unwrap();
            if !rows.is_empty() {
                break rows;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(due.len(), 1);
    assert!(s.store.notifications(0).await.unwrap().is_empty());
    let submit = || {
        api::answer(
            State(s.clone()),
            Path(id),
            Json(
                json!({"answer":if choice=="deny"{"deny"}else{"allow"},"message":"Use a new branch"}),
            ),
        )
    };
    match choice {
        "terminal" => {
            record(s, &event(s, brand, "PostToolUse")).await;
            s.broker.lock().await.cancel(id);
        }
        "expired" => {
            assert!(s.store.expire(true).await.unwrap());
            s.broker.lock().await.cancel(id);
        }
        _ => assert_eq!(submit().await.status(), 200),
    }
    task.await.unwrap().unwrap();
    let mut text = String::new();
    client.read_to_string(&mut text).await.unwrap();
    let response: Value = serde_json::from_str(text.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(
        response["decision"],
        if matches!(choice, "allow" | "deny") {
            choice
        } else {
            "none"
        }
    );
    if choice == "deny" {
        assert_eq!(response["message"], "Use a new branch");
    }
    assert_eq!(submit().await.status(), 409);
}

// A simulated browser and hook share a socket. No terminal or external account.
async fn held_socket(s: &Shared, brand: &str, root: i64) {
    let _board = s.activity.subscribe();
    for action in ["approve", "timeout", "disconnect", "changes"] {
        let (mut client, server) = UnixStream::pair().unwrap();
        let mut raw = event(s, brand, "PreToolUse");
        raw["input"]["tool_name"] = json!("mcp__jira__transition");
        raw["input"]["tool_input"] = json!({"issue":"DEMO","status":action});
        raw["input"]["tool_use_id"] = json!(action);
        raw["wait_checkout"] = json!(true);
        raw["channel"] = json!({"path":"/fixture","token":"do-not-retain"});
        s.config.write().await["checkout"]["wait_seconds"] =
            json!(if action == "timeout" { 1 } else { 8 });
        let task = tokio::spawn(intake::receive(s.clone(), server, raw));
        let mut header = [0; 27];
        timeout(Duration::from_secs(4), client.read_exact(&mut header))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(&header, b"HTTP/1.1 102 Processing\r\n\r\n");
        let drafts = s
            .store
            .work(Some(root), "draft.list", &json!({}))
            .await
            .unwrap();
        let draft = &drafts["drafts"][0];
        assert_eq!(draft["state"], "held");
        if action == "disconnect" {
            drop(client);
            timeout(Duration::from_secs(2), task)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            assert!(s.waiting.lock().await.is_empty());
            continue;
        }
        if action == "approve" {
            assert_eq!(
                s.store.work(None, "draft.approve", draft).await.unwrap()["ok"],
                true
            );
            s.changed();
        } else if action == "changes" {
            let mut request = draft.clone();
            request["note"] = json!("Please correct status");
            assert_eq!(
                s.store.work(None, "draft.changes", &request).await.unwrap()["ok"],
                true
            );
            s.changed();
        }
        timeout(Duration::from_secs(4), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let mut text = String::new();
        client.read_to_string(&mut text).await.unwrap();
        let reply: Value = serde_json::from_str(text.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            reply["decision"],
            if action == "approve" {
                "release"
            } else {
                "deny"
            }
        );
        if action == "approve" {
            let mut receipt = event(s, brand, "PostToolUse");
            receipt["input"]["tool_name"] = json!("mcp__jira__transition");
            receipt["input"]["tool_use_id"] = json!(action);
            record(s, &receipt).await;
        }
        crate::delivery::flush(s).await.unwrap();
        let page = s.store.work_page(&[root], &json!({})).await.unwrap();
        let current = &page["drafts"][0];
        assert!(!page.to_string().contains("do-not-retain"));
        if action == "approve" {
            assert_eq!(current["go_ahead_via"], "in_time");
        }
        if action == "changes" {
            assert_eq!(current["delivery"], "manual");
        }
        if action == "timeout" {
            assert_eq!(current["state"], "held");
        }
    }
}

async fn checkout(s: &Shared, brand: &str, root: i64) {
    let attempt = |call: &'static str, body: &'static str| async move {
        let (mut client, server) = UnixStream::pair().unwrap();
        let mut raw = event(s, brand, "PreToolUse");
        raw["input"]["tool_name"] = json!("mcp__slack__post_message");
        raw["input"]["tool_input"] = json!({"text":body,"channel":"fixture"});
        raw["input"]["tool_use_id"] = json!(call);
        intake::receive(s.clone(), server, raw).await.unwrap();
        let mut text = String::new();
        client.read_to_string(&mut text).await.unwrap();
        serde_json::from_str::<Value>(text.split_once("\r\n\r\n").unwrap().1).unwrap()
    };
    assert_eq!(attempt("hold", "original").await["decision"], "deny");
    let drafts = s
        .store
        .work(Some(root), "draft.list", &json!({}))
        .await
        .unwrap();
    let draft = &drafts["drafts"][0];
    assert_eq!(draft["state"], "held");
    assert_eq!(draft["action"], "slack.message");
    assert_eq!(
        s.store.work(None, "draft.approve", draft).await.unwrap()["ok"],
        true
    );
    assert_eq!(
        attempt("masked", "token=syntheticsecret").await["decision"],
        "deny"
    );
    assert_eq!(attempt("release", "original").await["decision"], "release");
    assert_eq!(attempt("duplicate", "original").await["decision"], "deny");
    let mut post = event(s, brand, "PostToolUse");
    post["input"]["tool_name"] = json!("mcp__slack__post_message");
    post["input"]["tool_use_id"] = json!("release");
    record(s, &post).await;
    let page = s.store.work_page(&[root], &json!({})).await.unwrap();
    assert_eq!(page["drafts"][0]["outcome"], "published");
    assert_eq!(attempt("changed", "edited").await["decision"], "deny");
}

#[tokio::test]
#[ignore = "run only from tests/storage.mjs with a disposable database"]
async fn local_round_trip() {
    let home = acb_core::home().unwrap();
    assert!(home.join("simulation-only").is_file());
    let s = Service::new(home).unwrap();
    s.config.write().await["answers"]["hold_seconds"] = json!(20);
    for brand in ["claude_code", "codex"] {
        let mut start = event(&s, brand, "SessionStart");
        start["branch"] = json!("ABC-123-trial");
        let root = record(&s, &start).await["no"].as_i64().unwrap();
        assert_eq!(record(&s, &start).await, json!({}));
        let mut impostor = event(&s, brand, "SessionStart");
        impostor["pid"] = json!(9);
        assert_eq!(record(&s, &impostor).await["refused"], true);
        let command = json!({"op":"status","data":{"agent":999}});
        let pid = std::process::id() as i32;
        let status = crate::work::agent(&s, pid, 1700000000000000, brand, &command)
            .await
            .unwrap();
        assert_eq!(status["agent"], format!("A{root}"));
        assert!(
            crate::work::agent(&s, pid, 0, brand, &command)
                .await
                .unwrap()["error"]
                .is_object()
        );
        assert!(
            crate::work::agent(
                &s,
                pid,
                1700000000000000,
                brand,
                &json!({"op":"draft.approve","data":{}})
            )
            .await
            .unwrap()["error"]
                .is_object()
        );
        for id in ["reviewer", "tester"] {
            let mut child = event(&s, brand, "SubagentStart");
            child["input"]["agent_id"] = json!(id);
            child["input"]["agent_type"] = json!(id);
            record(&s, &child).await;
        }
        let cards = s.store.cards().await.unwrap();
        assert_eq!(
            cards
                .iter()
                .filter(|c| c["parent"] == format!("A{root}"))
                .count(),
            2
        );
        for choice in ["deny", "allow", "terminal", "expired"] {
            permission(&s, brand, choice).await
        }
        let mut q = event(&s, brand, "Stop");
        q["input"]["last_assistant_message"] = json!("Which option should I use?");
        let rid = record(&s, &q).await["request"].as_i64().unwrap();
        assert!(
            s.store
                .answer(rid, "dismissed", &json!({"where":"board"}))
                .await
                .unwrap()
        );
        assert!(!s.store.answer(rid, "allowed", &json!({})).await.unwrap());
        checkout(&s, brand, root).await;
        held_socket(&s, brand, root).await;
        let mut compact = event(&s, brand, "PreCompact");
        let dir = s.home.join(if brand == "codex" {
            "codex-transcripts"
        } else {
            "claude-transcripts"
        });
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.jsonl");
        std::fs::write(
            &path,
            "{\"type\":\"assistant\",\"text\":\"token=syntheticsecret\"}\n",
        )
        .unwrap();
        compact["input"]["transcript_path"] = json!(path);
        let (_reader, server) = UnixStream::pair().unwrap();
        intake::receive(s.clone(), server, compact).await.unwrap();
        let versions = s.store.versions(root).await.unwrap();
        assert_eq!(versions[0]["name"], format!("A{root}.v1"));
        assert_eq!(versions[0]["complete"], true);
        let refs = crate::work::agent(
            &s,
            pid,
            1700000000000000,
            brand,
            &json!({"op":"view.versions","data":{}}),
        )
        .await
        .unwrap();
        assert!(
            refs["versions"]
                .as_array()
                .unwrap()
                .contains(&versions[0]["name"])
        );
        let history = crate::work::agent(
            &s,
            pid,
            1700000000000000,
            brand,
            &json!({"op":"context.get","data":{"id":root,"number":1}}),
        )
        .await
        .unwrap();
        assert!(history["text"].is_string() && history.to_string().len() <= 500);
        let timeline = s.store.events(root, i64::MAX).await.unwrap();
        for action in [
            "request.allowed",
            "request.denied",
            "request.answered",
            "request.expired",
            "request.dismissed",
        ] {
            assert!(timeline.iter().any(|e| e["type"] == action), "{action}");
        }
    }
    http_round_trip(&s).await;
}

// Drive the real HTTP parser and login middleware without opening a browser.
async fn http(port: u16, method: &str, path: &str, headers: &str, body: &str) -> String {
    use tokio::io::AsyncWriteExt;
    let mut stream = tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    let req = format!(
        "{method} /v1/{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut response = String::new();
    timeout(Duration::from_secs(5), stream.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    response
}
async fn http_round_trip(s: &Shared) {
    let task = tokio::spawn(api::listen(s.clone()));
    for _ in 0..100 {
        if tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, s.port))
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await
    }
    let code = s.auth.lock().await.issue();
    let body = json!({"code":code}).to_string();
    let login = http(s.port, "POST", "login", "", &body).await;
    assert!(login.starts_with("HTTP/1.1 200"));
    assert!(
        http(s.port, "POST", "login", "", &body)
            .await
            .starts_with("HTTP/1.1 401")
    );
    let cookie = login
        .lines()
        .find_map(|l| l.strip_prefix("set-cookie: "))
        .unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
    let header = format!("Cookie: {}\r\n", cookie.split(';').next().unwrap());
    let board = http(s.port, "GET", "board", &header, "").await;
    assert!(board.starts_with("HTTP/1.1 200"));
    let data: Value = serde_json::from_str(board.split_once("\r\n\r\n").unwrap().1).unwrap();
    let first = &data["cards"][0];
    assert!(first["can"]["answer"].is_string());
    let protection = http(s.port, "GET", "protection", &header, "").await;
    assert!(
        protection.starts_with("HTTP/1.1 200")
            && protection.contains("git.commit")
            && protection.contains("unmanaged")
    );
    assert!(
        http(s.port, "POST", "work/exemption.add", &header, "{}")
            .await
            .starts_with("HTTP/1.1 403")
    );
    assert!(
        http(s.port, "POST", "workspace/post", &header, "{}")
            .await
            .starts_with("HTTP/1.1 403")
    );
    let seen = format!("agents/{}/seen", first["no"]);
    assert!(
        http(s.port, "POST", &seen, &header, "{}")
            .await
            .starts_with("HTTP/1.1 403")
    );
    let token = data["token"].as_str().unwrap();
    let header = format!("{header}X-Acb-Token: {token}\r\n");
    assert!(
        http(s.port, "POST", &seen, &header, "{}")
            .await
            .starts_with("HTTP/1.1 200")
    );
    for op in [
        "delivery.queue",
        "hook.checkout",
        "delivery.finish",
        "chat.ready",
        "chat.take",
        "chat.post",
        "chat.page",
    ] {
        assert!(
            http(s.port, "POST", &format!("work/{op}"), &header, "{}")
                .await
                .starts_with("HTTP/1.1 403")
        );
    }
    for brand in acb_core::brands::ALL.iter().filter(|b| !b.controls) {
        assert_eq!(data["brands"][brand.id], brand.label);
        for kind in ["SessionStart", "UserPromptSubmit", "Stop"] {
            let mut fixture = event(s, brand.id, kind);
            fixture["branch"] = json!("ABC-123");
            record(s, &fixture).await;
        }
        let page = http(s.port, "GET", "board", &header, "").await;
        let payload: Value = serde_json::from_str(page.split_once("\r\n\r\n").unwrap().1).unwrap();
        let card = payload["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["brand"] == brand.id)
            .unwrap();
        assert_eq!(card["brand_name"], brand.label);
        assert_eq!(card["execution"], "finished");
        assert_eq!(card["can"]["answer"], "no");
        assert_eq!(card["ticket"], "ABC-123");
        let body = json!({"id":card["no"],"body":"blocked"}).to_string();
        assert!(
            http(s.port, "POST", "work/prompt.send", &header, &body)
                .await
                .starts_with("HTTP/1.1 404")
        );
        let result = crate::work::agent(s, 0, 0, brand.id, &json!({"op":"status"}))
            .await
            .unwrap();
        assert_eq!(result["error"]["code"], "watch_only");
    }
    let disabled = http(s.port, "POST", "launch", &header, "{}").await;
    assert!(disabled.starts_with("HTTP/1.1 403"));
    let mut launched = event(s, "codex", "SessionStart");
    launched["input"]["session_id"] = json!("launched");
    launched["launch_id"] = json!(Uuid::new_v4().to_string());
    launched["preset"] = json!("qa");
    let id = record(s, &launched).await["no"].clone();
    let cards = s.store.cards().await.unwrap();
    let card = cards.iter().find(|c| c["no"] == id).unwrap();
    assert_eq!(card["launch_id"], launched["launch_id"]);
    assert_eq!(card["name"], "qa");
    assert_eq!(card["origin"], "prebuilt");
    let created = http(
        s.port,
        "POST",
        "work/task.add",
        &header,
        r#"{"ticket":"ABC-123","role":"qa","title":"Smoke"}"#,
    )
    .await;
    assert!(created.starts_with("HTTP/1.1 200"));
    let board = http(s.port, "GET", "tasks", &header, "").await;
    assert!(board.starts_with("HTTP/1.1 200") && board.contains("Smoke"));
    workspace_round_trip(s, &header).await;
    let settings = json!({"excluded":[s.home],"notify":{"after_seconds":30}}).to_string();
    assert!(
        http(s.port, "PUT", "settings", &header, &settings)
            .await
            .starts_with("HTTP/1.1 200")
    );
    assert!(
        http(s.port, "POST", &seen, &header, "{}")
            .await
            .starts_with("HTTP/1.1 404")
    );
    let hidden = http(s.port, "GET", "workspace", &header, "").await;
    assert!(!hidden.contains("Private review request"));
    task.abort();
}

async fn workspace_round_trip(s: &Shared, header: &str) {
    let body = json!({"body":"token=fake-credential","nonce":Uuid::new_v4().to_string()});
    for invalid in [
        body,
        json!({"visible":[1]}),
        json!({"body":"injected","demo_reply":"fake"}),
    ] {
        assert!(
            http(
                s.port,
                "POST",
                "workspace/post",
                header,
                &invalid.to_string()
            )
            .await
            .starts_with("HTTP/1.1 400")
        );
    }
    let parse = |response: String| -> Value {
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap()
    };
    let demo = json!({"body":"\\support prepare a client request","nonce":Uuid::new_v4().to_string(),"demo":true});
    let sample = parse(http(s.port, "POST", "workspace/post", header, &demo.to_string()).await);
    let detail = parse(
        http(
            s.port,
            "GET",
            &format!("workspace?thread={}", sample["thread"]),
            header,
            "",
        )
        .await,
    );
    assert!(
        detail["turns"][0]["reply"]
            .as_str()
            .unwrap()
            .contains("example.invalid")
    );
    let second = json!({"thread":sample["thread"],"expected":0,"nonce":Uuid::new_v4().to_string(),"body":"Follow up"});
    let again = parse(
        http(
            s.port,
            "POST",
            "workspace/post",
            header,
            &second.to_string(),
        )
        .await,
    );
    assert_eq!(again["thread"], sample["thread"]);
    let disabled =
        json!({"body":"Only a simulation","start":true,"nonce":Uuid::new_v4().to_string()});
    assert!(
        http(
            s.port,
            "POST",
            "workspace/post",
            header,
            &disabled.to_string()
        )
        .await
        .starts_with("HTTP/1.1 409")
    );
    let mut start = event(s, "claude_code", "SessionStart");
    start["input"]["session_id"] = json!("workspace-fake");
    start["pid"] = json!(7654321);
    let root = record(s, &start).await["no"].clone();
    let msg =
        json!({"body":"Private review request","nonce":Uuid::new_v4().to_string(),"agent":root});
    let result = parse(http(s.port, "POST", "workspace/post", header, &msg.to_string()).await);
    let turn = result["turn"].as_i64().unwrap();
    let path = format!("workspace?thread={}", result["thread"]);
    for (op, body) in [
        ("chat.take", ""),
        ("chat.update", "Working"),
        ("chat.reply", "Ready for review"),
    ] {
        let input = json!({"op":op,"data":{"id":turn,"body":body}});
        let reply = crate::work::agent(s, 7654321, 1700000000000000, "claude_code", &input)
            .await
            .unwrap();
        if op == "chat.take" {
            assert_eq!(reply["body"], "Private review request");
        } else {
            assert_eq!(reply["ok"], true);
        }
    }
    let detail = parse(http(s.port, "GET", &path, header, "").await);
    assert_eq!(detail["turns"][0]["reply"], "Ready for review");
    let stale = json!({"thread":result["thread"],"expected":0,"body":"Wrong destination","nonce":Uuid::new_v4().to_string()});
    assert!(
        http(s.port, "POST", "workspace/post", header, &stale.to_string())
            .await
            .starts_with("HTTP/1.1 409")
    );
    let second = json!({"thread":result["thread"],"expected":root,"body":"Second prompt","nonce":Uuid::new_v4().to_string()});
    let sent = parse(
        http(
            s.port,
            "POST",
            "workspace/post",
            header,
            &second.to_string(),
        )
        .await,
    );
    let next = sent["turn"].as_i64().unwrap();
    let mut tool = event(s, "claude_code", "PreToolUse");
    tool["pid"] = json!(7654321);
    tool["input"] = json!({"session_id":"workspace-fake","cwd":s.home,"tool_name":"Bash","tool_input":{"command":format!("acb chat take {next}")},"hook_event_name":"PreToolUse","prompt_id":"fixture-turn"});
    record(s, &tool).await;
    let input = json!({"op":"chat.take","data":{"id":next}});
    let reply = crate::work::agent(s, 7654321, 1700000000000000, "claude_code", &input)
        .await
        .unwrap();
    assert_eq!(reply["body"], "Second prompt");
    let mut stop = event(s, "claude_code", "Stop");
    stop["pid"] = json!(7654321);
    stop["input"] = json!({"session_id":"workspace-fake","cwd":s.home,"hook_event_name":"Stop","prompt_id":"fixture-turn","last_assistant_message":"Native reply"});
    record(s, &stop).await;
    let detail = parse(http(s.port, "GET", &path, header, "").await);
    assert_eq!(detail["turns"][1]["reply"], "Native reply");
    assert!(
        http(s.port, "POST", "workspace/take", header, "{}")
            .await
            .starts_with("HTTP/1.1 400")
    );
}
