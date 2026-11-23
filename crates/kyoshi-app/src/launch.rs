//! Starting kyoshid from the app, and the quit question. The daemon outlives the app on purpose, so
//! chat, overlays and commands keep working when the window is closed or the app quits.

use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    AlreadyRunning,
    Started,
    /// kyoshid can't be started from here, and why.
    Unavailable(String),
}

/// The kyoshid that ships beside this app: in `Kyoshi.app/Contents/MacOS`, or next to the binary in a
/// development build.
pub fn daemon_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join("kyoshid");
    return candidate.is_file().then_some(candidate);
}

fn running(socket: &Path) -> bool {
    return UnixStream::connect(socket).is_ok();
}

/// Starts kyoshid unless it already answers on its socket. It is detached into its own process group,
/// so closing the app or its terminal doesn't stop it, and its output goes to a log file. A second
/// copy started by mistake refuses to run, so a race between two apps is harmless.
pub fn ensure_daemon(socket: &Path) -> Launch {
    if std::env::var_os("KYOSHI_NO_AUTOSTART").is_some() {
        return Launch::Unavailable("automatic start is turned off".into());
    }

    if running(socket) {
        return Launch::AlreadyRunning;
    }

    let Some(exe) = daemon_exe() else {
        return Launch::Unavailable("kyoshid was not found next to the app".into());
    };

    let log = kyoshi_core::paths::daemon_log_path();
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }

    let out = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
    {
        Ok(f) => f,
        Err(e) => return Launch::Unavailable(format!("can't open {}: {e}", log.display())),
    };

    let err = match out.try_clone() {
        Ok(f) => f,
        Err(e) => return Launch::Unavailable(e.to_string()),
    };

    return match Command::new(exe)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .process_group(0)
        .spawn()
    {
        Ok(_) => Launch::Started,
        Err(e) => Launch::Unavailable(format!("couldn't start kyoshid: {e}")),
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitChoice {
    StopDaemon,
    KeepDaemon,
    Cancel,
}

const STOP: &str = "Quit and stop kyoshid";
const KEEP: &str = "Quit, keep kyoshid running";

/// What the macOS dialog printed, as a choice. Closing it or any unknown answer cancels.
pub fn parse_choice(output: &str) -> QuitChoice {
    let text = output.trim();
    if text.contains(STOP) {
        return QuitChoice::StopDaemon;
    }
    if text.contains(KEEP) {
        return QuitChoice::KeepDaemon;
    }
    return QuitChoice::Cancel;
}

/// Asks whether to stop the daemon too. Blocks until answered, so call it off the UI thread.
pub fn ask_quit() -> QuitChoice {
    let script = format!(
        "display dialog \"kyoshid also runs your chat commands, overlays and voice log. Stop it too?\" \
         with title \"Quit Kyoshi\" buttons {{\"Cancel\", \"{KEEP}\", \"{STOP}\"}} default button \"{KEEP}\" cancel button \"Cancel\" with icon note"
    );
    return match Command::new("osascript").arg("-e").arg(script).output() {
        Ok(o) if o.status.success() => parse_choice(&String::from_utf8_lossy(&o.stdout)),
        _ => QuitChoice::Cancel,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn dialog_answers_become_choices() {
        assert_eq!(
            parse_choice("button returned:Quit and stop kyoshid\n"),
            QuitChoice::StopDaemon
        );
        assert_eq!(
            parse_choice("button returned:Quit, keep kyoshid running"),
            QuitChoice::KeepDaemon
        );
        assert_eq!(parse_choice(""), QuitChoice::Cancel);
        assert_eq!(parse_choice("button returned:Cancel"), QuitChoice::Cancel);
    }

    #[test]
    fn a_running_daemon_is_left_alone_and_a_missing_one_is_reported() {
        let dir = tempfile::Builder::new()
            .prefix("kl")
            .tempdir_in("/tmp")
            .unwrap();
        let sock = dir.path().join("k.sock");
        let _listener = UnixListener::bind(&sock).unwrap();
        assert_eq!(ensure_daemon(&sock), Launch::AlreadyRunning);
        let other = dir.path().join("none.sock");
        // No kyoshid sits beside the test binary, so there is nothing to start.
        assert!(matches!(ensure_daemon(&other), Launch::Unavailable(_)));
    }
}
