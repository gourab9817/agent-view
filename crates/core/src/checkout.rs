//! The service and synchronous hook use identical offline checkout rules.
use crate::Result;
use regex_lite::Regex;
use serde_json::Value;
use std::{
    path::{Component, Path},
    sync::OnceLock,
};

struct Rule {
    name: String,
    tool: Option<Regex>,
    command: Option<Regex>,
    outside: bool,
}
fn rules() -> Result<Vec<Rule>> {
    let config: Value =
        serde_json::from_str(include_str!("../../../config/checkout-actions.json"))?;
    let mut list = vec![];
    for (section, name) in [("deny", "denied"), ("catch_all", "unknown.outside")] {
        for pattern in config[section]["commands"]
            .as_array()
            .ok_or("missing commands")?
        {
            list.push(Rule {
                name: name.into(),
                tool: None,
                command: Some(Regex::new(pattern.as_str().ok_or("pattern")?)?),
                outside: false,
            });
        }
    }
    for item in config["action"].as_array().ok_or("missing actions")? {
        if item["decision"] == "ask" {
            list.push(Rule {
                name: item["name"].as_str().ok_or("action")?.into(),
                tool: item["tool"].as_str().map(Regex::new).transpose()?,
                command: item["command"].as_str().map(Regex::new).transpose()?,
                outside: item["outside_project"] == true,
            });
        }
    }
    Ok(list)
}
fn inside(cwd: &Path, name: &str) -> bool {
    if !cwd.is_absolute() || name.is_empty() || cwd.components().any(|p| p == Component::ParentDir)
    {
        return false;
    }
    let root = cwd
        .ancestors()
        .find(|p| p.join(".git").exists())
        .unwrap_or(cwd);
    let path = cwd.join(name);
    let Ok(parts) = path.strip_prefix(root) else {
        return false;
    };
    let mut dir = root.to_owned();
    for part in parts.components() {
        if part == Component::ParentDir {
            return false;
        }
        dir.push(part);
        if dir.is_symlink() {
            return false;
        }
    }
    true
}
fn outside(raw: &Value) -> bool {
    let cwd = Path::new(raw["cwd"].as_str().unwrap_or(""));
    let input = &raw["tool_input"];
    if raw["tool_name"] == "apply_patch" {
        let patch = input
            .as_str()
            .or(input["patch"].as_str())
            .or(input["input"].as_str())
            .unwrap_or("");
        let mut seen = false;
        for path in patch.lines().filter_map(|line| {
            [
                "*** Add File: ",
                "*** Update File: ",
                "*** Delete File: ",
                "*** Move to: ",
            ]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))
        }) {
            if !inside(cwd, path.trim()) {
                return true;
            }
            seen = true;
        }
        return !seen;
    }
    !["file_path", "path", "notebook_path"]
        .iter()
        .find_map(|key| input[key].as_str())
        .is_some_and(|name| inside(cwd, name))
}
pub fn command(input: &Value) -> String {
    let value = &input["command"];
    if let Some(parts) = value.as_array() {
        return parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" ");
    }
    value
        .as_str()
        .or(input["cmd"].as_str())
        .or(input.as_str())
        .unwrap_or("")
        .to_owned()
}
pub fn actions(raw: &Value) -> Vec<String> {
    static RULES: OnceLock<Option<Vec<Rule>>> = OnceLock::new();
    let Some(rules) = RULES.get_or_init(|| rules().ok()) else {
        return vec!["denied".into()];
    };
    let tool = raw["tool_name"].as_str().unwrap_or("");
    let cmd = if matches!(
        tool,
        "Bash" | "shell" | "exec_command" | "shell_command" | "Shell"
    ) {
        command(&raw["tool_input"])
    } else {
        String::new()
    };
    let mut found = vec![];
    for r in rules {
        if (r.tool.as_ref().is_some_and(|p| p.is_match(tool)) && (!r.outside || outside(raw)))
            || r.command.as_ref().is_some_and(|p| p.is_match(&cmd))
        {
            if r.name == "denied" {
                return vec![r.name.clone()];
            }
            if !found.contains(&r.name) {
                found.push(r.name.clone());
            }
        }
    }
    found
}

// A command containing a second operation must never inherit a single-action rule.
pub fn simple(tool: &str, input: &Value, action: &str) -> bool {
    if tool.starts_with("mcp__") || action == "file.save_outside_project" {
        return true;
    }
    let Some(cmd) = input["command"].as_str().or(input["cmd"].as_str()) else {
        return false;
    };
    if !cmd
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b" ./_:-=@".contains(&b))
    {
        return false;
    }
    let words = cmd.split_whitespace().collect::<Vec<_>>();
    matches!(
        (action, words.as_slice()),
        ("git.commit", ["git", "commit", ..])
            | ("git.push", ["git", "push", ..])
            | ("github.pr_open", ["gh", "pr", "create", ..])
            | ("github.pr_merge", ["gh", "pr", "merge", ..])
            | ("github.pr_comment", ["gh", "pr" | "issue", "comment", ..])
            | ("github.pr_review", ["gh", "pr", "review", ..])
    )
}
pub fn catalog() -> Result<Vec<String>> {
    let mut names = rules()?
        .into_iter()
        .map(|r| r.name)
        .filter(|v| v != "denied")
        .collect::<Vec<_>>();
    names.sort();
    names.dedup();
    Ok(names)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn no_exemption_for_chains_or_indirect_commands() {
        for cmd in [
            "git commit && git push",
            "git -C other commit",
            "git commit; echo hi",
            "git commit\nwhoami",
            "git commit -m $(date)",
        ] {
            assert!(!simple("Bash", &json!({"command":cmd}), "git.commit"));
        }
        assert!(simple(
            "Bash",
            &json!({"command":"git commit -m fix"}),
            "git.commit"
        ));
    }
}
