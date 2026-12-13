pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod github;
pub mod grok;
pub mod ntfy;
pub mod publication;

use std::{
    env,
    ffi::CString,
    fs, io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    process::Child,
    time::{Instant, timeout_at},
};

pub(crate) const HOST_ONLY_ENV: [&str; 1] = [github::publish::TOKEN_ENV];

pub(crate) fn resolve_executable(path: &Path) -> Option<PathBuf> {
    if path.is_absolute() {
        is_executable(path).then(|| path.to_path_buf())
    } else if path.file_name() == Some(path.as_os_str()) {
        env::var_os("PATH").and_then(|paths| {
            env::split_paths(&paths)
                .filter_map(|directory| std::path::absolute(directory.join(path)).ok())
                .find(|candidate| is_executable(candidate))
        })
    } else {
        None
    }
}

fn is_executable(path: &Path) -> bool {
    if !fs::metadata(path).is_ok_and(|entry| entry.is_file()) {
        return false;
    }
    CString::new(path.as_os_str().as_bytes()).is_ok_and(|path| unsafe {
        libc::faccessat(libc::AT_FDCWD, path.as_ptr(), libc::X_OK, libc::AT_EACCESS) == 0
    })
}

pub(crate) async fn terminate(child: &mut Child) -> io::Result<std::process::ExitStatus> {
    if let Some(id) = child.id() {
        let group = -(id as libc::pid_t);
        // The child was launched in a new group so its descendants can be stopped together.
        unsafe {
            libc::kill(group, libc::SIGTERM);
        }
        let signal_deadline = Instant::now() + Duration::from_secs(5);
        let result = timeout_at(signal_deadline, child.wait()).await;
        loop {
            if unsafe { libc::kill(group, 0) } != 0 {
                break;
            }
            if Instant::now() >= signal_deadline {
                unsafe {
                    libc::kill(group, libc::SIGKILL);
                }
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        if let Ok(status) = result {
            return status;
        }
    }
    child.wait().await
}
