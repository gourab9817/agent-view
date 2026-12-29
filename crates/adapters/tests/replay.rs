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
