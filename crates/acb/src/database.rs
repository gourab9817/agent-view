//! Instance-local Compose lifecycle and atomic PostgreSQL backups.
use acb_core::{Clock, RealClock, Result, atomic, private_dir};
use acb_store::Store;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
use uuid::Uuid;

pub fn port() -> Result<u16> {
    Ok(env::var("ACB_DB_PORT")
        .unwrap_or_else(|_| "5433".into())
        .parse()?)
}
fn password(home: &Path) -> Result<String> {
    let pass = fs::read_to_string(home.join(".env"))?;
    let secret = pass
        .trim()
        .strip_prefix("ACB_DB_PASSWORD=")
        .filter(|p| p.len() >= 32 && p.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Invalid local database environment file")?;
    Ok(secret.to_owned())
}
pub fn store(home: &Path) -> Result<Store> {
    Ok(Store::local(port()?, &password(home)?))
}
pub(crate) fn docker() -> Result<Command> {
    let user = PathBuf::from(env::var_os("HOME").ok_or("HOME missing")?);
    let mut cmd = Command::new(user.join(".rd/bin/docker"));
    cmd.args(["--context", "rancher-desktop"]);
    let out = cmd
        .args([
            "context",
            "inspect",
            "rancher-desktop",
            "--format",
            "{{.Endpoints.docker.Host}}",
        ])
        .output()?;
    if !out.status.success()
        || String::from_utf8_lossy(&out.stdout).trim()
            != format!("unix://{}/.rd/docker.sock", user.display())
    {
        return Err("Expected a local Rancher Desktop socket".into());
    }
    let mut cmd = Command::new(user.join(".rd/bin/docker"));
    cmd.args(["--context", "rancher-desktop"]);
    Ok(cmd)
}
fn compose(home: &Path, args: &[&str]) -> Result<()> {
    let id = fs::read_to_string(home.join("instance"))?;
    let id = Uuid::parse_str(id.trim())?.simple().to_string();
    let status = docker()?
        .current_dir(home)
        .env("ACB_HOME", home)
        .env("ACB_DB_PORT", port()?.to_string())
        .env("ACB_DB_PASSWORD", password(home)?)
        .args(["compose", "-p", &format!("acb-{id}"), "-f", "compose.yaml"])
        .args(args)
        .status()?;
    if !status.success() {
        return Err("Rancher Desktop Compose failed".into());
    }
    Ok(())
}
pub fn down(home: &Path) -> Result<()> {
    compose(home, &["down"])
}
pub async fn up(home: &Path) -> Result<()> {
    start(home, false).await
}
pub async fn start(home: &Path, boot: bool) -> Result<()> {
    private_dir(home)?;
    for sub in ["run", "spool", "backups", "logs"] {
        private_dir(&home.join(sub))?;
    }
    let lock = fs::File::create(home.join("run/database.lock"))?;
    lock.try_lock()
        .map_err(|_| "Database startup already in progress.")?;
    if !home.join("instance").exists() {
        if home.join("postgres").exists() || home.join(".env").exists() {
            return Err("Refusing to initialize over an existing database folder".into());
        }
        atomic(
            &home.join("instance"),
            Uuid::new_v4().to_string().as_bytes(),
        )?;
    }
    if !home.join(".env").exists() {
        if home.join("postgres").exists() {
            return Err("Missing original database password file".into());
        }
        atomic(
            &home.join(".env"),
            format!(
                "ACB_DB_PASSWORD={}{}\n",
                Uuid::new_v4().simple(),
                Uuid::new_v4().simple()
            )
            .as_bytes(),
        )?;
    }
    let existing = home.join("postgres").exists();
    let template =
        include_str!("../../../deploy/compose.yaml").replace("    container_name: acb-db\n", "");
    atomic(&home.join("compose.yaml"), template.as_bytes())?;
    compose(home, &["up", "-d", "--wait", "--pull", "never"])?;
    if existing {
        backup(home, boot)?;
    }
    store(home)?.migrate().await?;
    println!("Database ready on 127.0.0.1:{}", port()?);
    Ok(())
}
pub fn backup(home: &Path, daily: bool) -> Result<()> {
    let lock = fs::File::create(home.join("run/backup.lock"))?;
    lock.try_lock().map_err(|_| "Backup already running.")?;
    let dir = home.join("backups");
    private_dir(&dir)?;
    let now = RealClock.now_ms();
    let mut files = fs::read_dir(&dir)?
        .filter_map(|f| f.ok())
        .filter(|f| {
            f.file_type().is_ok_and(|t| t.is_file())
                && f.file_name()
                    .to_str()
                    .and_then(|name| name.strip_suffix(".dump"))
                    .is_some_and(|stem| {
                        stem.len() == 13 && stem.bytes().all(|b| b.is_ascii_digit())
                    })
        })
        .map(|f| f.path())
        .collect::<Vec<_>>();
    files.sort();
    if daily
        && files
            .last()
            .and_then(|f| f.file_stem()?.to_str()?.parse::<u64>().ok())
            .is_some_and(|n| n / 86400000 == now / 86400000)
    {
        return Ok(());
    }
    let temp = dir.join(format!("{now}.partial"));
    let status = Command::new("pg_dump")
        .env("PGPASSWORD", password(home)?)
        .args([
            "-h",
            "127.0.0.1",
            "-p",
            &port()?.to_string(),
            "-U",
            "acb",
            "-d",
            "acb",
            "-Fc",
            "-f",
        ])
        .arg(&temp)
        .status()?;
    if !status.success() {
        return Err("pg_dump failed. Previous backups were retained.".into());
    }
    fs::rename(temp, dir.join(format!("{now}.dump")))?;
    for file in files.iter().take(files.len().saturating_sub(13)) {
        fs::remove_file(file)?;
    }
    Ok(())
}
