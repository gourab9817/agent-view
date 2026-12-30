//! Reviewable, reversible per-profile configuration changes.
use acb_core::{Result, atomic, private_dir};
use serde_json::{Value, json};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) fn profiles(home: &Path) -> Result<(PathBuf, PathBuf)> {
    let user = PathBuf::from(env::var_os("HOME").ok_or("HOME unset")?);
    let cc = PathBuf::from(env::var_os("CLAUDE_CONFIG_DIR").ok_or("Choose CLAUDE_CONFIG_DIR")?);
    let cx = PathBuf::from(env::var_os("CODEX_HOME").ok_or("Choose CODEX_HOME")?);
    let paths = [home, cc.as_path(), cx.as_path()];
    if env::var_os("ACB_HOME").is_none()
        || cc.starts_with(user.join(".claude"))
        || cx.starts_with(user.join(".codex"))
        || paths.iter().any(|p| {
            !p.is_absolute()
                || p.parent().is_none()
                || **p == user
                || p.ancestors().any(|part| part.is_symlink())
        })
        || paths.iter().enumerate().any(|(i, p)| {
            paths
                .iter()
                .enumerate()
                .any(|(j, q)| i != j && p.starts_with(q))
        })
        || !cc.is_dir()
        || !cx.is_dir()
        || cc.canonicalize()? != cc
        || cx.canonicalize()? != cx
    {
        return Err("Choose explicit, separate personal ACB_HOME, CLAUDE_CONFIG_DIR and CODEX_HOME directories.".into());
    }
    Ok((cc, cx))
}
fn binary(home: &Path, name: &str) -> Result<PathBuf> {
    let installed = home.join("current").join(name);
    if installed.is_file() {
        return Ok(installed);
    }
    Ok(env::current_exe()?.with_file_name(name))
}
pub(crate) fn quoted(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', "'\"'\"'"))
}
fn example(brand: &str, home: &Path) -> Result<Value> {
    let text = if brand == "codex" {
        include_str!("../../../config/codex-hooks.example.json")
    } else {
        include_str!("../../../config/claude-hooks.example.json")
    };
    let mut examples: Value = serde_json::from_str(text)?;
    for (event, rows) in examples["hooks"].as_object_mut().ok_or("bad template")? {
        for row in rows.as_array_mut().ok_or("bad group")? {
            let cmd = &mut row["hooks"][0];
            let mode = if event == "PreToolUse" { " --pre" } else { "" };
            cmd["command"] = json!(format!(
                "ACB_HOME={} {} {brand}{mode}",
                quoted(home),
                quoted(&binary(home, "acb-hook")?)
            ));
        }
    }
    Ok(examples)
}
fn merge_json(before: &[u8], add: &Value) -> Result<Vec<u8>> {
    let mut doc = if before.is_empty() {
        json!({})
    } else {
        serde_json::from_slice::<Value>(before)?
    };
    let hooks = doc
        .as_object_mut()
        .ok_or("expected settings object")?
        .entry("hooks")
        .or_insert(json!({}))
        .as_object_mut()
        .ok_or("expected hooks object")?;
    for (name, rows) in add["hooks"].as_object().ok_or("bad template")? {
        let list = hooks
            .entry(name)
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or("expected hook array")?;
        for item in rows.as_array().ok_or("bad template")? {
            if !list.contains(item) {
                list.push(item.clone())
            }
        }
    }
    Ok(serde_json::to_vec_pretty(&doc)?)
}
fn merge_toml(before: &[u8], add: &Value) -> Result<Vec<u8>> {
    // Append whole array entries. Moving table nodes between documents can
    // interleave their original positions and reorder existing commands.
    let mut text = std::str::from_utf8(before)?.to_owned();
    let old = serde_json::to_value(toml::from_str::<toml::Table>(&text)?)?;
    let mut extra = json!({"hooks":{}});
    for (name, rows) in add["hooks"].as_object().ok_or("bad template")? {
        for row in rows.as_array().ok_or("expected hook list")? {
            if !old["hooks"][name]
                .as_array()
                .is_some_and(|items| items.contains(row))
            {
                if extra["hooks"][name].is_null() {
                    extra["hooks"][name] = json!([])
                }
                extra["hooks"][name]
                    .as_array_mut()
                    .ok_or("bad hook")?
                    .push(row.clone());
            }
        }
    }
    if extra["hooks"].as_object().is_some_and(|h| !h.is_empty()) {
        let addition = toml::to_string(&extra)?;
        text.push('\n');
        text.push_str(addition.strip_prefix("[hooks]\n").unwrap_or(&addition));
        toml::from_str::<toml::Table>(&text)?;
    }
    Ok(text.into_bytes())
}
fn escaped(p: &Path) -> String {
    p.to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn plist(home: &Path, cc: &Path, cx: &Path, user: &Path) -> Result<Vec<u8>> {
    let exe = escaped(&binary(home, "acb")?);
    let path = escaped(home);
    let bin = escaped(&user.join(".local/bin"));
    let cc = escaped(cc);
    let cx = escaped(cx);
    Ok(format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>local.acb.serve</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>boot</string><string>--start-rancher</string></array>
<key>ThrottleInterval</key><integer>30</integer>
<key>EnvironmentVariables</key><dict>
<key>PATH</key><string>{bin}:/opt/homebrew/bin:/opt/homebrew/opt/postgresql@18/bin:/usr/bin:/bin</string>
<key>ACB_HOME</key><string>{path}</string>
<key>ACB_DB_PORT</key><string>{}</string>
<key>ACB_CLAUDE_TRANSCRIPTS</key><string>{cc}/projects</string>
<key>ACB_CODEX_TRANSCRIPTS</key><string>{cx}/sessions</string>
<key>CLAUDE_CONFIG_DIR</key><string>{cc}</string><key>CODEX_HOME</key><string>{cx}</string>
</dict><key>RunAtLoad</key><true/><key>KeepAlive</key><true/>
<key>StandardErrorPath</key><string>{path}/logs/service.log</string>
</dict></plist>"#,crate::database::port()?).into_bytes())
}
fn read_or_empty(path: &Path) -> Result<Vec<u8>> {
    if path.is_symlink() {
        return Err("Refusing symlinked settings".into());
    }
    match fs::read(path) {
        Ok(v) => Ok(v),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}
pub fn change(home: &Path, undo: bool) -> Result<()> {
    let (cc, cx) = profiles(home)?;
    if home.join("current").is_symlink() {
        return Err("Use install or uninstall for a managed release.".into());
    }
    let user = PathBuf::from(env::var_os("HOME").ok_or("HOME missing")?);
    change_in(home, undo, &cc, &cx, &user, confirm).map(|_| ())
}
pub(crate) fn confirm() -> Result<bool> {
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim() == "yes")
}
pub(crate) fn change_in(
    home: &Path,
    undo: bool,
    cc: &Path,
    cx: &Path,
    user: &Path,
    confirm: impl FnOnce() -> Result<bool>,
) -> Result<bool> {
    let backup = home.join("hook-backups");
    let manifest = backup.join("manifest.json");
    if manifest.exists() {
        let entries: Vec<Value> = serde_json::from_slice(&fs::read(&manifest)?)?;
        if entries.len() != 3
            || entries[0]["path"] != json!(cc.join("settings.json"))
            || ![cx.join("config.toml"), cx.join("hooks.json")]
                .iter()
                .any(|path| entries[1]["path"] == json!(path))
            || entries[2]["path"] != json!(user.join("Library/LaunchAgents/local.acb.serve.plist"))
        {
            return Err("Profile selection differs from this installation.".into());
        }
    }
    if manifest.exists() != undo {
        if !undo {
            let saved: Vec<Value> = serde_json::from_slice(&fs::read(&manifest)?)?;
            for (n, entry) in saved.iter().enumerate() {
                let path = Path::new(entry["path"].as_str().ok_or("backup path missing")?);
                if read_or_empty(path)? != fs::read(backup.join(format!("{n}.after")))? {
                    return Err("Installed settings changed. Review backups manually.".into());
                }
            }
        }
        println!("No changes needed.");
        return Ok(true);
    }
    let mut changes = vec![];
    if undo {
        let saved: Vec<Value> = serde_json::from_slice(&fs::read(&manifest)?)?;
        for (n, item) in saved.into_iter().enumerate() {
            let path = PathBuf::from(item["path"].as_str().ok_or("missing path")?);
            let current = read_or_empty(&path)?;
            let old = fs::read(backup.join(format!("{n}.before")))?;
            let installed = fs::read(backup.join(format!("{n}.after")))?;
            if current != installed && current != old {
                return Err("Settings changed. Refusing to overwrite later edits.".into());
            }
            changes.push((path, current, old, item["created"] == true));
        }
    } else {
        let config = cx.join("config.toml");
        let inline = config.exists()
            && std::str::from_utf8(&read_or_empty(&config)?)?
                .parse::<toml_edit::DocumentMut>()?
                .contains_key("hooks");
        let codex = if inline {
            config
        } else {
            cx.join("hooks.json")
        };
        for (path, brand) in [(cc.join("settings.json"), "claude_code"), (codex, "codex")] {
            let before = read_or_empty(&path)?;
            let hooks = example(brand, home)?;
            let after = if brand == "codex" && inline {
                merge_toml(&before, &hooks)?
            } else {
                merge_json(&before, &hooks)?
            };
            println!(
                "Append the following entries to {} while retaining existing hooks:\n{}",
                path.display(),
                serde_json::to_string_pretty(&hooks)?
            );
            changes.push((path, before, after, false));
        }
        let launch = user.join("Library/LaunchAgents/local.acb.serve.plist");
        let old = read_or_empty(&launch)?;
        if !old.is_empty() {
            return Err("LaunchAgent already exists. Review it first.".into());
        }
        let data = plist(home, cc, cx, user)?;
        println!("{}", String::from_utf8_lossy(&data));
        changes.push((launch, old, data, false));
    }
    for (path, _, _, remove) in &changes {
        println!(
            "{} {}",
            if *remove {
                "Remove"
            } else if undo {
                "Restore"
            } else {
                "Write"
            },
            path.display()
        );
    }
    println!("Type yes to apply all changes. Anything else cancels.");
    if !confirm()? {
        println!("Cancelled.");
        return Ok(false);
    }
    private_dir(home)?;
    private_dir(&backup)?;
    private_dir(&home.join("logs"))?;
    if !undo {
        let mut records = vec![];
        for (n, (path, before, after, _)) in changes.iter().enumerate() {
            atomic(&backup.join(format!("{n}.before")), before)?;
            atomic(&backup.join(format!("{n}.after")), after)?;
            records.push(json!({"path":path,"created":!path.exists()}));
        }
        atomic(&manifest, &serde_json::to_vec(&records)?)?;
    }
    for (path, before, after, remove) in changes {
        if read_or_empty(&path)? != before {
            return Err("File changed during confirmation. Run undo after review.".into());
        }
        if remove {
            if path.exists() {
                fs::remove_file(path)?
            }
        } else {
            fs::create_dir_all(path.parent().ok_or("no parent")?)?;
            atomic(&path, &after)?;
        }
    }
    if undo {
        fs::remove_file(manifest)?;
    }
    Ok(true)
}
// A manifest alone does not establish that a hook is present or trusted.
fn hook_files(home: &Path, cc: &Path, cx: &Path) -> Value {
    let backup = home.join("hook-backups");
    let mut status = json!({"claude_code":"missing","codex":"missing"});
    let Ok(bytes) = read_or_empty(&backup.join("manifest.json")) else {
        return status;
    };
    let Ok(rows) = serde_json::from_slice::<Vec<Value>>(&bytes) else {
        return status;
    };
    for (n, brand) in ["claude_code", "codex"].iter().enumerate() {
        let Some(path) = rows.get(n).and_then(|r| r["path"].as_str()).map(Path::new) else {
            continue;
        };
        if (n == 0 && path != cc.join("settings.json"))
            || (n == 1 && path != cx.join("config.toml") && path != cx.join("hooks.json"))
        {
            continue;
        }
        let Ok(actual) = read_or_empty(path) else {
            continue;
        };
        if actual.is_empty() {
            continue;
        }
        status[brand] = json!(if read_or_empty(&backup.join(format!("{n}.after")))
            .is_ok_and(|saved| saved == actual)
            && String::from_utf8_lossy(&actual).contains("--pre")
        {
            "configured"
        } else {
            "changed"
        });
    }
    status
}
pub fn hooks(home: &Path) -> Value {
    let unavailable = |reason: &str| json!({"claude_code":reason,"codex":reason});
    if !home.join("hook-backups/manifest.json").is_file() {
        return unavailable("unmanaged");
    }
    let Ok((cc, cx)) = profiles(home) else {
        return unavailable("unverified");
    };
    let path = home.join("current/acb-hook");
    if !path.is_file() || crate::ops::signature(&path) == "invalid" {
        return unavailable("missing");
    }
    hook_files(home, &cc, &cx)
}

pub fn health(home: &Path, db: bool) -> Value {
    let hook = binary(home, "acb-hook").ok().filter(|p| p.is_file());
    let signed = |p: &Path| {
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict"])
            .arg(p)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let version = Command::new("/usr/bin/plutil")
        .args([
            "-extract",
            "CFBundleShortVersionString",
            "raw",
            "/Applications/Ghostty.app/Contents/Info.plist",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let ghost = version
        .as_deref()
        .and_then(|v| v.split_once('.'))
        .and_then(|(a, b)| {
            Some((
                a.parse::<u32>().ok()?,
                b.split('.').next()?.parse::<u32>().ok()?,
            ))
        })
        .is_some_and(|v| v >= (1, 4));
    let failures = fs::read(home.join("run/health.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .unwrap_or(json!({}));
    json!({"checkout_hooks":hooks(home),"signing":{"service":env::current_exe().ok().map(|p|crate::ops::signature(&p)),"hook":hook.as_deref().map(crate::ops::signature)},
    "automation":"Verify Terminal, Ghostty and notification permissions manually.",
    "failures":failures,"database":db,"hook":hook.is_some(),"signed":hook.as_deref().is_some_and(signed)&&env::current_exe().is_ok_and(|p|signed(&p)),
 "configured":home.join("hook-backups/manifest.json").exists(),"codex_trust":"Review /hooks in Codex. Trust cannot be inferred from the settings file.",
 "ghostty_version":version,"ghostty_supported":ghost,"service":std::os::unix::net::UnixStream::connect(home.join("run/acb.sock")).is_ok()})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_noop_drift_and_byte_exact_undo() {
        let root = env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let home = root.join("board");
        let cc = root.join("fake-a");
        let cx = root.join("fake-b");
        private_dir(&cc).unwrap();
        private_dir(&cx).unwrap();
        let one = cc.join("settings.json");
        let two = cx.join("config.toml");
        let original = br#"{ "plugins": ["my-plugin"], "hooks": {"Stop": []} }"#;
        let inline = b"# preserved\n[hooks]\n[[hooks.Stop]]\nmatcher = 'first'\n";
        fs::write(&one, original).unwrap();
        fs::write(&two, inline).unwrap();
        let run = |undo, yes| change_in(&home, undo, &cc, &cx, &root, || Ok(yes));
        run(false, false).unwrap();
        assert_eq!(fs::read(&one).unwrap(), original);
        assert!(!home.exists());
        run(false, true).unwrap();
        let job =
            fs::read_to_string(root.join("Library/LaunchAgents/local.acb.serve.plist")).unwrap();
        assert!(job.contains("<string>boot</string>") && job.contains("--start-rancher"));
        assert!(change_in(&home, true, &cx, &cc, &root, || panic!("wrong profiles")).is_err());
        assert_eq!(hook_files(&home, &cc, &cx)["claude_code"], "configured");
        assert_eq!(hook_files(&home, &cc, &cx)["codex"], "configured");
        let installed = fs::read(&two).unwrap();
        assert!(
            installed.starts_with(inline),
            "{:.300}",
            String::from_utf8_lossy(&installed)
        );
        assert!(fs::read_to_string(&one).unwrap().contains("my-plugin"));
        change_in(&home, false, &cc, &cx, &root, || panic!("prompted twice")).unwrap();
        fs::write(&two, b"# later edits").unwrap();
        assert_eq!(hook_files(&home, &cc, &cx)["codex"], "changed");
        fs::remove_file(&two).unwrap();
        assert_eq!(hook_files(&home, &cc, &cx)["codex"], "missing");
        fs::write(&two, b"# later edits").unwrap();
        assert!(run(true, true).is_err());
        fs::write(&two, installed).unwrap();
        run(true, true).unwrap();
        assert_eq!(fs::read(&one).unwrap(), original);
        assert_eq!(fs::read(&two).unwrap(), inline);
        assert!(
            !root
                .join("Library/LaunchAgents/local.acb.serve.plist")
                .exists()
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn merge_twice_keeps_comments() {
        let old = b"# sample\n[hooks]\n# keep this\n[[hooks.Stop]]\nmatcher = 'sample'\n";
        let example = example("codex", Path::new("/tmp/test")).unwrap();
        let after = merge_toml(old, &example).unwrap();
        assert!(String::from_utf8_lossy(&after).contains("# keep this"));
        assert_eq!(merge_toml(&after, &example).unwrap(), after);
        let json = merge_json(br#"{"plugins":["test"]}"#, &example).unwrap();
        assert_eq!(merge_json(&json, &example).unwrap(), json);
    }
}
