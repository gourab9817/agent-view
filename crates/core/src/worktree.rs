//! Linked checkouts under a project's ignored .acb-worktrees directory.
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn name_ok(name: &str) -> bool {
    name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn line(file: &Path) -> Option<String> {
    let m = fs::symlink_metadata(file).ok()?;
    if !m.is_file() || m.len() > 4096 {
        return None;
    }
    Some(fs::read_to_string(file).ok()?.trim_end().to_owned())
}

/// Read only the reciprocal, project-local Git metadata. Never follow a gitfile elsewhere.
pub fn metadata(root: &Path) -> Option<PathBuf> {
    if !name_ok(root.file_name()?.to_str()?) {
        return None;
    }
    let trees = root.parent()?;
    if trees.file_name()? != ".acb-worktrees"
        || root.canonicalize().ok()?.as_os_str() != root.as_os_str()
    {
        return None;
    }
    let base = trees.parent()?.join(".git/worktrees");
    let link = root.join(".git");
    let data = line(&link)?;
    let meta = Path::new(data.strip_prefix("gitdir: ")?);
    if meta.parent()? != base
        || !name_ok(meta.file_name()?.to_str()?)
        || meta.ancestors().take(3).any(|dir| dir.is_symlink())
        || meta.canonicalize().ok()?.as_os_str() != meta.as_os_str()
        || line(&meta.join("gitdir"))? != link.to_str()?
        || line(&meta.join("commondir"))? != "../.."
    {
        return None;
    }
    Some(meta.to_owned())
}

pub fn head(metadata: &Path) -> Option<String> {
    line(&metadata.join("HEAD"))?
        .strip_prefix("ref: refs/heads/")
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_reciprocal_local_checkout_is_trusted() {
        for name in ["", "..", "/root", "-f", "a/b", "x\n", "a b"] {
            assert!(!name_ok(name))
        }
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap()
            .join(uuid::Uuid::new_v4().to_string());
        let dir = base.join(".acb-worktrees/DEMO-1");
        let meta = base.join(".git/worktrees/DEMO-1");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&meta).unwrap();
        fs::write(dir.join(".git"), format!("gitdir: {}\n", meta.display())).unwrap();
        fs::write(meta.join("commondir"), "../..\n").unwrap();
        assert!(metadata(&dir).is_none());
        fs::write(meta.join("gitdir"), format!("{}/.git\n", dir.display())).unwrap();
        fs::write(meta.join("HEAD"), "ref: refs/heads/acb/DEMO-1\n").unwrap();
        assert_eq!(metadata(&dir), Some(meta.clone()));
        assert_eq!(head(&meta).as_deref(), Some("acb/DEMO-1"));
        fs::write(dir.join(".git"), "gitdir: /untrusted/path").unwrap();
        assert!(metadata(&dir).is_none());
        fs::remove_dir_all(base).unwrap();
    }
}
