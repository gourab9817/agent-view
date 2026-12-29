//! Synchronous transport only. No local approvals, database access or async runtime.
use acb_core::{Clock, RealClock, Result, excluded, home, macos, mask, spool};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};
use uuid::Uuid;

fn send(dir: &Path, event: &Value, wait: u64) -> Result<Value> {
    let body = serde_json::to_vec(event)?;
    let mut socket = UnixStream::connect(dir.join("run/acb.sock"))?;
    socket.set_write_timeout(Some(Duration::from_millis(30)))?;
    socket.set_read_timeout(Some(Duration::from_millis(wait)))?;
    write!(
        socket,
        "POST /v1/hook/{} HTTP/1.1\r\nHost: local\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        event["brand"].as_str().ok_or("brand")?,
        body.len()
    )?;
    socket.write_all(&body)?;
    let mut response = String::new();
    socket.take(65536).read_to_string(&mut response)?;
    let (_, data) = response.split_once("\r\n\r\n").ok_or("no response")?;
    Ok(serde_json::from_str(data)?)
}
fn run(brand: &str) -> Result<()> {
    let dir = home()?;
    let mut input: Value = serde_json::from_reader(io::stdin().take(1024 * 1024))?;
    let cwd = input["cwd"].as_str().ok_or("missing cwd")?;
    if excluded(&dir, cwd) {
        return Ok(());
    }
    let Some((pid, birth, actual)) = macos::agent(std::process::id() as i32) else {
        return Ok(());
    };
    if actual != brand {
        return Ok(());
    }
    let mut repo = None;
    let mut branch = None;
    if let Some(path) = Path::new(cwd).ancestors().find(|p| p.join(".git").is_dir()) {
        repo = Some(path);
        if let Ok(s) = std::fs::read_to_string(path.join(".git/HEAD")) {
            branch = s.trim().strip_prefix("ref: refs/heads/").map(str::to_owned)
        }
    }
    let repo_path = repo.map(Path::to_owned);
    let pre = input["hook_event_name"] == "PreToolUse";
    let permission = input["hook_event_name"] == "PermissionRequest";
    let compact = input["hook_event_name"] == "PreCompact";
    let at = RealClock.now_ms();
    mask(&mut input);
    let mut event = json!({"brand":brand,"input":input,"pid":pid,"birth":birth,"event_key":Uuid::new_v4().to_string(),"at":at,
 "term":env::var("TERM_PROGRAM").ok(),"tty":macos::tty(pid),"repo":repo_path.as_ref().and_then(|p|p.file_name()?.to_str()),"repo_path":repo_path,"branch":branch});
    if event["input"]["hook_event_name"] == "SessionStart"
        && let (Ok(id), Ok(preset)) = (env::var("ACB_LAUNCH_ID"), env::var("ACB_PRESET"))
        && let Ok(id) = Uuid::parse_str(&id)
        && preset.len() <= 80
        && preset
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        event["launch_id"] = json!(id.to_string());
        event["preset"] = json!(preset);
    }
    let wait = if permission {
        540000
    } else if pre {
        3000
    } else if compact {
        5000
    } else {
        40
    };
    match send(&dir, &event, wait) {
        Ok(reply) if pre && reply["decision"] == "deny" => {
            println!(
                "{}",
                json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"Run stopped. Check the board."}})
            );
        }
        Ok(reply)
            if permission
                && RealClock.now_ms().saturating_sub(at) < 540000
                && matches!(reply["decision"].as_str(), Some("allow" | "deny")) =>
        {
            let mut decision = json!({"behavior":reply["decision"]});
            if brand == "claude_code"
                && reply["decision"] == "allow"
                && reply["updatedInput"].is_object()
            {
                decision["updatedInput"] = reply["updatedInput"].clone();
            }
            if reply["decision"] == "deny" {
                decision["message"] = reply["message"].clone()
            }
            println!(
                "{}",
                json!({"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":decision}})
            );
        }
        Err(_) => {
            event["offline"] = json!(true);
            spool(&dir.join("spool"), &event)?;
        }
        _ => {}
    }
    Ok(())
}
fn main() {
    match env::args().nth(1).as_deref() {
        Some("version") => println!("acb-hook {}", env!("CARGO_PKG_VERSION")),
        Some(brand) if acb_core::brands::by_id(brand).is_some() => {
            let _ = run(brand);
        }
        _ => {}
    }
}
