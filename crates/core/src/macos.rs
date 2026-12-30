//! Darwin socket credentials and process birth times. Never inspect arguments.
#![allow(unsafe_code)]
use std::{
    mem::{MaybeUninit, size_of},
    os::fd::RawFd,
};
pub fn peer(fd: RawFd) -> Option<i32> {
    let mut pid = 0i32;
    let mut len = size_of::<i32>() as libc::socklen_t;
    // SAFETY: the kernel writes at most len bytes into pid.
    let ok = unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_LOCAL,
            libc::LOCAL_PEERPID,
            (&mut pid as *mut i32).cast(),
            &mut len,
        )
    };
    (ok == 0 && pid > 0).then_some(pid)
}
fn info(pid: i32) -> Option<libc::proc_bsdinfo> {
    if pid <= 0 {
        return None;
    }
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: only read a complete kernel record after checking its length.
    let count = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if count != size {
        return None;
    }
    let info = unsafe { info.assume_init() };
    Some(info)
}
pub fn process(pid: i32) -> Option<(i32, i64, String)> {
    let info = info(pid)?;
    let name: Vec<_> = info
        .pbi_comm
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    Some((
        info.pbi_ppid as i32,
        (info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec) as i64,
        String::from_utf8_lossy(&name).into_owned(),
    ))
}
pub fn agent(mut pid: i32) -> Option<(i32, i64, String)> {
    for _ in 0..48 {
        let (parent, birth, name) = process(pid)?;
        if let Some(brand) = crate::brands::by_process(&name) {
            return Some((pid, birth, brand.id.into()));
        }
        pid = parent;
    }
    None
}
pub fn tty(pid: i32) -> Option<String> {
    let dev = info(pid)?.e_tdev as u64;
    if dev == 0 || dev == u32::MAX as u64 {
        return None;
    }
    use std::os::unix::fs::MetadataExt;
    let path = format!("/dev/ttys{:03}", dev & 0xffffff);
    (std::fs::metadata(&path).ok()?.rdev() == dev).then_some(path)
}
// Apple Terminal can have a system-owned login ancestor. The full BSD
// record is restricted to the same user. For parents we need only PID and name.
fn parent_info(pid: i32) -> Option<(i32, String)> {
    if pid <= 1 {
        return None;
    }
    let mut buf = MaybeUninit::<libc::proc_bsdshortinfo>::uninit();
    let size = size_of::<libc::proc_bsdshortinfo>() as i32;
    // SAFETY: the flavor and buffer have the same C layout. Inspect only a full record.
    let n = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDT_SHORTBSDINFO,
            0,
            buf.as_mut_ptr().cast(),
            size,
        )
    };
    if n != size {
        return None;
    }
    let row = unsafe { buf.assume_init() };
    if row.pbsi_pid != pid as u32 {
        return None;
    }
    let bytes = row
        .pbsi_comm
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    Some((row.pbsi_ppid as i32, String::from_utf8(bytes).ok()?))
}

/// Require the original same-user CLI identity and a complete non-agent ancestry.
pub fn human_cli(pid: i32) -> Result<(), &'static str> {
    let (parent, _, name) = process(pid).ok_or("macOS could not verify the calling process")?;
    if name != "acb" {
        return Err("the calling process is not acb");
    }
    check_parents(parent, parent_info)
}

fn check_parents(
    mut pid: i32,
    lookup: impl Fn(i32) -> Option<(i32, String)>,
) -> Result<(), &'static str> {
    for _ in 0..64 {
        if pid == 1 {
            return Ok(());
        }
        let (next, name) = lookup(pid)
            .filter(|(_, name)| !name.is_empty())
            .ok_or("macOS could not verify the terminal ancestry")?;
        let lower = name.to_ascii_lowercase();
        if crate::brands::by_process(&name).is_some()
            || lower.contains("claude")
            || lower.contains("codex")
        {
            return Err("an agent is in the terminal ancestry");
        }
        pid = next;
    }
    Err("the terminal ancestry exceeded the verification limit")
}

pub fn hour(epoch: u64) -> u64 {
    let mut tm = MaybeUninit::<libc::tm>::uninit();
    // SAFETY: localtime_r fills tm before returning a non-null pointer.
    unsafe {
        if libc::localtime_r(&(epoch as libc::time_t), tm.as_mut_ptr()).is_null() {
            return 0;
        }
        tm.assume_init().tm_hour as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_record_matches_own_full_record() {
        let pid = std::process::id() as i32;
        let (parent, _, name) = process(pid).unwrap();
        assert_eq!(parent_info(pid), Some((parent, name)));
    }
    #[test]
    fn terminal_login_is_traversed_and_never_trusted_as_an_endpoint() {
        let chain = |last: &str| {
            check_parents(4, |pid| match pid {
                4 => Some((3, "zsh".into())),
                3 => Some((2, "login".into())),
                2 => Some((1, last.into())),
                _ => None,
            })
        };
        assert!(chain("Terminal").is_ok());
        for name in ["codex", "Claude", "opencode", ""] {
            assert!(chain(name).is_err());
        }
        assert!(check_parents(2, |_| None).is_err());
        assert!(check_parents(2, |pid| Some((pid, "zsh".into()))).is_err());
    }
}
