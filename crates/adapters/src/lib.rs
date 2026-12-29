//! Translate hook inputs into common events.

pub mod claude_code;
pub mod codex;
use acb_core::Result;
use regex_lite::Regex;
use serde_json::{Value, json};
use std::{path::Path, sync::OnceLock};

pub fn question(message: &str) -> bool {
    static RULES: OnceLock<Option<toml::Value>> = OnceLock::new();
    let Some(rules) = RULES
        .get_or_init(|| toml::from_str(include_str!("../../../config/question-phrases.toml")).ok())
    else {
        return false;
    };
    let plain = message
        .split("```")
        .step_by(2)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let text = plain[plain.char_indices().rev().nth(599).map_or(0, |(i, _)| i)..].trim();
    let mut score = if text.ends_with('?') {
        3
    } else if text.contains('?') {
        1
    } else {
        0
    };
    for p in rules["phrases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str())
    {
        if text.contains(p) {
            score += 2;
        }
    }
    if text
        .lines()
        .filter(|s| {
            let b = s.trim().as_bytes();
            b.len() > 2 && b[0].is_ascii_alphanumeric() && matches!(b[1], b'.' | b')')
        })
        .count()
        >= 2
    {
        score += 2;
    }
    score >= rules["threshold"].as_integer().unwrap_or(3)
}
pub fn adapt(raw: &Value) -> Result<Value> {
    let i = &raw["input"];
    let adapter = raw["brand"]
        .as_str()
        .and_then(acb_core::brands::by_id)
        .ok_or("invalid brand")?;
    let brand = adapter.id;
    let sid = i["session_id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256)
        .ok_or("invalid session")?;
    let cwd = i["cwd"]
        .as_str()
        .filter(|s| Path::new(s).is_absolute())
        .ok_or("missing folder")?;
    let kind = i["hook_event_name"].as_str().unwrap_or("");
    if !adapter.controls {
        let (event, state) = match kind {
            "SessionStart" => ("session.started", "queued"),
            "UserPromptSubmit" => ("prompt.sent", "working"),
            "PostToolUse" => ("tool.finished", "working"),
            "Stop" => ("turn.ended", "finished"),
            "Interrupt" => ("turn.interrupted", "stopped"),
            "SessionEnd" => ("session.ended", "disconnected"),
            "Error" => ("turn.ended", "failed"),
            _ => return Err("unsupported observer event".into()),
        };
        let mut e = json!({"brand":brand,"session":sid,"cwd":cwd,"type":event,"state":state,
            "detail":{},"origin":"session"});
        add_metadata(&mut e, raw, cwd, "");
        return Ok(e);
    }
    let msg = i["last_assistant_message"].as_str().unwrap_or("");
    let low = msg.to_ascii_lowercase();
    let quota = [
        "quota exceeded",
        "usage limit reached",
        "out of quota",
        "rate limit exceeded",
    ]
    .iter()
    .any(|s| low.contains(s));
    let asking = kind == "Stop" && !quota && question(msg);
    let (event, state) = match kind {
        "SessionStart" => ("session.started", "queued"),
        "UserPromptSubmit" => ("prompt.sent", "working"),
        "PreToolUse" => ("tool.started", "working"),
        "PostToolUse" => ("tool.finished", "working"),
        "PostToolUseFailure" => ("tool.failed", "working"),
        "PermissionRequest" => ("permission.asked", "waiting"),
        "SubagentStart" => ("agent.started", "working"),
        "SubagentStop" => ("agent.finished", "finished"),
        "Stop" if quota => ("turn.ended", "failed"),
        "Stop" if asking => ("turn.ended", "waiting"),
        "Stop" if brand == "claude_code" && claude_code::working(i) => ("turn.ended", "working"),
        "Stop" => ("turn.ended", "finished"),
        "Notification"
            if matches!(
                i["notification_type"].as_str(),
                Some("idle_prompt" | "agent_needs_input")
            ) =>
        {
            ("needs.input", "idle")
        }
        "PreCompact" => ("context.compacting", ""),
        "PostCompact" => ("context.compacted", ""),
        "Interrupt" => ("turn.interrupted", "stopped"),
        "SessionEnd" => ("session.ended", "disconnected"),
        _ => ("unknown", "unknown"),
    };
    let mut checkout = None;
    if kind == "PreToolUse" {
        let tool = i["tool_name"].as_str().unwrap_or("");
        let command = i["tool_input"]["command"].as_str().unwrap_or("");
        if let Some(action) = checkout_action(tool, command, cwd) {
            checkout = Some(action);
        }
    }
    let child = if brand == "codex" {
        codex::child(i)
    } else {
        i["agent_id"].as_str()
    };
    if kind.starts_with("Subagent") && child.is_none() {
        return Err("missing child id".into());
    }
    let name = i["agent_type"].as_str();
    let stage = match name.unwrap_or("").to_lowercase() {
        s if s.contains("review") => Some("review"),
        s if s.contains("test") || s.contains("qa") => Some("testing"),
        s if s.contains("research") => Some("research"),
        _ => None,
    };
    let tool = &i["tool_name"];
    let mut detail =
        json!({"tool":tool,"input":i["tool_input"],"message":msg,"reason":i["reason"]});
    if kind == "SessionStart" {
        if raw["launch_id"].is_string() && raw["preset"].is_string() {
            detail["launch_id"] = raw["launch_id"].clone();
            detail["preset"] = raw["preset"].clone();
        }
        for (key, field) in [
            ("mcp", "mcp_servers"),
            ("plugin", "plugins"),
            ("skill", "skills"),
        ] {
            if i[field].is_array() {
                detail[key] = i[field].clone()
            }
        }
    }
    if kind == "PostToolUse" {
        let mut paths = Vec::new();
        if matches!(
            tool.as_str(),
            Some("Edit" | "Write" | "NotebookEdit" | "apply_patch")
        ) {
            let input = &i["tool_input"];
            if let Some(path) = input["file_path"]
                .as_str()
                .or_else(|| input["path"].as_str())
            {
                paths.push(path.to_owned())
            }
            if let Some(patch) = input.as_str().or_else(|| input["patch"].as_str()) {
                for line in patch.lines() {
                    for prefix in ["*** Update File: ", "*** Add File: ", "*** Delete File: "] {
                        if let Some(path) = line.strip_prefix(prefix) {
                            paths.push(path.to_owned())
                        }
                    }
                }
            }
        }
        for path in &mut paths {
            let absolute = Path::new(cwd).join(&*path);
            *path = absolute.to_string_lossy().into_owned();
        }
        detail["paths"] = json!(paths);
    }
    if let Some(usage) = i.get("usage").filter(|v| v.is_object()) {
        let count = |key: &str| usage[key].as_i64().unwrap_or(0).max(0);
        detail["usage"] = json!({"input":count("input_tokens"),"output":count("output_tokens"),"cached":count("cached_tokens")+count("cache_read_input_tokens")});
    }
    if event == "unknown" {
        detail = i.clone()
    }
    let mut e = json!({"brand":brand,"session":sid,"cwd":cwd,"type":event,"state":if state.is_empty(){None}else{Some(state)},"child":child,"stage":stage,"name":name,
 "origin":if name.is_some(){"prebuilt"}else{"session"},"summary":if msg.is_empty(){None}else{Some(msg)},"model":i["model"],"action":tool,"tool":tool,"detail":detail,
 "transcript_path":if child.is_some(){&i["agent_transcript_path"]}else{&i["transcript_path"]}});
    if kind == "PostCompact" {
        e["compact_summary"] = i["compact_summary"].clone();
    }
    if asking {
        e["request"] = json!("question")
    }
    if kind == "PermissionRequest" {
        e["request"] = json!("permission")
    }
    if quota {
        e["reason"] = json!("Usage limit reached")
    }
    if kind == "SessionEnd" {
        e["reason"] = json!(i["reason"].as_str().unwrap_or("Session ended"))
    }
    if let Some(action) = checkout {
        e["checkout"] = json!(action);
    }
    add_metadata(&mut e, raw, cwd, i["prompt"].as_str().unwrap_or(""));
    Ok(e)
}
fn add_metadata(e: &mut Value, raw: &Value, cwd: &str, prompt: &str) {
    for k in [
        "at",
        "event_key",
        "pid",
        "birth",
        "term",
        "tty",
        "branch",
        "repo",
        "repo_path",
        "background",
    ] {
        e[k] = raw[k].clone();
    }
    static KEY: OnceLock<Option<Regex>> = OnceLock::new();
    if let Some(re) = KEY.get_or_init(|| Regex::new(r"\b[A-Z][A-Z0-9]{1,15}-[0-9]+\b").ok()) {
        for text in [raw["branch"].as_str().unwrap_or(""), cwd, prompt] {
            if let Some(k) = re.find(text) {
                e["ticket"] = json!(k.as_str());
                break;
            }
        }
    }
}

pub fn checkout_action(tool: &str, command: &str, cwd: &str) -> Option<String> {
    let rules: toml::Value =
        toml::from_str(include_str!("../../../config/checkout-actions.toml")).ok()?;
    if rules["deny"]["commands"]
        .as_array()?
        .iter()
        .filter_map(|v| v.as_str())
        .any(|p| Regex::new(p).is_ok_and(|r| r.is_match(command)))
    {
        return Some("denied".into());
    }
    if tool == "Bash" {
        for action in rules["action"]
            .as_array()?
            .iter()
            .filter(|a| a["decision"].as_str() == Some("ask"))
        {
            if action
                .get("command")
                .and_then(|v| v.as_str())
                .is_some_and(|p| Regex::new(p).is_ok_and(|r| r.is_match(command)))
            {
                return action["name"].as_str().map(str::to_owned);
            }
        }
    }
    let _ = cwd;
    None
}
