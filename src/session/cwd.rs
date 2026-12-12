//! Current working directory of another process (macOS `proc_pidinfo`).
use std::ffi::{CStr, c_int, c_void};
use std::path::PathBuf;

const PROC_PIDVNODEPATHINFO: c_int = 9;
/// `struct vnode_info` (stat 136 bytes + type, pad, fsid) precedes the path.
const PATH_OFFSET: usize = 152;
const PATH_MAX: usize = 1024;
/// `struct proc_vnodepathinfo`: current and root directory, each with its path.
const INFO_SIZE: usize = 2 * (PATH_OFFSET + PATH_MAX);

unsafe extern "C" {
    fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, buffer: *mut c_void, size: c_int) -> c_int;
}

pub fn process_directory(pid: u32) -> Option<PathBuf> {
    let mut buffer = [0u8; INFO_SIZE];
    let written = unsafe {
        proc_pidinfo(
            c_int::try_from(pid).ok()?,
            PROC_PIDVNODEPATHINFO,
            0,
            buffer.as_mut_ptr().cast(),
            INFO_SIZE as c_int,
        )
    };
    if written < INFO_SIZE as c_int {
        return None;
    }
    let path = CStr::from_bytes_until_nul(&buffer[PATH_OFFSET..PATH_OFFSET + PATH_MAX]).ok()?;
    let path = PathBuf::from(path.to_str().ok()?);
    path.is_absolute().then_some(path)
}

/// True when `pid` (a session leader) owns its terminal's foreground process group.
pub fn shell_is_foreground(pid: u32) -> bool {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as c_int;
    let read = unsafe {
        libc::proc_pidinfo(pid as c_int, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size)
    };
    read == size && info.e_tpgid == info.pbi_pgid
}
