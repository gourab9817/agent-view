//! Deliver fixed notices only. Approval and prompt pickup are separate operations.
use crate::{control, service::Shared};
use acb_core::{Clock, RealClock, Result, excluded, macos};
use serde_json::{Value, json};
use std::{fs, os::fd::AsRawFd, path::Path, time::Duration};
use tokio::{
    io::AsyncWriteExt,
    net::UnixStream,
    time::{sleep, timeout},
};

#[derive(Clone)]
pub struct Channel {
    path: String,
    token: String,
    pid: i32,
    birth: i64,
}

pub async fn capture(s: &Shared, raw: &mut Value) {
    let channel = raw["channel"].take();
    let cfg = s.config.read().await;
    if raw["brand"] != "claude_code"
        || (cfg["checkout"]["messages"] != true && cfg["workspace"]["messages"] != true)
    {
        return;
    }
    let Some(key) = raw["input"]["session_id"].as_str() else {
        return;
    };
    let mut channels = s.channels.lock().await;
    if raw["input"]["hook_event_name"] == "SessionEnd" {
        channels.remove(key);
        return;
    }
    if let (Some(path), Some(token), Some(pid), Some(birth)) = (
        channel["path"].as_str(),
        channel["token"].as_str(),
        raw["pid"].as_i64(),
        raw["birth"].as_i64(),
    ) && Path::new(path).is_absolute()
        && !token.is_empty()
        && token.len() <= 4096
    {
        if channels.len() >= 256 {
            channels
                .retain(|_, c| macos::process(c.pid).is_some_and(|(_, born, _)| born == c.birth));
        }
        if channels.len() < 256 {
            channels.insert(
                key.to_owned(),
                Channel {
                    path: path.into(),
                    token: token.into(),
                    pid: pid as i32,
                    birth,
                },
            );
        }
    }
}

pub fn clear(s: &Shared) -> bool {
    fs::read_dir(s.home.join("spool")).is_ok_and(|mut entries| {
        entries.all(|e| e.is_ok_and(|e| e.path().extension().is_none_or(|ext| ext != "json")))
    })
}

fn notice(id: i64, changes: bool) -> String {
    if changes {
        format!(
            "Changes requested for draft D{id}. Read the review note before submitting a revision."
        )
    } else {
        format!("Draft D{id} may be tried again. Retry the identical action once through checkout.")
    }
}

async fn message(c: &Channel, text: &str) -> Option<&'static str> {
    let mut socket = UnixStream::connect(&c.path).await.ok()?;
    if macos::peer(socket.as_raw_fd()) != Some(c.pid)
        || !macos::process(c.pid).is_some_and(|(_, birth, _)| birth == c.birth)
    {
        return None;
    }
    let auth = json!({"type":"auth","token":c.token});
    let body = json!({"type":"user","message":{"role":"user","content":text}});
    Some(
        if socket
            .write_all(format!("{auth}\n{body}\n").as_bytes())
            .await
            .is_ok()
        {
            "message"
        } else {
            "uncertain"
        },
    )
}

// TTY and message text are separate argv values. Never type a draft body, a
// command, or user-entered review text. Refuse ambiguous tabs in the same script.
const TERMINAL: &str = r#"on run argv
set targetTTY to item 1 of argv
set promptText to item 2 of argv
tell application "Terminal"
 set hits to 0
 repeat with w in windows
  repeat with t in tabs of w
   if tty of t is targetTTY then
    set hits to hits + 1
    set pane to t
   end if
  end repeat
 end repeat
 if hits is not 1 then error "Ambiguous tab"
 if tty of pane is not targetTTY then error "Changed tab"
 do script promptText in pane
end tell
end run"#;
const GHOSTTY: &str = r#"on run argv
set targetTTY to item 1 of argv
set promptText to item 2 of argv
tell application "Ghostty"
 set panes to every terminal whose tty is targetTTY
 if (count of panes) is not 1 then error "Ambiguous pane"
 set pane to item 1 of panes
 if tty of pane is not targetTTY then error "Changed pane"
 input text promptText to pane
 send key "enter" to pane
end tell
end run"#;

fn unique(rows: &[Value], row: &Value, field: &str) -> bool {
    !row[field].is_null()
        && rows
            .iter()
            .filter(|other| other[field] == row[field])
            .count()
            == 1
}
async fn send(s: &Shared, claim: &Value, id: i64, section: &str) -> Result<&'static str> {
    if claim["root"] != true || claim["active"] != true {
        return Ok("manual");
    }
    let cfg = s.config.read().await;
    let channel = cfg[section]["messages"] == true;
    let typing = cfg[section]["typing"] == true && cfg["terminal"]["enabled"] == true;
    if !channel && !typing {
        return Ok("manual");
    }
    let rows = s.store.sessions().await?;
    let Some(row) = rows.iter().find(|r| r["id"] == claim["session"]) else {
        return Ok("manual");
    };
    let Some(pid) = row["pid"].as_i64().and_then(|p| i32::try_from(p).ok()) else {
        return Ok("manual");
    };
    let Some((actual, birth, brand)) = macos::agent(pid) else {
        return Ok("manual");
    };
    if actual != pid
        || row["birth"] != birth
        || row["brand"] != brand
        || !unique(&rows, row, "pid")
        || excluded(&s.home, row["cwd"].as_str().unwrap_or(""))
        || !clear(s)
    {
        return Ok("manual");
    }
    let text = if section == "workspace" {
        format!(
            "A workspace prompt is ready. Run acb chat take {id} and follow its instructions. Report the final result with acb chat reply {id} and the body option. If pickup fails stop."
        )
    } else {
        notice(id, claim["state"] == "changes_requested")
    };
    if channel
        && brand == "claude_code"
        && let Some(key) = row["session"].as_str()
        && let Some(c) = s.channels.lock().await.get(key).cloned()
        && (c.pid, c.birth) == (pid, birth)
        && let Some(via) = message(&c, &text).await
    {
        return Ok(via);
    }
    if typing
        && claim["idle"] == true
        && row["kind"] == "terminal"
        && unique(&rows, row, "tty")
        && let Some(tty) = row["tty"].as_str()
        && macos::tty(pid).as_deref() == Some(tty)
        && clear(s)
    {
        let script = match row["term"].as_str() {
            Some("Apple_Terminal") => TERMINAL,
            Some("ghostty" | "Ghostty") => GHOSTTY,
            _ => return Ok("manual"),
        };
        return Ok(
            if control::script_args(script, &[tty, &text]).await.is_ok() {
                "typed"
            } else {
                "uncertain"
            },
        );
    }
    Ok("manual")
}

