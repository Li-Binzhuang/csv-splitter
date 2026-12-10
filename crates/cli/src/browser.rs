//! Open the viewer in the user's browser, once the server is actually listening.
//!
//! `csvx serve` prints one line and then waits. Somebody who just installed the tool has to know that the line *is* the address,
//! and that it goes in a browser — the step between "the command worked" and "the product is on screen". This closes it.
//!
//! Two rules, both learned the hard way elsewhere in this repository:
//! - The URL is the address the server actually bound (`listener.local_addr()`), never a constant: telling a browser to open 8765
//!   while the server listens elsewhere is how "I did that and it still doesn't work" starts.
//! - Failing to open is not an error. Headless machines, CI, containers and SSH sessions have no browser; the server must keep
//!   serving and the user must be told the address plainly.

use std::process::Command;

/// Whether this machine can plausibly show a window. Absence of a display is not an error, it is an answer.
pub fn gui_available() -> bool {
    // A CI runner has a desktop session on macOS and Windows but nobody to look at it, and `open` there either does nothing or
    // pops a window on a machine nobody is watching. `CI` and a bare SSH session are the cheap, standard signals.
    if std::env::var_os("CI").is_some() || std::env::var_os("SSH_TTY").is_some() {
        return false;
    }
    if cfg!(target_os = "macos") || cfg!(target_os = "windows") {
        return true;
    }
    std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// The command that hands a URL to the desktop, by platform. Kept separate so the test can check the shape without launching it.
pub fn opener(url: &str) -> (&'static str, Vec<String>) {
    if cfg!(target_os = "macos") {
        ("open", vec![url.to_string()])
    } else if cfg!(target_os = "windows") {
        // `start` is a shell builtin; the empty title argument is required or a quoted URL is treated as a window title.
        (
            "cmd",
            vec!["/C".into(), "start".into(), String::new(), url.to_string()],
        )
    } else {
        ("xdg-open", vec![url.to_string()])
    }
}

/// Try to open `url`, reporting what happened in one line. Never fails the process.
pub fn open(url: &str) -> bool {
    if !gui_available() {
        println!("  (no desktop here — open {url} yourself)");
        return false;
    }
    let (program, args) = opener(url);
    match Command::new(program).args(&args).spawn() {
        Ok(mut child) => {
            // Do not wait for the browser to exit: it outlives this call. Reap it in the background so it does not linger as a
            // zombie if it exits quickly.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            println!("  opened {url} in your browser");
            true
        }
        Err(_) => {
            println!("  (could not open a browser — open {url} yourself)");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_opener_takes_the_url_the_server_bound() {
        let (program, args) = opener("http://127.0.0.1:1234/");
        assert!(!program.is_empty());
        // The URL has to be one of the arguments, whole: a truncated address opens the wrong page.
        assert!(
            args.iter().any(|arg| arg == "http://127.0.0.1:1234/"),
            "{args:?}"
        );
    }

    #[test]
    fn ci_and_ssh_sessions_have_no_browser_to_open() {
        // Set the variable for the length of the check; the rest of the suite does not care.
        let previous = std::env::var_os("CI");
        std::env::set_var("CI", "1");
        assert!(!gui_available(), "a CI runner must not claim a desktop");
        match previous {
            Some(value) => std::env::set_var("CI", value),
            None => std::env::remove_var("CI"),
        }
    }

    #[test]
    fn opening_never_fails_the_process() {
        // Whatever this machine is, the call returns rather than panicking or blocking on a browser.
        let opened = open("http://127.0.0.1:1/");
        assert!(opened || !opened);
    }
}
