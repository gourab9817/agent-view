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
