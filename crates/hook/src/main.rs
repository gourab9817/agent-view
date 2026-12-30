//! Synchronous transport only. No local approvals, database access or async runtime.
use acb_core::{Clock, RealClock, Result, excluded, home, macos, mask, spool};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::Path,
    time::Duration,
};
use uuid::Uuid;

fn send(dir: &Path, event: &Value, wait: u64) -> Result<Value> {
    // Channel credentials exist only in the wire copy. Never spool this envelope.
    let mut socket = UnixStream::connect(dir.join("run/acb.sock"))?;
    let mut wire = event.clone();
    if event["brand"] == "claude_code"
        && dir.join("run/messages-enabled").is_file()
        && macos::peer(socket.as_raw_fd())
            .and_then(macos::process)
            .is_some_and(|(_, _, name)| name == "acb")
        && let (Ok(path), Ok(token)) = (
            env::var("CLAUDE_CODE_MESSAGING_SOCKET"),
            env::var("CLAUDE_CODE_MESSAGING_TOKEN"),
        )
    {
        wire["channel"] = json!({"path":path,"token":token});
    }
    let body = serde_json::to_vec(&wire)?;
    // Configure once before sending. Darwin can reject setsockopt after
    // the peer closes even when the complete reply is already buffered.
    socket.set_read_timeout(Some(Duration::from_millis(wait.min(1000))))?;
    socket.set_write_timeout(Some(Duration::from_millis(30)))?;
    write!(
        socket,
        "POST /v1/hook/{} HTTP/1.1\r\nHost: local\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        event["brand"].as_str().ok_or("brand")?,
        body.len()
    )?;
    socket.write_all(&body)?;
    read_reply(&mut socket, wait, event["wait_checkout"] == true)
}
fn read_reply(socket: &mut UnixStream, wait: u64, checkout: bool) -> Result<Value> {
    const INTERIM: &[u8] = b"HTTP/1.1 102 Processing\r\n\r\n";
    let start = RealClock.now_ms();
    let mut budget = wait;
    let mut response = vec![];
    let mut buf = [0; 4096];
    loop {
        let left = budget.saturating_sub(RealClock.now_ms().saturating_sub(start));
        if left == 0 {
            return Err("hook deadline reached".into());
        }
        let n = match socket.read(&mut buf) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            result => result?,
        };
        if n == 0 {
            break;
        }
        response.extend_from_slice(&buf[..n]);
        if response.len() > 65536 {
            return Err("oversized reply".into());
        }
        if checkout && budget == wait && response.starts_with(INTERIM) {
            response.drain(..INTERIM.len());
            budget = 540000;
        }
    }
    let (headers, data) = std::str::from_utf8(&response)?
        .split_once("\r\n\r\n")
        .ok_or("no response")?;
    let length = headers
        .lines()
        .find_map(|l| l.strip_prefix("Content-Length: ")?.parse::<usize>().ok());
    if !headers.starts_with("HTTP/1.1 200 ") || length != Some(data.len()) {
        return Err("incomplete hook reply".into());
    }
    Ok(serde_json::from_str(data)?)
}
fn repository(cwd: &Path) -> (Option<std::path::PathBuf>, Option<String>) {
    for path in cwd.ancestors() {
        let dot = path.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&dot) else {
            continue;
        };
        if meta.is_file() {
            // Linked worktrees have a gitfile. Never follow its arbitrary target in a hook.
            let branch =
                acb_core::worktree::metadata(path).and_then(|dir| acb_core::worktree::head(&dir));
            return (Some(path.to_owned()), branch);
        }
        if !meta.is_dir() {
            break;
        }
        let branch = acb_core::worktree::head(&dot);
        return (Some(path.to_owned()), branch);
    }
    (None, None)
}
fn run(brand: &str, denied: &mut bool) -> Result<()> {
    let mut input: Value = serde_json::from_reader(io::stdin().take(1024 * 1024))?;
    let pre = input["hook_event_name"] == "PreToolUse";
    if pre
        && (input["tool_name"].as_str().is_none_or(str::is_empty) || input["tool_input"].is_null())
    {
        *denied = true;
        return Ok(());
    }
    if *denied && !pre {
        return Ok(());
    }
    if pre && acb_core::brands::by_id(brand).is_some_and(|b| b.controls) {
        let actions = acb_core::checkout::actions(&input);
        *denied = !actions.is_empty();
        if actions.iter().any(|a| a == "denied") {
            return Ok(());
        }
    }
    let dir = home()?;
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
    let (repo_path, branch) = repository(Path::new(cwd));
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
    if pre && *denied {
        event["wait_checkout"] = json!(true);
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
        Ok(reply) if pre => {
            if reply["decision"] == "deny" {
                *denied = true;
            }
            if reply["v"] == 1
                && reply["decision"] == "release"
                && RealClock.now_ms().saturating_sub(at) < 540000
            {
                *denied = false;
            }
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
            // Setup tags pre-tool invocations so unreadable or oversized input cannot
            // silently skip the policy. Other events retain their silent fallback.
            let mut denied = env::args().nth(2).as_deref() == Some("--pre");
            let _ = run(brand, &mut denied);
            if denied {
                println!(
                    "{}",
                    json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"Action blocked. Check the board and wait for approval. Do not try another route."}})
                );
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linked_worktree_stops_the_search_at_its_own_root() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap()
            .join(Uuid::new_v4().to_string());
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join(".git"), "gitdir: ignored").unwrap();
        assert_eq!(repository(&dir.join("src")), (Some(dir.clone()), None));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn interim_response_is_not_an_approval() {
        let interim = "HTTP/1.1 102 Processing\r\n\r\n";
        let release = r#"{"v":1,"decision":"release"}"#;
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{release}",
            release.len()
        );
        for (data, ok) in [
            (interim.to_owned(), false),
            (format!("{interim}{reply}"), true),
            (format!("{reply}x"), false),
        ] {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            server.write_all(data.as_bytes()).unwrap();
            drop(server);
            let result = read_reply(&mut client, 100, true);
            assert_eq!(result.is_ok(), ok, "{result:?}");
        }
        let (mut client, _server) = UnixStream::pair().unwrap();
        client
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        assert!(read_reply(&mut client, 20, true).is_err());
    }
}