pub async fn flush(s: &Shared) -> Result<()> {
    let batch = s.store.work(None, "delivery.queue", &json!({})).await?;
    if batch["changed"].as_u64().is_some_and(|n| n > 0) {
        s.changed();
    }
    for item in batch["items"].as_array().ok_or("Missing delivery queue")? {
        let (Some(no), Some(id)) = (item["no"].as_i64(), item["id"].as_i64()) else {
            continue;
        };
        let _guard = s.ingest.lock().await;
        if s.waking().await || !clear(s) {
            break;
        }
        if excluded(&s.home, item["cwd"].as_str().unwrap_or(""))
            || s.waiting
                .lock()
                .await
                .get(&id)
                .is_some_and(|&t| t > RealClock.now_ms())
        {
            continue;
        }
        let claim = s.store.work(Some(no), "delivery.claim", item).await?;
        if claim["id"] != id {
            continue;
        }
        let via = match timeout(Duration::from_secs(2), send(s, &claim, id, "checkout")).await {
            Ok(Ok(via)) => via,
            _ => "uncertain",
        };
        let mut finish = item.clone();
        finish["via"] = json!(via);
        s.store.work(Some(no), "delivery.finish", &finish).await?;
        s.changed();
    }
    Ok(())
}
async fn workspace(s: &Shared) -> Result<()> {
    let enabled = {
        let cfg = s.config.read().await;
        cfg["workspace"]["messages"] == true
            || (cfg["workspace"]["typing"] == true && cfg["terminal"]["enabled"] == true)
    };
    if !enabled || s.activity.receiver_count() == 0 {
        return Ok(());
    }
    let queue = s.store.work(None, "chat.ready", &json!({})).await?;
    for item in queue["items"].as_array().ok_or("No workspace queue")? {
        let (Some(no), Some(id)) = (item["no"].as_i64(), item["id"].as_i64()) else {
            continue;
        };
        let _guard = s.ingest.lock().await;
        if s.waking().await || !clear(s) || s.activity.receiver_count() == 0 {
            break;
        }
        if excluded(&s.home, item["cwd"].as_str().unwrap_or("")) {
            continue;
        }
        let claim = s.store.work(Some(no), "chat.wake", item).await?;
        if claim["id"] != id {
            continue;
        }
        let via = match timeout(Duration::from_secs(2), send(s, &claim, id, "workspace")).await {
            Ok(Ok(via)) => via,
            _ => "uncertain",
        };
        s.store
            .work(None, "chat.notified", &json!({"id":id,"via":via}))
            .await?;
        s.changed();
    }
    Ok(())
}
pub async fn watch(s: Shared) -> Result<()> {
    loop {
        sleep(Duration::from_secs(1)).await;
        flush(&s).await?;
        workspace(&s).await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_fixed_text_and_unique_targets() {
        let row = json!({"tty":"example","pid":2});
        assert!(unique(std::slice::from_ref(&row), &row, "tty"));
        assert!(!unique(&[row.clone(), row.clone()], &row, "tty"));
        assert!(!unique(&[row.clone(), row.clone()], &row, "pid"));
        for changes in [true, false] {
            let text = notice(12, changes);
            assert!(text.contains("D12") && !text.chars().any(char::is_control));
        }
    }
    #[tokio::test]
    async fn synthetic_channel_pins_peer_and_sends_one_notice() {
        use tokio::{io::AsyncReadExt, net::UnixListener};
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let path = dir.join(uuid::Uuid::new_v4().simple().to_string());
        let server = UnixListener::bind(&path).unwrap();
        let pid = std::process::id() as i32;
        let mut c = Channel {
            path: path.to_string_lossy().into(),
            token: "fixture".into(),
            pid,
            birth: macos::process(pid).unwrap().1,
        };
        for valid in [true, false] {
            let task = async {
                let (mut stream, _) = server.accept().await.unwrap();
                let mut text = String::new();
                stream.read_to_string(&mut text).await.unwrap();
                text
            };
            let (via, wire) = tokio::join!(message(&c, "fixture notice"), task);
            if valid {
                assert_eq!(via, Some("message"));
                assert_eq!(wire.lines().count(), 2);
                assert!(wire.contains("fixture notice"));
            } else {
                assert!(via.is_none() && wire.is_empty());
            }
            c.birth += 1;
        }
        fs::remove_file(path).unwrap();
    }
}
