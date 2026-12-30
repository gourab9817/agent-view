// Operator-only release switching and local database startup.
use crate::{database, service, setup};
use acb_core::{Result, private_dir};
use std::{
    env, fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use uuid::Uuid;

const BINARIES: [&str; 2] = ["acb", "acb-hook"];
const LABEL: &str = "local.acb.serve";

pub fn signature(path: &Path) -> &'static str {
    if !Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict"])
        .arg(path)
        .output()
        .is_ok_and(|out| out.status.success())
    {
        return "invalid";
    }
    match Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=4"])
        .arg(path)
        .output()
    {
        Ok(out) if out.status.success() => {
            let details = String::from_utf8_lossy(&out.stderr);
            if details.contains("Signature=adhoc") || details.contains("flags=0x2(adhoc)") {
                "ad hoc"
            } else if details.contains("Authority=") {
                "certificate"
            } else {
                "unknown"
            }
        }
        _ => "unknown",
    }
}
fn verify(dir: &Path) -> Result<()> {
    for name in BINARIES {
        let path = dir.join(name);
        let kind = signature(&path);
        if !fs::symlink_metadata(&path)?.is_file() || !matches!(kind, "ad hoc" | "certificate") {
            return Err(format!("Invalid binary or signature for {name}. Run make sign.").into());
        }
        println!("{name} signature {kind}");
    }
    Ok(())
}
fn engine_ready() -> Result<bool> {
    Ok(database::docker()?
        .args(["info", "--format", "{{.ServerVersion}}"])
        .output()?
        .status
        .success())
}
pub fn preflight() -> Result<()> {
    verify(
        env::current_exe()?
            .parent()
            .ok_or("Missing binary directory.")?,
    )?;
    for tool in ["pg_dump", "pg_restore", "psql"] {
        let out = Command::new(tool)
            .arg("--version")
            .output()
            .map_err(|_| format!("Missing {tool}. Install PostgreSQL 18 tools."))?;
        if !out.status.success() || !String::from_utf8_lossy(&out.stdout).contains(" 18.") {
            return Err(format!("Use PostgreSQL 18 {tool}.").into());
        }
    }
    if !engine_ready()? {
        return Err("Start Rancher Desktop with dockerd and retry.".into());
    }
    for args in [
        &["compose", "version"][..],
        &["image", "inspect", "postgres:18.7-trixie"][..],
    ] {
        if !database::docker()?.args(args).output()?.status.success() {
            return Err("Verify Compose and pull postgres:18.7-trixie in Rancher Desktop.".into());
        }
    }
    println!("Verified PostgreSQL tools, Rancher Desktop, Compose and the local image.");
    Ok(())
}

