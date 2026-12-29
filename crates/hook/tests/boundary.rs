//! Enforce the synchronous hook's direct dependency budget, including optional crates.
use std::process::Command;

#[test]
fn hook_dependency_budget() {
    let result = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--no-deps", "--format-version=1"])
        .output()
        .unwrap();
    assert!(result.status.success());
    let metadata: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let hook = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "acb-hook")
        .unwrap();
    for dep in hook["dependencies"].as_array().unwrap() {
        if dep["kind"] != "dev" {
            assert!(
                ["acb-core", "serde_json", "regex-lite", "uuid", "libc"]
                    .contains(&dep["name"].as_str().unwrap()),
                "unexpected hook dependency: {dep}"
            );
        }
    }
}

#[test]
fn version_needs_no_service() {
    let result = Command::new(env!("CARGO_BIN_EXE_acb-hook"))
        .arg("version")
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        result.stdout,
        concat!("acb-hook ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}

#[test]
fn listed_actions_deny_without_service_and_ordinary_actions_continue() {
    use std::{io::Write, process::Stdio};
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap()
        .join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&home).unwrap();
    for brand in ["codex", "claude_code"] {
        for (command, deny) in [
            ("git commit -am x && git push", true),
            ("gh pr merge 5", true),
            ("acb open", true),
            ("git status", false),
        ] {
            let input = serde_json::json!({"session_id":"fixture","cwd":home,"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":command}});
            let mut child = Command::new(env!("CARGO_BIN_EXE_acb-hook"))
                .arg(brand)
                .env("ACB_HOME", &home)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.to_string().as_bytes())
                .unwrap();
            let out = child.wait_with_output().unwrap();
            assert!(out.status.success());
            if deny {
                let reply: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
                assert_eq!(reply["hookSpecificOutput"]["permissionDecision"], "deny");
            } else {
                assert!(out.stdout.is_empty());
            }
        }
    }
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn tagged_pre_hook_denies_unreadable_input() {
    let out = Command::new(env!("CARGO_BIN_EXE_acb-hook"))
        .args(["codex", "--pre"])
        .output()
        .unwrap();
    let reply: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(reply["hookSpecificOutput"]["permissionDecision"], "deny");
}
