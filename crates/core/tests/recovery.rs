//! A partially delivered event must survive a process restart.
use acb_core::{mask, spool};
use serde_json::json;
#[test]
fn retry_preserves_complete_event_without_secrets() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let key = uuid::Uuid::new_v4().to_string();
    let mut event = json!({"event_key":key,"input":{"password":"sample-secret","x":"visible"}});
    mask(&mut event);
    let path = spool(&dir, &event).unwrap();
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(!raw.contains("sample-secret"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&raw).unwrap(),
        event
    );
    assert_eq!(spool(&dir, &event).unwrap(), path);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn ten_secret_shapes() {
    for text in [
        "password=hunter99",
        "token=secret123",
        "Authorization: Bearer secret123",
        "sk-proj-abcdefghijklmnop",
        "ghp_abcdefghijklmnopqrstuvwxyz12345",
        "AKIA1234567890123456",
        "xoxb-1234567890-abcdefgh",
        "-----BEGIN PRIVATE KEY-----\nfake\n-----END PRIVATE KEY-----",
        "api_key: secret123",
        "postgres://me:pass@localhost/db",
    ] {
        let mut value = json!({"text":text});
        mask(&mut value);
        assert!(
            value["text"].as_str().unwrap().contains("[masked]"),
            "{text}"
        );
    }
}
