//! Process liveness without shelling out: `ps` is unavailable in sandboxes and
//! minimal containers, where a failed probe used to look like "still alive" and
//! leaked locks/cache files forever.

/// True when `pid` names a process the OS still knows about.
///
/// `kill(pid, 0)` sends no signal: 0 means the process exists, `EPERM` means it
/// exists but belongs to someone else, `ESRCH` means it is gone.
pub fn process_alive(pid: u32) -> bool {
    // `pid_t` is signed: a value above i32::MAX would wrap to a negative pid, and
    // `kill(-1, 0)` asks about every process the caller may signal — always "alive".
    const MAX_PID: u32 = i32::MAX as u32;
    if pid == 0 || pid > MAX_PID {
        return false;
    }
    aliveness(pid)
}

#[cfg(unix)]
fn aliveness(pid: u32) -> bool {
    // SAFETY: signal 0 delivers nothing; it only asks the kernel about the PID.
    let result = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if result == 0 {
        return true;
    }
    matches!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::EPERM)
    )
}

/// The same question on Windows: ask for a query handle and see what the kernel says.
///
/// `ERROR_INVALID_PARAMETER` is the documented "no such process"; `ERROR_ACCESS_DENIED`
/// means the process exists but belongs to someone else, which is the `EPERM` case above.
#[cfg(windows)]
fn aliveness(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    // SAFETY: the handle is closed immediately; no memory is passed across the boundary.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if !handle.is_null() {
        unsafe { CloseHandle(handle) };
        return true;
    }
    let code = std::io::Error::last_os_error().raw_os_error();
    code == Some(ERROR_ACCESS_DENIED as i32) || code != Some(ERROR_INVALID_PARAMETER as i32)
}

/// Platforms with neither probe keep the old optimistic answer; nothing ships there.
#[cfg(not(any(unix, windows)))]
fn aliveness(_pid: u32) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_process_is_alive() {
        assert!(process_alive(std::process::id()));
    }

    #[test]
    fn pid_zero_is_never_alive() {
        assert!(!process_alive(0));
    }

    #[test]
    fn an_impossible_pid_is_not_alive() {
        // PIDs are 32-bit but no system allocates this high; ESRCH either way.
        assert!(!process_alive(u32::MAX));
    }
}
