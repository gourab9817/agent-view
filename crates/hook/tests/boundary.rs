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
