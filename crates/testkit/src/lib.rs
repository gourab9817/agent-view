//! Manual wall/awake time and synthetic per-brand hook input for failure tests.
use acb_core::Clock;
use serde_json::{Value, json};
#[derive(Default)]
pub struct FakeClock {
    pub wall: u64,
    pub awake: u64,
}
impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.wall
    }
    fn awake_ms(&self) -> u64 {
        self.awake
    }
}
pub fn fake_event(brand: &str, name: &str) -> Value {
    json!({"brand":brand,"input":{"session_id":"demo","cwd":"/tmp/example","hook_event_name":name}})
}
#[test]
fn eight_hours_asleep() {
    let t = FakeClock {
        wall: 28_805_000,
        awake: 5000,
    };
    assert_eq!(
        acb_core::sleep_gap((0, 0), (t.now_ms(), t.awake_ms())),
        28_800_000
    );
}
