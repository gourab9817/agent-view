// The human login command must stop before opening a socket or browser for either agent.
#[test]
fn agent_login_is_refused() {
    for var in ["CODEX_THREAD_ID", "CLAUDECODE"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_acb"))
            .arg("open")
            .env(var, "fixture-marker-value")
            .env("ACB_HOME", std::env::temp_dir())
            .output()
            .unwrap();
        assert!(!output.status.success());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(message.contains("separate human terminal"));
        assert!(
            message.contains("CODEX_THREAD_ID is present")
                || message.contains("CLAUDECODE is present")
        );
        assert!(!message.contains("fixture-marker-value"));
    }
}

#[test]
fn service_refuses_relative_data_directory() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_acb"))
        .args(["serve"])
        .env("ACB_HOME", "relative")
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn an_agent_cannot_change_login_or_installation_files() {
    for cmd in [
        "install",
        "upgrade",
        "rollback",
        "uninstall",
        "setup",
        "undo",
        "isolate",
        "ask",
        "chats",
    ] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_acb"))
            .arg(cmd)
            .env("CODEX_THREAD_ID", "fixture")
            .env("ACB_HOME", "/nonexistent-acb-refusal")
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("human terminal"),
            "{cmd}"
        );
    }
}
