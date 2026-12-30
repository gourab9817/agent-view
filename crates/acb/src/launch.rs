// New terminal launches only. The command never contains the prompt.
use crate::{control, service::Shared};
use acb_core::{Clock, RealClock, Result, excluded, redact};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path};
use uuid::Uuid;

const TERMINAL: &str = r#"on run argv
set commandLine to item 1 of argv
tell application "Terminal"
 do script commandLine
 activate
end tell
end run"#;
const GHOSTTY: &str = r#"on run argv
set commandLine to item 1 of argv
tell application "Ghostty"
 set cfg to new surface configuration
 set win to new window with configuration cfg
 set pane to terminal 1 of selected tab of win
 input text commandLine to pane
 send key "enter" to pane
 activate
end tell
end run"#;

#[derive(Default)]
pub struct Pending(HashMap<String, (u64, String)>);
impl Pending {
    fn put(&mut self, key: &str, prompt: &str, now: u64) {
        self.0.retain(|_, (end, _)| *end > now);
        self.0
            .insert(key.to_owned(), (now + 60_000, prompt.to_owned()));
    }
    pub fn take(&mut self, key: &str, now: u64) -> Option<String> {
        self.0
            .remove(key)
            .filter(|(end, _)| *end > now)
            .map(|(_, text)| text)
    }
}
struct Plan {
    script: &'static str,
    command: String,
    key: String,
    id: Uuid,
}
fn quote(s: &str) -> String {
    crate::setup::quoted(Path::new(s))
}
fn preset(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && !s.starts_with('-')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn folder(home: &Path, s: &str) -> bool {
    let p = Path::new(s);
    p.parent().is_some()
        && !s.chars().any(char::is_control)
        && !excluded(home, s)
        && p.canonicalize()
            .is_ok_and(|path| path.as_os_str() == p.as_os_str() && path.is_dir())
}
pub fn options(home: &Path, cfg: &Value) -> Value {
    let mut presets = json!({});
    for brand in ["claude_code", "codex"] {
        let names = cfg["launch"][brand]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| preset(s))
            .collect::<Vec<_>>();
        if !names.is_empty() {
            presets[brand] = json!(names)
        }
    }
    let folders = cfg["launch"]["folders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| folder(home, s))
        .collect::<Vec<_>>();
    json!({"v":1,"enabled":cfg["terminal"]["enabled"]==true,"folders":folders,"presets":presets})
}
fn prepare(home: &Path, cfg: &Value, b: &Value, id: Uuid) -> Result<Plan> {
    let choices = options(home, cfg);
    let brand = b["brand"].as_str().ok_or("Select a brand.")?;
    let name = b["preset"].as_str().ok_or("Select a preset.")?;
    let dir = b["folder"].as_str().ok_or("Select a folder.")?;
    if choices["enabled"] != true
        || !choices["folders"]
            .as_array()
            .is_some_and(|a| a.contains(&b["folder"]))
        || !choices["presets"][brand]
            .as_array()
            .is_some_and(|a| a.contains(&b["preset"]))
    {
        return Err("Check the configured folder, preset and terminal settings.".into());
    }
    let prompt = b["prompt"].as_str().ok_or("Enter a prompt.")?;
    if prompt.trim().is_empty()
        || prompt.len() > 8000
        || prompt.chars().any(|c| c.is_control() && c != '\n')
        || redact(prompt) != prompt
    {
        return Err("Use a short prompt without credentials or control characters.".into());
    }
    let script = match b["terminal"].as_str() {
        Some("Terminal") => TERMINAL,
        Some("Ghostty") => GHOSTTY,
        _ => return Err("Select Terminal or Ghostty.".into()),
    };
    let flag = match brand {
        "codex" => "--profile",
        "claude_code" => "--agent",
        _ => return Err("Unsupported brand.".into()),
    };
    let bin = cfg["launch"][format!("{brand}_bin")]
        .as_str()
        .filter(|p| Path::new(p).is_absolute() && !p.chars().any(char::is_control))
        .ok_or("Configure an absolute path to the agent executable.")?;
    let acb = std::env::current_exe()?;
    let home = home.to_str().ok_or("Invalid home.")?;
    let acb = acb.to_str().ok_or("Invalid board path.")?;
    if home.chars().chain(acb.chars()).any(char::is_control) {
        return Err("Unsafe board path.".into());
    }
    let key = Uuid::new_v4().to_string();
    let command = format!(
        "cd {} && export ACB_HOME={} ACB_LAUNCH_ID={id} ACB_PRESET={} && acb_text=$({} launch-input {key}) && exec {} {flag} {} -- \"$acb_text\"",
        quote(dir),
        quote(home),
        quote(name),
        quote(acb),
        quote(bin),
        quote(name)
    );
    Ok(Plan {
        script,
        command,
        key,
        id,
    })
}
pub fn configured(home: &Path, cfg: &Value, b: &Value) -> bool {
    let mut probe = b.clone();
    if !probe.is_object() {
        return false;
    }
    probe["prompt"] = json!("Check configuration");
    prepare(home, cfg, &probe, Uuid::nil()).is_ok()
}
pub async fn start(s: &Shared, b: &Value) -> Result<Uuid> {
    start_with_id(s, b, Uuid::new_v4()).await
}
pub async fn start_with_id(s: &Shared, b: &Value, id: Uuid) -> Result<Uuid> {
    let plan = prepare(&s.home, &*s.config.read().await, b, id)?;
    s.prompts.lock().await.put(
        &plan.key,
        b["prompt"].as_str().ok_or("Missing prompt.")?,
        RealClock.now_ms(),
    );
    let result = control::script(plan.script, &plan.command).await;
    if result.is_err() {
        s.prompts.lock().await.0.remove(&plan.key);
    }
    result?;
    // Remove uncollected prompts even when there are no subsequent launches.
    let service = std::sync::Arc::downgrade(s);
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        if let Some(s) = service.upgrade() {
            s.prompts.lock().await.0.remove(&plan.key);
        }
    });
    Ok(plan.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn prepare(root: &Path, cfg: &Value, b: &Value) -> Result<Plan> {
        super::prepare(root, cfg, b, Uuid::new_v4())
    }
    #[test]
    fn only_configured_presets_and_folders_can_start() {
        let root = std::env::current_dir().unwrap().canonicalize().unwrap();
        let mut cfg = json!({"terminal":{"enabled":true},"launch":{"folders":[root],"codex_bin":"/fixture/codex","claude_code_bin":"/fixture/claude","claude_code":["review"],"codex":["qa"]}});
        let b = json!({"terminal":"Terminal","folder":root,"brand":"codex","preset":"qa","prompt":"what's $(false)?"});
        let plan = prepare(&root, &cfg, &b).unwrap();
        assert!(!plan.command.contains("$(false)"));
        assert!(plan.command.contains("codex' --profile 'qa' --"));
        assert_eq!(plan.script, TERMINAL);
        let claude = json!({"terminal":"Ghostty","folder":root,"brand":"claude_code","preset":"review","prompt":"check"});
        let plan = prepare(&root, &cfg, &claude).unwrap();
        assert!(plan.command.contains("claude' --agent 'review' --"));
        assert_eq!(plan.script, GHOSTTY);
        assert_eq!(quote("a'b"), "'a'\"'\"'b'");
        for (key, value) in [
            ("terminal", "Other"),
            ("preset", "../qa"),
            ("preset", "--help"),
            ("brand", "unknown"),
            ("folder", "/"),
            ("prompt", " \t "),
            ("prompt", "bad\x1b[3~"),
            ("prompt", "token=example"),
        ] {
            let mut bad = b.clone();
            bad[key] = json!(value);
            assert!(prepare(&root, &cfg, &bad).is_err(), "{key}");
        }
        cfg["terminal"]["enabled"] = json!(false);
        assert!(prepare(&root, &cfg, &b).is_err());
    }
    #[test]
    fn prompt_is_single_use_and_expires() {
        let mut pending = Pending::default();
        pending.put("a", "hello", 10);
        assert_eq!(pending.take("a", 11).as_deref(), Some("hello"));
        assert_eq!(pending.take("a", 12), None);
        pending.put("b", "hello", 10);
        assert_eq!(pending.take("b", 60011), None);
    }
}
