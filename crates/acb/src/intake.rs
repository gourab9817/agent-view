//! Local-only hook transport. Acknowledge after durable storage or a committed decision.
use crate::{
    context,
    service::{Shared, number},
};
use acb_core::{Clock, RealClock, Result, excluded, macos, mask, spool};
use serde_json::{Value, json};
use std::{
    fs,
    os::{
        fd::AsRawFd,
        unix::fs::{FileTypeExt, PermissionsExt},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    time::{sleep, timeout},
};

pub async fn listen(s: Shared) -> Result<()> {
    let path = s.home.join("run/acb.sock");
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_socket()) {
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    loop {
        let (stream, _) = listener.accept().await?;
        let s = s.clone();
        tokio::spawn(async move {
            if handle(s, stream).await.is_err() {
                eprintln!("Rejected or interrupted hook request")
            }
        });
    }
}
async fn request(stream: &mut UnixStream) -> Result<(String, Value)> {
    let mut reader = BufReader::new(stream.take(1_052_672));
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    let path = line
        .trim()
        .strip_prefix("POST ")
        .and_then(|l| l.strip_suffix(" HTTP/1.1"))
        .ok_or("bad request")?
        .to_owned();
    let mut length = None;
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Err("short headers".into());
        }
        if line == "\r\n" {
            break;
        }
        if let Some(n) = line.strip_prefix("Content-Length: ") {
            length = Some(n.trim().parse::<usize>()?)
        }
    }
    let mut bytes = vec![
        0;
        length
            .filter(|n| *n <= 1_048_576)
            .ok_or("oversized input")?
    ];
    reader.read_exact(&mut bytes).await?;
    Ok((path, serde_json::from_slice(&bytes)?))
}
async fn respond(stream: &mut UnixStream, reply: &Value) -> Result<()> {
    let body = serde_json::to_vec(reply)?;
    stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).as_bytes()).await?;
    stream.write_all(&body).await?;
    stream.shutdown().await?;
    Ok(())
}
async fn handle(s: Shared, mut stream: UnixStream) -> Result<()> {
    let peer = macos::peer(stream.as_raw_fd()).ok_or("unverified socket")?;
    let (path, raw) = timeout(Duration::from_secs(2), request(&mut stream)).await??;
    if path == "/launch-input" {
        if !macos::human_cli(peer) {
            return Err("human terminal required".into());
        }
        let key = raw["key"].as_str().ok_or("missing key")?;
        let prompt = s
            .prompts
            .lock()
            .await
            .take(key, RealClock.now_ms())
            .ok_or("expired launch")?;
        return respond(&mut stream, &json!({"prompt":prompt})).await;
    }
    if path == "/open" {
        if !macos::human_cli(peer) {
            return Err("agent cannot log in".into());
        }
        let code = s.auth.lock().await.issue();
        return respond(&mut stream, &json!({"code":code,"port":s.port})).await;
    }
    if path == "/v1/agent/work" {
        let reply = if let Some((pid, birth, brand)) = macos::agent(peer) {
            crate::work::agent(&s,pid,birth,&brand,&raw).await.unwrap_or_else(|_|json!({"v":1,"error":{"code":"invalid","message":"Check command fields or service health."}}))
        } else {
            json!({"v":1,"error":{"code":"unknown_agent","message":"Run inside a monitored session."}})
        };
        return respond(&mut stream, &reply).await;
    }
    let none = json!({"v":1,"decision":"none"});
    let Some((pid, birth, brand)) = macos::agent(peer) else {
        return respond(&mut stream, &none).await;
    };
    if path != format!("/v1/hook/{brand}")
        || raw["brand"] != brand
        || raw["pid"] != pid
        || raw["birth"] != birth
    {
        eprintln!("Rejected mismatched hook identity");
        return respond(&mut stream, &none).await;
    }
    receive(s, stream, raw).await
}
// Release only a matching, committed publication. Ordinary tools retain the
// existing run-stop check. Spool replay has no path to a release decision.
async fn before_tool(s: &Shared, no: i64, event: &Value) -> Result<Value> {
    let denied = json!({"v":1,"decision":"deny"});
    if s.waking().await {
        return Ok(denied);
    }
    let actions = event["checkout"].as_array().ok_or("No policy result")?;
    if actions.is_empty() {
        let gate = s.store.work(Some(no), "gate", &json!({})).await?;
        return Ok(if gate["blocked"] == false {
            json!({"v":1,"decision":"none"})
        } else {
            denied
        });
    }
    let detail = &event["detail"];
    if actions.iter().any(|v| v == "denied")
        || detail.to_string().contains("[masked]")
        || detail["input"].is_null()
    {
        return Ok(denied);
    }
    let names = actions.iter().filter_map(Value::as_str).collect::<Vec<_>>();
    let mut body = json!({"tool":detail["tool"],"input":detail["input"]});
    let mut request = json!({"tool":detail["tool"],"action":names.join(", "),"call":detail["tool_use_id"],
        "destination":format!("{} · {}",event["cwd"].as_str().unwrap_or(""),event["branch"].as_str().unwrap_or("no branch"))});
    if names
        .iter()
        .any(|name| name.starts_with("git.") || *name == "github.pr_merge")
    {
        let (version, files) = crate::work::checkout_snapshot(event).await?;
        request["version"] = json!(version);
        body["files"] = json!(files);
    }
    request["body"] = json!(serde_json::to_string_pretty(&body)?);
    mask(&mut request);
    if request.to_string().contains("[masked]") {
        return Ok(denied);
    }
    let result = s.store.work(Some(no), "hook.checkout", &request).await?;
    Ok(
        if result["decision"] == "release" && result["publication"].is_number() {
            json!({"v":1,"decision":"release"})
        } else {
            denied
        },
    )
}

