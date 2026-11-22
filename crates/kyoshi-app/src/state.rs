use crate::daemon::{Connection, DaemonLink, Update};
use crate::hotkeys::{HotkeyStatus, Hotkeys};
use crate::tray::{Tray, TrayAction, command_for};
use kyoshi_core::{Command, StateSnapshot};

/// The app's view of the daemon. It holds no state of its own: everything here is mirrored from
/// kyoshid, and every change goes out as a command.
pub struct AppState {
    pub connection: Connection,
    pub snapshot: StateSnapshot,
    /// Whether `snapshot` has ever come from a daemon, as opposed to being the empty default.
    pub has_snapshot: bool,
    /// The last command that failed, for the UI to show.
    pub last_error: Option<String>,
    link: DaemonLink,
    hotkeys: Option<Hotkeys>,
    tray: Option<Tray>,
    /// Why global hotkeys are off, if they couldn't be started.
    pub hotkey_error: Option<String>,
    /// Why the menu-bar icon couldn't be created, if it couldn't.
    pub tray_error: Option<String>,
    /// The wipe-log button has been pressed once and waits for a second press.
    pub wipe_armed: bool,
}

impl AppState {
    pub fn new(link: DaemonLink) -> Self {
        return Self {
            connection: Connection::Connecting,
            snapshot: StateSnapshot::default(),
            has_snapshot: false,
            last_error: None,
            link,
            hotkeys: None,
            tray: None,
            hotkey_error: None,
            tray_error: None,
            wipe_armed: false,
        };
    }

    /// Turns on global hotkeys. Call once, on the main thread.
    pub fn enable_hotkeys(&mut self) {
        match Hotkeys::new() {
            Ok(h) => self.hotkeys = Some(h),
            Err(e) => self.hotkey_error = Some(e),
        }
    }

    /// Adds the menu-bar icon. Call once, on the main thread.
    pub fn enable_tray(&mut self) {
        match Tray::new() {
            Ok(t) => self.tray = Some(t),
            Err(e) => self.tray_error = Some(e),
        }
        self.sync_tray();
    }

    pub fn tray_action(&self, id: &tray_icon::menu::MenuId) -> Option<TrayAction> {
        return self.tray.as_ref().and_then(|t| t.action_for(id));
    }

    /// Sends what a menu item does, for the items that talk to the daemon.
    pub fn on_tray(&mut self, action: TrayAction) {
        if let Some(command) = command_for(action, &self.snapshot) {
            self.send(command);
        }
    }

    fn sync_tray(&mut self) {
        if let Some(t) = self.tray.as_mut() {
            t.sync(&self.snapshot);
        }
    }

    pub fn hotkey_status(&self) -> &[HotkeyStatus] {
        return self.hotkeys.as_ref().map(|h| h.status()).unwrap_or(&[]);
    }

    /// A registered hotkey was pressed: do what it is bound to.
    pub fn on_hotkey(&mut self, id: u32) {
        let Some(action) = self.hotkeys.as_ref().and_then(|h| h.action_for(id)) else {
            return;
        };
        self.send(action.command());
    }

    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Connection(c) => self.connection = c,
            Update::Snapshot(s) => {
                if let Some(h) = self.hotkeys.as_mut() {
                    h.apply(&s.info.hotkeys);
                }
                self.snapshot = s;
                self.has_snapshot = true;
            }
            Update::Event(e) => {
                self.snapshot.apply(&e);
                // The hotkey bindings are a setting, so they can change while the app runs.
                if let (kyoshi_core::Event::SettingsChanged { .. }, Some(h)) = (&e, self.hotkeys.as_mut()) {
                    h.apply(&self.snapshot.info.hotkeys);
                }
            }
            Update::CommandFailed { error, .. } => self.last_error = Some(error),
        }
        self.sync_tray();
    }

    /// The wipe-log button: the first press arms it, the second deletes the log.
    pub fn press_wipe(&mut self) {
        if self.wipe_armed {
            self.wipe_armed = false;
            self.send(Command::WipeVoiceLog);
        } else {
            self.wipe_armed = true;
        }
    }

    /// Sends a command to the daemon; a failure to send is recorded as the last error.
    pub fn send(&mut self, command: Command) {
        match self.link.send(command) {
            Ok(_) => self.last_error = None,
            Err(e) => self.last_error = Some(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::{Event, TaskId};

    fn state() -> AppState {
        let dir = tempfile::Builder::new().prefix("ka").tempdir_in("/tmp").unwrap();
        // Nothing listens on this path, so the link just keeps retrying in the background.
        let (link, _rx) = crate::daemon::start(dir.path().join("none.sock"));
        return AppState::new(link);
    }

    #[test]
    fn mirrors_snapshot_events_and_connection_changes() {
        let mut s = state();
        assert!(!s.has_snapshot);
        let mut snap = StateSnapshot::default();
        snap.todo.tasks.push(kyoshi_core::Task { id: TaskId(1), title: "a".into(), done: false });
        s.apply(Update::Snapshot(snap));
        assert!(s.has_snapshot);
        s.apply(Update::Event(Event::TaskDone { id: TaskId(1) }));
        assert!(s.snapshot.todo.tasks[0].done);

        s.apply(Update::Connection(Connection::Disconnected { reason: "gone".into() }));
        assert!(s.snapshot.todo.tasks[0].done, "the last known state stays visible while disconnected");
        s.apply(Update::Snapshot(StateSnapshot::default()));
        assert!(s.snapshot.todo.tasks.is_empty(), "a fresh snapshot replaces everything");
    }

    #[test]
    fn command_failures_and_send_errors_are_recorded() {
        let mut s = state();
        s.send(Command::ClearNotices);
        assert_eq!(s.last_error.as_deref(), Some("not connected to kyoshid"));
        s.apply(Update::CommandFailed { id: 1, error: "not found".into() });
        assert_eq!(s.last_error.as_deref(), Some("not found"));
    }

    #[test]
    fn wiping_the_voice_log_takes_two_presses() {
        let mut s = state();
        assert!(!s.wipe_armed);
        s.press_wipe();
        assert!(s.wipe_armed, "the first press only arms it");
        s.press_wipe();
        assert!(!s.wipe_armed, "the second press sends the wipe and disarms");
    }
}
