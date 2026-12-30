//! Board CLI and embedded web assets.
use rust_embed::RustEmbed;
use std::process::ExitCode;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
struct Page;

mod api;
mod broker;
mod context;
mod control;
mod database;
mod delivery;
mod intake;
mod launch;
mod ops;
mod reliability;
mod service;
mod setup;
#[cfg(test)]
mod simulation;
mod work;
mod workspace;
use acb_core::{Result, home, macos};
use std::{
    env,
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    process::Command,
};
fn human() -> Result<()> {
    let reason = if env::var_os("CODEX_THREAD_ID").is_some() {
        "CODEX_THREAD_ID is present"
    } else if env::var_os("CLAUDECODE").is_some() {
        "CLAUDECODE is present"
    } else {
        match macos::human_cli(std::process::id() as i32) {
            Ok(()) => return Ok(()),
            Err(reason) => reason,
        }
    };
    Err(format!("Open from a separate human terminal ({reason}).").into())
}
fn human_request(dir: &Path, path: &str, body: &str) -> Result<serde_json::Value> {
    human()?;
    let mut socket = UnixStream::connect(dir.join("run/acb.sock"))?;
    socket.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    write!(
        socket,
        "POST {path} HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    let mut reply = String::new();
    socket.take(16_777_216).read_to_string(&mut reply)?;
    Ok(serde_json::from_str(
        reply
            .split_once("\r\n\r\n")
            .ok_or("Board refused the request.")?
            .1,
    )?)
}
fn open(dir: &Path) -> Result<()> {
    let data = human_request(dir, "/open", "{}")?;
    let port = data["port"].as_u64().ok_or("Bad port")?;
    let code = data["code"].as_str().ok_or("Missing code")?;
    if !Command::new("/usr/bin/open")
        .arg(format!("http://127.0.0.1:{port}/#login={code}"))
        .status()?
        .success()
    {
        return Err("Browser launch failed".into());
    }
    Ok(())
}
#[tokio::main]
async fn main() -> ExitCode {
    let cmd = env::args().nth(1).unwrap_or_default();
    if matches!(
        cmd.as_str(),
        "status"
            | "task"
            | "criterion"
            | "result"
            | "message"
            | "context"
            | "draft"
            | "prompt"
            | "chat"
            | "view"
    ) {
        return work::cli(&env::args().skip(1).collect::<Vec<_>>());
    }
    let result = run(&cmd).await;
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("acb {cmd}: {e}");
            ExitCode::FAILURE
        }
    }
}
const USAGE: &str = concat!(
    "Usage: acb version|preflight|install|upgrade|rollback|uninstall|boot|up|down|",
    "backup|serve|setup|undo|doctor|open|report|record-day|ask|chats|chat|isolate"
);
async fn run(cmd: &str) -> Result<()> {
    let home = home()?;
    if matches!(
        cmd,
        "install"
            | "upgrade"
            | "rollback"
            | "uninstall"
            | "setup"
            | "undo"
            | "isolate"
            | "ask"
            | "chats"
    ) {
        human()?;
    }
    match cmd {
        "install" | "upgrade" | "rollback" | "uninstall" => ops::manage(&home, cmd),
        "boot" => {
            ops::boot(
                home,
                env::args().nth(2).as_deref() == Some("--start-rancher"),
            )
            .await
        }
        "preflight" => ops::preflight(),
        "report" => reliability::report(&home),
        "record-day" => {
            human()?;
            reliability::record(&home, &env::args().skip(2).collect::<Vec<_>>())
        }
        "isolate" => workspace::isolate(&home, env::args().nth(2).ok_or("Use acb isolate NAME.")?),
        "launch-input" => {
            let key = env::args().nth(2).ok_or("Missing launch key.")?;
            let data = human_request(
                &home,
                "/launch-input",
                &serde_json::json!({"key":key}).to_string(),
            )?;
            print!("{}", data["prompt"].as_str().ok_or("Launch has expired.")?);
            Ok(())
        }
        "up" => database::up(&home).await,
        "down" => database::down(&home),
        "backup" => database::backup(&home, false),
        "serve" => service::serve(home).await,
        "setup" | "undo" => setup::change(&home, cmd == "undo"),
        "open" => open(&home),
        "ask" | "chats" => workspace::cli(&home, cmd, env::args().skip(2).collect()),
        "doctor" => {
            let ready = match database::store(&home) {
                Ok(db) => db.ready().await,
                Err(_) => false,
            };
            let mut health = setup::health(&home, ready);
            health["login_check"] =
                serde_json::json!(human().map_or_else(|e| e.to_string(), |_| "ready".to_owned()));
            println!("{}", serde_json::to_string_pretty(&health)?);
            Ok(())
        }
        "version" => {
            if Page::get("index.html").is_none() {
                return Err("Missing board assets. Run make build.".into());
            }
            println!("acb {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}
#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn bundled_page_includes_its_script_and_styles() {
        let index = Page::get("index.html").unwrap();
        let html = std::str::from_utf8(&index.data).unwrap();
        for suffix in [".js", ".css"] {
            let path = html
                .split('"')
                .find(|s| s.starts_with("/assets/") && s.ends_with(suffix))
                .unwrap();
            assert!(Page::get(&path[1..]).is_some(), "missing {path}");
        }
    }
}