pub async fn boot(home: PathBuf, start_engine: bool) -> Result<()> {
    if start_engine && !engine_ready()? {
        if !Command::new("/usr/bin/open")
            .args(["-gj", "-a", "Rancher Desktop"])
            .status()?
            .success()
        {
            return Err("Rancher Desktop could not start.".into());
        }
        for _ in 0..60 {
            if engine_ready()? {
                break;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        if !engine_ready()? {
            return Err("Rancher Desktop is still unavailable.".into());
        }
    }
    database::start(&home, true).await?;
    service::serve(home).await
}

fn selected(home: &Path, slot: &str) -> Result<Option<String>> {
    let path = home.join(slot);
    let target = match fs::read_link(&path) {
        Ok(link) => link,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let name = target
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or("Invalid release link.")?;
    Uuid::parse_str(name)?;
    if target != Path::new("releases").join(name)
        || !fs::symlink_metadata(home.join(&target))?.is_dir()
    {
        return Err("Refusing unmanaged release link.".into());
    }
    Ok(Some(name.into()))
}
fn point(home: &Path, slot: &str, id: &str) -> Result<()> {
    Uuid::parse_str(id)?;
    selected(home, slot)?;
    let relative = Path::new("releases").join(id);
    if !fs::symlink_metadata(home.join(&relative))?.is_dir() {
        return Err("Invalid release directory.".into());
    }
    let tmp = home.join(format!(".switch-{}", Uuid::new_v4()));
    symlink(relative, &tmp)?;
    fs::rename(tmp, home.join(slot))?;
    Ok(())
}

fn stage(home: &Path) -> Result<String> {
    let source = env::current_exe()?
        .parent()
        .ok_or("Missing source directory.")?
        .to_owned();
    let id = Uuid::new_v4().to_string();
    let dir = home.join("releases").join(&id);
    private_dir(&dir)?;
    for name in BINARIES {
        fs::copy(source.join(name), dir.join(name))?;
    }
    verify(&dir)?;
    Ok(id)
}

fn job(action: &str, plist: &Path) -> Result<()> {
    let uid = Command::new("/usr/bin/id").arg("-u").output()?;
    let uid = std::str::from_utf8(&uid.stdout)?.trim().parse::<u32>()?;
    let domain = format!("gui/{uid}");
    let target = format!("{domain}/{LABEL}");
    let loaded = Command::new("/bin/launchctl")
        .args(["print", &target])
        .output()?
        .status
        .success();
    if action == "bootout" && !loaded {
        return Ok(());
    }
    if action == "ensure" && loaded {
        return Ok(());
    }
    let action = if action == "ensure" {
        "bootstrap"
    } else {
        action
    };
    if action == "bootstrap" && loaded {
        return Err("A login job with this name is already active.".into());
    }
    if !Command::new("/bin/launchctl")
        .args([action, &domain])
        .arg(plist)
        .status()?
        .success()
    {
        return Err(format!("Could not {action} the board LaunchAgent. Check launchctl.").into());
    }
    Ok(())
}

struct Installer {
    stage: fn(&Path) -> Result<String>,
    job: fn(&str, &Path) -> Result<()>,
    confirm: fn() -> Result<bool>,
    backup: fn(&Path, bool) -> Result<()>,
    verify: fn(&Path) -> Result<()>,
}

pub fn manage(home: &Path, cmd: &str) -> Result<()> {
    let user = PathBuf::from(env::var_os("HOME").ok_or("Missing HOME.")?);
    let (cc, cx) = setup::profiles(home)?;
    if cmd != "uninstall" {
        preflight()?;
    }
    Installer {
        stage,
        job,
        confirm: setup::confirm,
        backup: database::backup,
        verify,
    }
    .apply(home, cmd, &user, &cc, &cx)
}

impl Installer {
    fn apply(&self, home: &Path, cmd: &str, user: &Path, cc: &Path, cx: &Path) -> Result<()> {
        private_dir(home)?;
        if home.canonicalize()? != home || cc.canonicalize()? != cc || cx.canonicalize()? != cx {
            return Err("Use existing canonical profile directories.".into());
        }
        private_dir(&home.join("releases"))?;
        let lock = fs::File::create(home.join("install.lock"))?;
        lock.try_lock()
            .map_err(|_| "An install is already in progress.")?;
        let result = self.apply_locked(home, cmd, user, cc, cx);
        // Explicitly unlock before returning even when another thread is spawning a child.
        lock.unlock()?;
        result
    }

    fn apply_locked(
        &self,
        home: &Path,
        cmd: &str,
        user: &Path,
        cc: &Path,
        cx: &Path,
    ) -> Result<()> {
        let launch = user.join("Library/LaunchAgents/local.acb.serve.plist");
        let manifest = home.join("hook-backups/manifest.json");
        let current = selected(home, "current")?;
        let previous = selected(home, "previous")?;
        if cmd == "uninstall" {
            if current.is_none() || !manifest.is_file() {
                return Err("No managed installation here.".into());
            }
            let removed = setup::change_in(home, true, cc, cx, user, || {
                println!(
                    "Unload the login job and remove the board hooks. Keep the database and backups."
                );
                if !(self.confirm)()? {
                    return Ok(false);
                }
                (self.job)("bootout", &launch)?;
                Ok(true)
            })?;
            if removed {
                let down = if home.join("instance").is_file() {
                    database::down(home)
                } else {
                    Ok(())
                };
                for slot in ["current", "previous"] {
                    if selected(home, slot)?.is_some() {
                        fs::remove_file(home.join(slot))?;
                    }
                }
                down?;
                println!("Installation deactivated. Private data and release copies retained.");
            }
            return Ok(());
        }
        if cmd == "install" && current.is_none() {
            if manifest.exists() || launch.exists() {
                return Err("Existing installation found. Review it first.".into());
            }
            let id = (self.stage)(home)?;
            point(home, "current", &id)?;
            let change = setup::change_in(home, false, cc, cx, user, self.confirm);
            if !matches!(change, Ok(true)) {
                if !manifest.exists() {
                    fs::remove_file(home.join("current"))?;
                    let dir = home.join("releases").join(id);
                    for name in BINARIES {
                        fs::remove_file(dir.join(name))?;
                    }
                    fs::remove_dir(dir)?;
                }
                change?;
                return Ok(());
            }
            (self.job)("bootstrap", &launch)?;
        } else {
            let active = current.ok_or("Run install first.")?;
            if !manifest.is_file() {
                return Err("Missing setup manifest. Check the installation.".into());
            }
            setup::change_in(home, false, cc, cx, user, || Ok(false))?;
            if cmd == "install" {
                (self.job)("ensure", &launch)?;
                return Ok(());
            }
            let next = if cmd == "rollback" {
                previous.clone().ok_or("No previous release.")?
            } else {
                (self.stage)(home)?
            };
            (self.verify)(&home.join("releases").join(&next))?;
            println!(
                "Back up the database and switch from {active} to {next}. Type yes to continue."
            );
            if !(self.confirm)()? {
                return Ok(());
            }
            (self.backup)(home, false)?;
            (self.job)("bootout", &launch)?;
            let switched = (|| -> Result<()> {
                point(home, "previous", &active)?;
                point(home, "current", &next)?;
                (self.job)("bootstrap", &launch)
            })();
            if let Err(e) = switched {
                point(home, "current", &active)?;
                if let Some(prior) = previous {
                    point(home, "previous", &prior)?;
                } else if home.join("previous").is_symlink() {
                    fs::remove_file(home.join("previous"))?;
                }
                (self.job)("ensure", &launch)?;
                return Err(e);
            }
        }
        println!("Login job loaded. Review Codex /hooks. Run acb doctor before opening the board.");
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_repair_upgrade_rollback_and_remove_with_fake_profiles() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap()
            .join(Uuid::new_v4().to_string());
        let home = root.join("board");
        let cc = root.join("cc");
        let cx = root.join("cx");
        private_dir(&cc).unwrap();
        private_dir(&cx).unwrap();
        let mut ops = Installer {
            stage: |home| {
                let id = Uuid::new_v4().to_string();
                let dir = home.join("releases").join(&id);
                private_dir(&dir)?;
                for name in BINARIES {
                    fs::write(dir.join(name), b"fake binary")?
                }
                Ok(id)
            },
            verify: |_| Ok(()),
            job: |_, p| {
                assert!(p.is_file());
                Ok(())
            },
            confirm: || Ok(true),
            backup: |_, _| Ok(()),
        };
        let run = |ops: &Installer, cmd| ops.apply(&home, cmd, &root, &cc, &cx);
        run(&ops, "install").unwrap();
        let competing = fs::File::open(home.join("install.lock")).unwrap();
        competing.try_lock().unwrap();
        assert!(run(&ops, "upgrade").is_err());
        competing.unlock().unwrap();
        let first = selected(&home, "current").unwrap().unwrap();
        let hooks = fs::read_to_string(cc.join("settings.json")).unwrap();
        assert!(hooks.contains("/current/acb-hook"));
        run(&ops, "install").unwrap();
        run(&ops, "upgrade").unwrap();
        let second = selected(&home, "current").unwrap().unwrap();
        assert_ne!(first, second);
        run(&ops, "rollback").unwrap();
        assert_eq!(selected(&home, "current").unwrap().unwrap(), first);
        ops.job = |action, _| {
            if action == "bootstrap" {
                Err("injected failure".into())
            } else {
                Ok(())
            }
        };
        assert!(run(&ops, "upgrade").is_err());
        assert_eq!(selected(&home, "current").unwrap().unwrap(), first);
        assert_eq!(selected(&home, "previous").unwrap().unwrap(), second);
        run(&ops, "uninstall").unwrap();
        assert!(!cc.join("settings.json").exists());
        assert!(!cx.join("hooks.json").exists());
        assert!(home.join("releases").is_dir());
        assert!(!home.join("current").is_symlink());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn switch_is_atomic_and_rejects_unmanaged_links() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap()
            .join(Uuid::new_v4().to_string());
        private_dir(&root).unwrap();
        let first = Uuid::new_v4().to_string();
        let next = Uuid::new_v4().to_string();
        for id in [&first, &next] {
            private_dir(&root.join("releases").join(id)).unwrap();
        }
        point(&root, "current", &first).unwrap();
        assert_eq!(selected(&root, "current").unwrap(), Some(first.clone()));
        point(&root, "current", &next).unwrap();
        assert_eq!(selected(&root, "current").unwrap(), Some(next));
        point(&root, "current", &first).unwrap();
        assert_eq!(selected(&root, "current").unwrap(), Some(first));
        symlink("../foreign", root.join("previous")).unwrap();
        assert!(selected(&root, "previous").is_err());
        assert!(point(&root, "current", "../foreign").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
