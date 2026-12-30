//! Human conversation API. Only the private agent socket can collect queued prompts.
use crate::service::Shared;
use acb_core::{Result, excluded, redact};
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

fn validate(op: &str, b: &Value) -> Result<()> {
    let allowed: &[&str] = match op {
        "page" => &["thread", "before"],
        "post" => &[
            "thread", "agent", "body", "nonce", "ticket", "title", "demo", "coding", "expected",
            "start",
        ],
        "attach" => &["thread", "agent"],
        "edit" => &[
            "thread", "title", "ticket", "pinned", "archived", "paused", "seen",
        ],
        "cancel" | "interrupt" => &["thread", "id"],
        "save" => &["name", "body"],
        "remove" => &["name"],
        "launch" => &["thread", "id", "preset", "folder", "brand", "terminal"],
        _ => return Err("Unknown workspace operation.".into()),
    };
    for (k, v) in b.as_object().ok_or("Expected an object.")? {
        let valid = match k.as_str() {
            "thread" | "id" | "agent" | "seen" | "before" => v.as_i64().is_some_and(|n| n > 0),
            "expected" => v.as_i64().is_some_and(|n| n >= 0),
            "demo" | "start" | "coding" | "paused" | "archived" | "pinned" => v.is_boolean(),
            "nonce" => v.as_str().is_some_and(|n| Uuid::parse_str(n).is_ok()),
            _ => v.as_str().is_some_and(|s| {
                let max = match k.as_str() {
                    "body" if op == "save" => 3000,
                    "body" => 8000,
                    "title" => 120,
                    "folder" => 4096,
                    _ => 80,
                };
                s.len() <= max
                    && (k == "ticket" || !s.trim().is_empty())
                    && redact(s) == s
                    && !s.chars().any(|c| {
                        (c.is_control() && !(k == "body" && c == '\n'))
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
            }),
        };
        if !allowed.contains(&k.as_str()) || !valid {
            return Err("Check the fields. Remove secrets and control characters.".into());
        }
    }
    if b["start"] == true
        && (!b["thread"].is_null()
            || !b["agent"].is_null()
            || b["demo"] == true
            || b["coding"] == true)
    {
        return Err("Use a default launch only for new, non-coding sessions.".into());
    }
    if op == "post"
        && (b["nonce"].is_null()
            || b["body"].is_null()
            || !b["thread"].is_null()
                && ["demo", "agent", "ticket", "title"]
                    .iter()
                    .any(|k| b.get(k).is_some()))
        || op == "save" && b["body"].is_null()
        || matches!(op, "save" | "remove") && b["name"].is_null()
    {
        return Err("Missing or conflicting fields.".into());
    }
    Ok(())
}

fn sample(prompt: &str) -> &'static str {
    let prompt = prompt.to_lowercase();
    if prompt.starts_with("\\support") || prompt.contains("curl") || prompt.contains("postman") {
        "Simulation only. Confirm the tenant, permissions and API schema before use. No request was sent.\n\ncurl --request POST 'https://example.invalid/clients' \\\n  --header 'Content-Type: application/json' \\\n  --data '{\"name\":\"<client-name>\"}'"
    } else if prompt.contains("review") {
        "Simulated review. Check failure handling, tests and rollback before publishing. No pull request was fetched."
    } else {
        "Simulation complete. The prompt and its reply are saved in this conversation. No agent, repository or external service was contacted."
    }
}

pub async fn human(s: &Shared, op: &str, mut b: Value) -> Result<Value> {
    validate(op, &b)?;
    if s.waking().await {
        return Err("Session checks are running.".into());
    }
    let roots = s.store.roots().await?;
    let cards = s.store.cards().await?;
    let visible = cards
        .iter()
        .filter(|c| !excluded(&s.home, c["cwd"].as_str().unwrap_or("")))
        .filter_map(|c| c["no"].as_i64())
        .collect::<Vec<_>>();
    let targets = roots
        .iter()
        .filter(|r| {
            r["pid"].is_number()
                && r["birth"].is_number()
                && r["brand"]
                    .as_str()
                    .and_then(acb_core::brands::by_id)
                    .is_some_and(|brand| brand.controls)
        })
        .filter_map(|r| r["no"].as_i64())
        .filter(|n| visible.contains(n))
        .collect::<Vec<_>>();
    if b["agent"].as_i64().is_some_and(|n| !targets.contains(&n)) {
        return Ok(json!({"error":{"code":"missing","message":"Choose a connected root agent."}}));
    }
    b["visible"] = json!(visible);
    if op == "post" {
        let body = b["body"].as_str().unwrap_or("").trim().to_owned();
        b["demo_reply"] = json!(sample(&body));
        b["body"] = json!(body);
    }
    let mut launch = if b["start"] == true {
        let cfg = s.config.read().await;
        let default = &cfg["workspace"]["default"];
        json!({"folder":default["folder"],"brand":default["brand"],"preset":default["preset"],"terminal":default["terminal"]})
    } else if op == "launch" {
        b.clone()
    } else {
        Value::Null
    };
    if launch.is_object() && !crate::launch::configured(&s.home, &*s.config.read().await, &launch) {
        return Ok(
            json!({"error":{"code":"disabled","message":"Configure a trusted terminal, executable, folder and preset first."}}),
        );
    }
    let launch_id = Uuid::new_v4();
    if op == "launch" {
        b["launch_id"] = json!(launch_id.to_string())
    }
    let mut result = s.store.work(None, &format!("chat.{op}"), &b).await?;
    if op == "page" {
        result["targets"] = json!(targets);
        let cfg = s.config.read().await;
        let default = &cfg["workspace"]["default"];
        if crate::launch::configured(&s.home, &cfg, default) {
            result["default"] = json!({"preset":default["preset"],"brand":default["brand"],"folder":default["folder"]});
        }
        result["notify"] = json!(
            cfg["workspace"]["messages"] == true
                || cfg["workspace"]["typing"] == true && cfg["terminal"]["enabled"] == true
        );
    } else if result["error"].is_null() {
        s.changed();
        if launch.is_object() {
            if op == "post" {
                let mut pending=s.store.work(None,"chat.launch",&json!({"thread":result["thread"],"id":result["turn"],"launch_id":launch_id.to_string(),"visible":b["visible"]})).await?;
                if pending["error"].is_object() {
                    result["warning"] = pending["error"]["message"].take();
                    return Ok(result);
                }
                launch["prompt"] = pending["prompt"].take();
            } else {
                launch["prompt"] = result["prompt"].take();
            }
            if crate::launch::start_with_id(s, &launch, launch_id)
                .await
                .is_err()
            {
                return Ok(
                    json!({"error":{"code":"uncertain","message":"Launch unconfirmed. Check the terminal and hooks before sending another prompt."}}),
                );
            }
            result["launch_id"] = json!(launch_id.to_string());
        }
    }
    result["v"] = json!(1);
    Ok(result)
}

fn parse(command: &str, args: Vec<String>) -> Result<Value> {
    let mut args = args.into_iter();
    let mut data = json!({});
    if command == "chats" {
        if let Some(id) = args.next() {
            data["thread"] = json!(id.parse::<i64>()?)
        }
        if args.next().is_some() {
            return Err("Use acb chats [number].".into());
        }
        return Ok(json!({"op":"page","data":data}));
    }
    data["nonce"] = json!(Uuid::new_v4().to_string());
    while let Some(word) = args.next() {
        match word.as_str() {
            "--start" => data["start"] = json!(true),
            "--demo" => data["demo"] = json!(true),
            "--coding" => data["coding"] = json!(true),
            "--ticket" => {
                data["ticket"] = json!(args.next().ok_or("Missing ticket.")?.to_ascii_uppercase())
            }
            "--agent" | "--session" => {
                let id = args.next().ok_or("Missing number.")?;
                data[if word == "--agent" { "agent" } else { "thread" }] =
                    json!(id.trim_start_matches('A').parse::<i64>()?);
            }
            _ => {
                if word.starts_with("--") || args.next().is_some() {
                    return Err("Use one quoted prompt after the options.".into());
                }
                data["body"] = json!(word);
            }
        }
    }
    validate("post", &data)?;
    Ok(json!({"op":"post","data":data}))
}
pub fn cli(home: &Path, cmd: &str, args: Vec<String>) -> Result<()> {
    let request = parse(cmd, args)?;
    let mut reply = crate::human_request(home, "/workspace", &request.to_string())?;
    if let Some(message) = reply["error"]["message"].as_str() {
        return Err(message.to_owned().into());
    }
    if cmd == "chats" {
        let field = if request["data"]["thread"].is_number() {
            "turns"
        } else {
            "sessions"
        };
        reply = reply[field].take();
    }
    println!("{}", serde_json::to_string_pretty(&reply)?);
    Ok(())
}

/// Human-only. Never switch, clean, replace or remove an existing checkout.
pub fn isolate(home: &Path, name: String) -> Result<()> {
    use std::{env, fs, process::Command};
    let root = env::current_dir()?.canonicalize()?;
    let cfg = crate::service::settings(home)?;
    let dir = root.join(".acb-worktrees");
    let dest = dir.join(&name);
    if !acb_core::worktree::name_ok(&name)
        || !cfg["launch"]["folders"]
            .as_array()
            .is_some_and(|folders| folders.contains(&json!(root)))
        || excluded(home, dest.to_str().ok_or("Invalid worktree path.")?)
        || !fs::symlink_metadata(root.join(".git")).is_ok_and(|m| m.is_dir())
        || dir.is_symlink()
        || fs::symlink_metadata(&dest).is_ok()
        || [
            "GIT_DIR",
            "GIT_COMMON_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_CONFIG_COUNT",
        ]
        .iter()
        .any(|k| env::var_os(k).is_some())
    {
        return Err("Use a trusted repository root and a new name with letters, digits, hyphens or underscores.".into());
    }
    let git = || Command::new("/usr/bin/git");
    if !git()
        .args(["check-ignore", "-q", "--", ".acb-worktrees/probe"])
        .status()?
        .success()
    {
        return Err(
            "Ignore /.acb-worktrees/ in this repository before creating a checkout.".into(),
        );
    }
    acb_core::private_dir(&dir)?;
    if !git()
        .args(["worktree", "add", "-b", &format!("acb/{name}")])
        .arg(&dest)
        .arg("HEAD")
        .status()?
        .success()
        || acb_core::worktree::metadata(&dest).is_none()
    {
        return Err("Check git worktree list and the new branch before retrying.".into());
    }
    println!("{}", dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn human_actions_are_typed_and_do_not_accept_private_fields() {
        for input in [
            json!({"visible":[1]}),
            json!({"agent":-1}),
            json!({"body":"token=value"}),
            json!({"body":"hello\u{1b}"}),
            json!({"demo":"true"}),
            json!({"demo_reply":"fabricated"}),
        ] {
            let mut b = input;
            b["nonce"] = json!(Uuid::new_v4().to_string());
            if b["body"].is_null() {
                b["body"] = json!("test")
            }
            assert!(validate("post", &b).is_err());
        }
        assert!(validate("take", &json!({"id":1})).is_err());
        let input = parse(
            "ask",
            vec!["--agent".into(), "A8".into(), "\\backend review all".into()],
        )
        .unwrap();
        assert_eq!(input["data"]["agent"], 8);
        assert_eq!(
            parse("chats", vec!["3".into()]).unwrap()["data"]["thread"],
            3
        );
        assert!(
            parse(
                "ask",
                vec!["--demo".into(), "--session".into(), "1".into(), "hi".into()]
            )
            .is_err()
        );
        assert!(sample("\\support new client").contains("example.invalid"));
    }
}
