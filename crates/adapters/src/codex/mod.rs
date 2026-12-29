//! Codex child events share the parent session ID.
use serde_json::Value;
pub fn child(input: &Value) -> Option<&str> {
    input["agent_id"].as_str().filter(|id| !id.is_empty())
}