pub(crate) async fn receive(s: Shared, mut stream: UnixStream, mut raw: Value) -> Result<()> {
    let none = json!({"v":1,"decision":"none"});
    if excluded(&s.home, raw["input"]["cwd"].as_str().unwrap_or("")) {
        return respond(&mut stream, &none).await;
    }
    mask(&mut raw["input"]);
    let mut event = acb_adapters::adapt(&raw)?;
    let pre = event["type"] == "tool.started";
    let answered = event["type"] == "permission.asked";
    let hold = number(&*s.config.read().await, "answers", "hold_seconds", 0).min(540);
    let hold = if s.activity.receiver_count() == 0
        || s.waking().await
        || event["detail"]["input"].to_string().contains("[masked]")
    {
        0
    } else {
        hold
    };
    let end = RealClock.now_ms() + hold * 1000;
    if answered && hold > 0 {
        event["deadline"] = json!(end);
    }
    if !pre && !answered && event["type"] != "context.compacting" {
        spool(&s.home.join("spool"), &raw)?;
        return respond(&mut stream, &none).await;
    }
    let serial = s.ingest.lock().await;
    let file = spool(&s.home.join("spool"), &raw)?;
    let result = match s.store.record(&event).await {
        Ok(v) => v,
        Err(_) => return respond(&mut stream, &none).await,
    };
    fs::remove_file(file)?;
    if result["refused"] == true {
        eprintln!("Rejected event from another session");
        return respond(&mut stream, &none).await;
    }
    if pre {
        let mut reply = json!({"v":1,"decision":"deny"});
        if let Some(no) = result["no"].as_i64()
            && let Ok(Ok(value)) =
                timeout(Duration::from_millis(2400), before_tool(&s, no, &event)).await
        {
            reply = value;
        }
        s.changed();
        return respond(&mut stream, &reply).await;
    }
    if answered
        && hold > 0
        && let (Some(no), Some(id)) = (result["no"].as_i64(), result["request"].as_i64())
    {
        let decision = s
            .store
            .work(Some(no), "rule.match", &json!({"id":id}))
            .await?;
        if decision["decision"].is_string() {
            s.changed();
            return respond(&mut stream, &decision).await;
        }
    }
    if !answered && context::capture(&s, &event, &result).await.is_err() {
        eprintln!("Compaction snapshot could not be saved");
    }
    if let Some(id) = result["request"].as_i64().filter(|_| hold > 0) {
        let rx = s.broker.lock().await.register(id);
        drop(serial);
        s.changed();
        let mut closed = [0u8; 1];
        let reply = tokio::select! {
        r=rx=>r.unwrap_or(none),
        _=stream.read(&mut closed)=>none,
        _=s.activity.closed()=>none,
        _=sleep(Duration::from_millis(end.saturating_sub(RealClock.now_ms())))=>none
        };
        s.broker.lock().await.cancel(id);
        s.changed();
        return respond(&mut stream, &reply).await;
    }
    s.changed();
    respond(&mut stream, &none).await
}
pub async fn drain(s: Shared) -> Result<()> {
    let dir = s.home.join("spool");
    loop {
        let mut files = fs::read_dir(&dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect::<Vec<_>>();
        files.sort();
        for file in files {
            let _serial = s.ingest.lock().await;
            if !file.exists() {
                continue;
            }
            let parsed = (|| -> Result<Value> {
                if !fs::symlink_metadata(&file)?.is_file() {
                    return Err("bad spool entry".into());
                }
                let mut raw: Value = serde_json::from_slice(&fs::read(&file)?)?;
                let key = raw["event_key"].as_str().ok_or("missing event key")?;
                uuid::Uuid::parse_str(key)?;
                raw["at"].as_u64().ok_or("missing timestamp")?;
                mask(&mut raw["input"]);
                let mut event = acb_adapters::adapt(&raw)?;
                event["deadline"] = Value::Null;
                Ok(event)
            })();
            let Ok(event) = parsed else {
                fs::rename(&file, file.with_extension("invalid"))?;
                continue;
            };
            if !excluded(&s.home, event["cwd"].as_str().unwrap_or("")) {
                let result = s.store.record(&event).await?;
                if result["refused"] == true {
                    eprintln!("Rejected mismatched session in spool");
                }
                if context::capture(&s, &event, &result).await.is_err() {
                    eprintln!("Transcript unavailable or excluded");
                }
            }
            fs::remove_file(&file)?;
            s.changed();
        }
        sleep(Duration::from_millis(100)).await;
    }
}
