//! Safe wrapper around Linux `inotify` (no-op fallback on non-Linux targets).

use std::path::Path;

#[cfg(target_os = "linux")]
pub const WATCH_FILE_MASK: u32 = libc::IN_MODIFY
    | libc::IN_CLOSE_WRITE
    | libc::IN_ATTRIB
    | libc::IN_MOVE_SELF
    | libc::IN_DELETE_SELF;

#[cfg(target_os = "linux")]
pub const WATCH_DIR_MASK: u32 =
    libc::IN_MODIFY | libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_ATTRIB;

#[cfg(target_os = "linux")]
pub const WATCH_EXPLORER_DIR_MASK: u32 = libc::IN_MODIFY
    | libc::IN_CLOSE_WRITE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_ATTRIB;

#[cfg(not(target_os = "linux"))]
pub const WATCH_FILE_MASK: u32 = 0;
#[cfg(not(target_os = "linux"))]
pub const WATCH_DIR_MASK: u32 = 0;
#[cfg(not(target_os = "linux"))]
pub const WATCH_EXPLORER_DIR_MASK: u32 = 0;

/// Owns a non-blocking `inotify` file descriptor on Linux and closes it on drop.
#[derive(Debug)]
pub struct InotifyHandle {
    #[cfg(target_os = "linux")]
    fd: libc::c_int,
}

impl InotifyHandle {
    pub fn new() -> Option<Self> {
        #[cfg(target_os = "linux")]
        {
            // SAFETY: `inotify_init1` takes only flag bits and returns a new fd or -1.
            let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
            (fd >= 0).then_some(Self { fd })
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }

    pub fn add_watch(&self, path: &Path, mask: u32) -> Option<i32> {
        #[cfg(target_os = "linux")]
        {
            let c_path = path_to_cstring(path)?;
            // SAFETY: `self.fd` is a valid open inotify fd owned by `self`, and `c_path` is NUL-terminated.
            let wd = unsafe { libc::inotify_add_watch(self.fd, c_path.as_ptr(), mask) };
            (wd >= 0).then_some(wd)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (path, mask);
            None
        }
    }

    pub fn remove_watch(&self, wd: i32) {
        #[cfg(target_os = "linux")]
        {
            // SAFETY: `self.fd` is a valid open inotify fd owned by `self`.
            unsafe {
                libc::inotify_rm_watch(self.fd, wd);
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = wd;
        }
    }

    /// Drains all pending events without blocking. Returns `true` if any events were present.
    pub fn drain_events(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            let mut buf = [0u8; 4096];
            // SAFETY: `self.fd` is open and non-blocking; `buf` is valid for writes of `buf.len()` bytes.
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 {
                return false;
            }
            while unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) }
                > 0
            {}
            true
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for InotifyHandle {
    fn drop(&mut self) {
        // SAFETY: `self.fd` is uniquely owned by `self` and closed once on drop.
        unsafe {
            libc::close(self.fd);
        }
    }
}

#[cfg(target_os = "linux")]
fn path_to_cstring(path: &Path) -> Option<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(path.as_os_str().as_bytes()).ok()
}
