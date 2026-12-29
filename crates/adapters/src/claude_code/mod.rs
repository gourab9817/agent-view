//! Claude background work outlives a Stop event.
use serde_json::Value;
pub fn working(input: &Value) -> bool {
    input["background_tasks"]
        .as_array()
        .is_some_and(|v| !v.is_empty())
        || input["background_tasks"].as_u64().is_some_and(|v| v > 0)
}
