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
        let brand = match name.as_str() {
            "claude" | "claude-code" => "claude_code",
            "codex" | "codex-aarch64-ap" | "codex-x86_64-ap" => "codex",
            _ => {
                pid = parent;
                continue;
            }
        };
        return Some((pid, birth, brand.into()));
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
/// An incomplete ancestor chain is never evidence of a human launch.
pub fn human_cli(pid: i32) -> bool {
    let Some((mut parent, _, name)) = process(pid) else {
        return false;
    };
    if name != "acb" {
        return false;
    }
    for _ in 0..64 {
        if parent == 1 {
            return true;
        }
        let Some((next, _, comm)) = process(parent) else {
            return false;
        };
        if comm.to_lowercase().contains("claude") || comm.to_lowercase().contains("codex") {
            return false;
        }
        parent = next;
    }
    false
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
