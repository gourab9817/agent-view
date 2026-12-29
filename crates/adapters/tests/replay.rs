//! Simulated hook records only. No live profile access.
use acb_adapters::{adapt, question};
use serde_json::json;
#[test]
fn states() {
    for brand in ["claude_code", "codex"] {
        for (kind, state) in [
            ("SessionStart", "queued"),
            ("UserPromptSubmit", "working"),
            ("PermissionRequest", "waiting"),
            ("SubagentStart", "working"),
            ("SubagentStop", "finished"),
            ("Stop", "finished"),
            ("Interrupt", "stopped"),
            ("SessionEnd", "disconnected"),
            ("bad", "unknown"),
        ] {
            let e=adapt(&json!({"brand":brand,"input":{"session_id":"s","agent_id":"a","hook_event_name":kind,"cwd":"/tmp"}})).unwrap();
            assert_eq!(e["state"], state, "{kind}");
        }
    }
    assert!(adapt(&json!({})).is_err());
}
#[test]
fn quota_and_questions() {
    let e=adapt(&json!({"brand":"codex","input":{"session_id":"s","hook_event_name":"Stop","cwd":"/tmp","last_assistant_message":"Quota exceeded"}})).unwrap();
    assert_eq!(e["state"], "failed");
    assert!(question("Shall I deploy?"));
    assert!(!question("Done.\n```\nIs that good?\n```"));
}

#[test]
fn registered_processes_and_observer_fixtures() {
    use acb_core::brands::{ALL, by_process};
    assert!(by_process("node").is_none());
    assert!(by_process("sh").is_none());
    assert!(adapt(&json!({"brand":"bogus","input":{"session_id":"x","cwd":"/tmp"}})).is_err());
    for brand in ALL {
        for name in brand.processes {
            assert_eq!(by_process(name).unwrap().id, brand.id);
        }
        if brand.controls {
            continue;
        }
        let file = format!("testdata/{}/events.json", brand.id);
        let cases: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        assert!(!cases.is_empty());
        for case in cases {
            let event = adapt(&json!({"brand":brand.id,"input":case["input"]})).unwrap();
            assert_eq!(event["state"], case["state"]);
            assert_eq!(event["type"], case["type"]);
            assert!(event["request"].is_null());
            assert!(event["transcript_path"].is_null());
        }
        for kind in ["PermissionRequest", "PreToolUse", "PreCompact"] {
            assert!(adapt(&json!({"brand":brand.id,"input":{"session_id":"x","cwd":"/tmp","hook_event_name":kind}})).is_err());
        }
    }
}

#[test]
fn hook_policy_matches_reviewed_toml_and_all_samples() {
    use acb_core::checkout::actions;
    let config: toml::Value =
        toml::from_str(include_str!("../../../config/checkout-actions.toml")).unwrap();
    let policy: serde_json::Value =
        serde_json::from_str(include_str!("../../../config/checkout-actions.json")).unwrap();
    assert_eq!(json!(config), policy);
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../../config/checkout-samples.json")).unwrap();
    for case in cases["samples"].as_array().unwrap() {
        for tool in ["Bash", "shell", "exec_command"] {
            let raw = json!({"tool_name":tool,"tool_input":{"command":case[0]}});
            assert_eq!(json!(actions(&raw)), case[1], "{case}");
        }
    }
    for (tool, input, expected) in [
        ("Bash", json!({"command":"acb open"}), json!(["denied"])),
        (
            "Bash",
            json!({"command":"curl https://api.github.com"}),
            json!(["unknown.outside"]),
        ),
        (
            "mcp__slack__post_message",
            json!({"text":"hello"}),
            json!(["slack.message"]),
        ),
        (
            "Edit",
            json!({"file_path":"../elsewhere"}),
            json!(["file.save_outside_project"]),
        ),
        ("Write", json!({"file_path":"src/lib.rs"}), json!([])),
        (
            "apply_patch",
            json!({"patch":"*** Update File: src/lib.rs\n*** Move to: ../x"}),
            json!(["file.save_outside_project"]),
        ),
    ] {
        assert_eq!(
            json!(actions(
                &json!({"tool_name":tool,"tool_input":input,"cwd":env!("CARGO_MANIFEST_DIR")})
            )),
            expected
        );
    }
}

#[test]
fn a_failed_tool_is_not_a_successful_receipt() {
    for response in [
        json!({"is_error":true}),
        json!({"exit_code":1}),
        json!({"success":false}),
    ] {
        let raw = json!({"brand":"codex","input":{"session_id":"fixture","cwd":"/demo","hook_event_name":"PostToolUse","tool_response":response}});
        assert_eq!(adapt(&raw).unwrap()["type"], "tool.failed");
    }
}
