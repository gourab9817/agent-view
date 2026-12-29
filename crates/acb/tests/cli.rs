//! Exercise the installed CLI contract without a database.
use std::process::Command;

#[test]
fn version_checks_embedded_page() {
    let result = Command::new(env!("CARGO_BIN_EXE_acb"))
        .arg("version")
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        result.stdout,
        concat!("acb ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}
