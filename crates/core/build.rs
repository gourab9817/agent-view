// Compile adapter identities into both executables without loading plugins in a hook.
use std::{collections::BTreeSet, env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let root = "../adapters/src";
    println!("cargo:rerun-if-changed={root}");
    let mut rows = Vec::new();
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path().join("brand.txt");
        if !path.is_file() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        let manifest = fs::read_to_string(path)?;
        let mut lines = manifest.lines();
        let label = lines.next().unwrap_or("").trim();
        let processes = lines.collect::<Vec<_>>();
        if !id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            || label.is_empty()
            || label.chars().any(char::is_control)
            || processes.is_empty()
            || processes.iter().any(|&name| {
                name.is_empty()
                    || name.len() > 16
                    || !name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
                    || matches!(
                        name,
                        "sh" | "zsh"
                            | "bash"
                            | "python"
                            | "python3"
                            | "node"
                            | "bun"
                            | "acb"
                            | "acb-hook"
                    )
                    || !names.insert(name.to_owned())
            })
        {
            return Err(io::Error::other(format!(
                "Invalid or duplicate adapter identity in {id}"
            )));
        }
        // Brand discovery can add observers. It cannot grant permission or work controls.
        let controls = matches!(id.as_str(), "claude_code" | "codex");
        rows.push(format!(
            "Brand {{id:{id:?},label:{label:?},processes:&{processes:?},controls:{controls}}}"
        ));
    }
    rows.sort();
    let out =
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("Missing Cargo output directory"))?;
    fs::write(
        PathBuf::from(out).join("brands.rs"),
        format!("&[{}]", rows.join(",")),
    )
}
