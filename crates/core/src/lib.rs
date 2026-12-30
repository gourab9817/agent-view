//! Shared clock, private files and hook envelope hygiene.
pub mod brands;
pub mod checkout;
pub mod worktree;
use regex_lite::Regex;
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[cfg(target_os = "macos")]
pub mod macos;
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
    fn awake_ms(&self) -> u64;
}
pub struct RealClock;
impl Clock for RealClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
    fn awake_ms(&self) -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_millis() as u64
    }
}
pub fn sleep_gap(before: (u64, u64), after: (u64, u64)) -> u64 {
    after
        .0
        .saturating_sub(before.0)
        .saturating_sub(after.1.saturating_sub(before.1))
}
pub fn home() -> Result<PathBuf> {
    let dir = match std::env::var_os("ACB_HOME") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(std::env::var_os("HOME").ok_or("Missing HOME")?).join("agent-db"),
    };
    if !dir.is_absolute()
        || dir.parent().is_none()
        || dir
            .components()
            .any(|p| p == std::path::Component::ParentDir)
    {
        return Err("Use an absolute dedicated ACB_HOME".into());
    }
    Ok(dir)
}
pub fn private_dir(dir: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let meta = fs::symlink_metadata(dir)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::other("ACB directory must be private (0700)"));
    }
    Ok(())
}
pub fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = file
        .write_all(data)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn spool(dir: &Path, event: &Value) -> Result<PathBuf> {
    private_dir(dir)?;
    let key = Uuid::parse_str(event["event_key"].as_str().ok_or("missing event key")?)?;
    let file = dir.join(format!(
        "{:016}-{key}.json",
        event["at"].as_u64().unwrap_or_default()
    ));
    atomic(&file, &serde_json::to_vec(event)?)?;
    Ok(file)
}
pub fn excluded(home: &Path, cwd: &str) -> bool {
    let path = Path::new(cwd);
    if !path.is_absolute()
        || path
            .components()
            .any(|p| p == std::path::Component::ParentDir)
    {
        return true;
    }

    match fs::read_to_string(home.join("excluded")) {
        Ok(text) if text.is_empty() => false,
        Ok(text) => {
            let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            text.lines()
                .filter(|p| !p.is_empty())
                .any(|p| path.starts_with(p) || resolved.starts_with(p))
        }
        Err(e) => e.kind() != io::ErrorKind::NotFound,
    }
}
pub fn redact(s: &str) -> String {
    static PATTERN: OnceLock<std::result::Result<Regex, regex_lite::Error>> = OnceLock::new();
    let regex=PATTERN.get_or_init(||Regex::new(r#"(?i)(?s:-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|$))|(?:authorization|cookie|password|passwd|token|api[_-]?key|secret|access[_-]?key)["']?\s*[:=]\s*[^\r\n]+|bearer\s+\S+|(?:sk-|gh[pousr]_|github_pat_|AKIA|xox[baprs]-)[\w-]{8,}|[a-z]+://[^\s/]+:[^\s@]+@|eyJ[\w-]+\.[\w-]+\.[\w-]+"#));
    match regex {
        Ok(r) => r.replace_all(s, "[masked]").replace('\0', ""),
        Err(_) => "[masked]".into(),
    }
}
pub fn mask(value: &mut Value) {
    match value {
        Value::Object(obj) => {
            for (k, v) in obj {
                let key = k.to_ascii_lowercase();
                if [
                    "password",
                    "secret",
                    "token",
                    "authorization",
                    "api_key",
                    "apikey",
                    "private_key",
                    "cookie",
                    "credential",
                ]
                .iter()
                .any(|s| key.contains(s))
                {
                    *v = Value::from("[masked]")
                } else {
                    mask(v)
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(mask),
        Value::String(s) => *s = redact(s),
        _ => {}
    }
}
