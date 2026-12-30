//! Session liveness, exact terminal focus and local notifications.
use crate::service::{Shared, number};
use acb_core::{Clock, RealClock, Result, excluded, macos, sleep_gap};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    process::Command,
    time::{sleep, timeout},
};
use uuid::Uuid;

const TERMINAL: &str = r#"on run argv
set targetTTY to item 1 of argv
tell application "Terminal"
 set hits to 0
 repeat with w in windows
  repeat with t in tabs of w
   if tty of t is targetTTY then
    set hits to hits + 1
    set win to w
    set pane to t
   end if
  end repeat
 end repeat
 if hits is not 1 then error "Ambiguous tab"
 if tty of pane is not targetTTY then error "Tab changed"
 set selected tab of win to pane
 set index of win to 1
 activate
end tell
end run"#;
const GHOSTTY: &str = r#"on run argv
set targetTTY to item 1 of argv
tell application "Ghostty"
 set matches to every terminal whose tty is targetTTY
 if (count of matches) is not 1 then error "Ambiguous terminal"
 focus (item 1 of matches)
 activate
end tell
end run"#;
const ATTACH: &str = r#"on run argv
tell application "Terminal"
 do script "claude attach " & quoted form of (item 1 of argv)
 activate
end tell
end run"#;
const NOTIFY: &str = r#"on run argv
display notification (item 1 of argv) with title "Agent Control Board"
end run"#;
pub(crate) async fn script(source: &str, arg: &str) -> Result<()> {
    script_args(source, &[arg]).await
}
pub(crate) async fn script_args(source: &str, args: &[&str]) -> Result<()> {
    let result = timeout(
        Duration::from_secs(8),
        Command::new("/usr/bin/osascript")
            .kill_on_drop(true)
            .args(["-e", source, "--"])
            .args(args)
            .output(),
    )
    .await??;
    if !result.status.success() {
        return Err("macOS denied the action or no unique match".into());
    }
    Ok(())
}
fn live(row: &Value) -> bool {
    row["pid"]
        .as_i64()
        .and_then(|pid| macos::process(pid as i32))
        .is_some_and(|(_, birth, _)| row["birth"] == birth)
}
pub async fn open(s: &Shared, no: i64) -> Result<()> {
    if s.config.read().await["terminal"]["enabled"] != true {
        return Err("terminal control untested".into());
    }
    let card = s
        .store
        .cards()
        .await?
        .into_iter()
        .find(|c| c["no"] == no)
        .ok_or("card missing")?;
    if !card["brand"]
        .as_str()
        .and_then(acb_core::brands::by_id)
        .is_some_and(|v| v.controls)
    {
        return Err("watch-only session".into());
    }
    let row = s
        .store
        .sessions()
        .await?
        .into_iter()
        .find(|r| r["id"] == card["session_id"])
        .ok_or("closed")?;
    if excluded(&s.home, row["cwd"].as_str().unwrap_or("")) {
        return Err("excluded".into());
    }
    if row["kind"] == "background" {
        if s.config.read().await["sessions"]["attach"] != true || card["request"].is_object() {
            return Err("watch only".into());
        }
        let id = row["background"]
            .as_str()
            .filter(|v| {
                !v.is_empty()
                    && !v.starts_with('-')
                    && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            .ok_or("invalid id")?;
        let rows = list_background().await?;
        if !attachable(&rows, id, row["cwd"].as_str().unwrap_or("")) {
            return Err("background session changed".into());
        }
        return script(ATTACH, id).await;
    }
    if !live(&row) {
        return Err("process has gone".into());
    }
    let tty = row["tty"]
        .as_str()
        .filter(|t| t.starts_with("/dev/ttys"))
        .ok_or("TTY unavailable")?;
    let pid = row["pid"].as_i64().ok_or("Missing terminal process")? as i32;
    if macos::tty(pid).as_deref() != Some(tty) {
        return Err("Terminal changed".into());
    }
    match row["term"].as_str() {
        Some("Apple_Terminal") => script(TERMINAL, tty).await,
        Some("ghostty" | "Ghostty") => script(GHOSTTY, tty).await,
        _ => Err("unknown terminal".into()),
    }
}
fn attachable(rows: &[Value], id: &str, cwd: &str) -> bool {
    let mut matches = rows.iter().filter(|r| r["id"] == id);
    matches.next().is_some_and(|r| {
        r["cwd"] == cwd && matches!(r["state"].as_str(), Some("working" | "blocked" | "stopped"))
    }) && matches.next().is_none()
}
async fn list_background() -> Result<Vec<Value>> {
    let output = timeout(
        Duration::from_secs(5),
        Command::new("claude")
            .kill_on_drop(true)
            .args(["agents", "--json"])
            .output(),
    )
    .await??;
    if !output.status.success() {
        return Err("background listing failed".into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}
async fn background(s: &Shared) -> Result<()> {
    let rows = list_background().await?;
    for row in &rows {
        let Some(cwd) = row["cwd"].as_str() else {
            continue;
        };
        if excluded(&s.home, cwd) {
            continue;
        }
        let Some(id) = row["id"].as_str() else {
            continue;
        };
        if rows.iter().filter(|other| other["id"] == id).count() != 1 {
            continue;
        }
        let state = match row["state"].as_str() {
            Some("working") => "working",
            Some("blocked") => "idle",
            Some("done") => "finished",
            Some("failed") => "failed",
            Some("stopped") => "idle",
            _ => "unknown",
        };
        let e = json!({"event_key":Uuid::new_v4().to_string(),"brand":"claude_code","background":id,"session":row["session_id"].as_str().unwrap_or(id),"state":state,"cwd":cwd,"at":RealClock.now_ms(),"type":"background"});
        s.store.record(&e).await?;
        s.changed();
    }
    Ok(())
}
pub async fn discover(s: Shared) -> Result<()> {
    loop {
        if s.config.read().await["sessions"]["background"] == true {
            background(&s).await?
        }
        sleep(Duration::from_secs(10)).await;
    }
}
pub async fn reconcile(s: Shared) -> Result<()> {
    let mut last = 0;
    loop {
        let now = (RealClock.now_ms(), RealClock.awake_ms());
        let gap = sleep_gap(*s.last_check.read().await, now);
        let woke = gap >= 10000;
        if woke {
            s.broker.lock().await.retain(&[]);
            s.cache.write().await.clear();
            s.changed();
            s.store
                .sleep((now.0 - gap) as f64 / 1000.0, now.0 as f64 / 1000.0)
                .await?;
        }
        let expired = s.store.expire(woke).await?;
        if expired || !s.broker.lock().await.is_empty() {
            let ids = s
                .store
                .cards()
                .await?
                .iter()
                .filter_map(|c| c["request"]["id"].as_i64())
                .collect::<Vec<_>>();
            s.broker.lock().await.retain(&ids);
            if expired {
                s.changed()
            }
        }
        let interval =
            number(&*s.config.read().await, "sessions", "check_seconds", 10).clamp(1, 10) * 1000;
        if woke || now.0.saturating_sub(last) >= interval {
            last = now.0;
            for r in s.store.sessions().await? {
                if r["kind"] == "terminal"
                    && !live(&r)
                    && let (Some(id), Some(pid)) = (r["id"].as_str(), r["pid"].as_i64())
                    && s.store.gone(id, pid as i32).await?
                {
                    s.changed()
                }
            }
        }
        *s.last_check.write().await = now;
        if woke {
            s.changed()
        }
        sleep(Duration::from_secs(1)).await;
    }
}
pub async fn notify(s: Shared) -> Result<()> {
    loop {
        sleep(Duration::from_secs(1)).await;
        let cfg = s.config.read().await.clone();
        let after = number(&cfg, "notify", "after_seconds", 30).min(86400) as i32;
        let start = cfg["notify"]["quiet_start"].as_u64();
        let end = cfg["notify"]["quiet_end"].as_u64();
        if let (Some(a), Some(b)) = (start, end)
            && a != b
        {
            let h = macos::hour(RealClock.now_ms() / 1000);
            if if a < b {
                h >= a && h < b
            } else {
                h >= a || h < b
            } {
                continue;
            }
        }
        let mut alerts = vec![];
        for row in s.store.notifications(after).await? {
            if excluded(&s.home, row["cwd"].as_str().unwrap_or("")) {
                continue;
            }
            let mut body = format!("Agent A{} needs your attention.", row["agent"]);
            if cfg["notify"]["show_text"] == true {
                body.push_str(
                    &row["detail"]
                        .to_string()
                        .chars()
                        .take(180)
                        .collect::<String>(),
                )
            }
            alerts.push(body);
        }
        if alerts.len() > 1 {
            script(
                NOTIFY,
                &format!("{} agents need your attention.", alerts.len()),
            )
            .await?;
        } else if let Some(body) = alerts.first() {
            script(NOTIFY, body).await?
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attachment_needs_one_live_match_in_the_recorded_folder() {
        let row = json!({"id":"bg","state":"working","cwd":"/sample"});
        assert!(attachable(std::slice::from_ref(&row), "bg", "/sample"));
        assert!(!attachable(std::slice::from_ref(&row), "bg", "/other"));
        assert!(!attachable(&[row.clone(), row], "bg", "/sample"));
        assert!(!attachable(
            &[json!({"id":"bg","state":"done","cwd":"/sample"})],
            "bg",
            "/sample"
        ));
    }
}
