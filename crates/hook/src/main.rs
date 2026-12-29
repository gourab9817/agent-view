//! Small synchronous hook executable.
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().skip(1).eq(["version"]) {
        println!("acb-hook {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    eprintln!("Usage: acb-hook version. Hook installation is not available in this build.");
    ExitCode::from(2)
}
