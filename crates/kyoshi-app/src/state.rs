use crate::daemon::{Connection, DaemonLink, Update};
use crate::hotkeys::{HotkeyStatus, Hotkeys};
use crate::tray::{Tray, TrayAction, command_for};
use kyoshi_core::{Command, LogLevel, LogQuery, LogResult, StateSnapshot, StreamInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogTab {
    Transcript,
    Summaries,
    Commands,
    Daemon,
}

impl LogTab {
    pub const ALL: [LogTab; 4] = [LogTab::Transcript, LogTab::Summaries, LogTab::Commands, LogTab::Daemon];

    pub fn title(self) -> &'static str {
        return match self {
            LogTab::Transcript => "Transcript",
            LogTab::Summaries => "Summaries",
            LogTab::Commands => "Commands",
            LogTab::Daemon => "Daemon log",
        };
    }
}

/// What the Logs page shows: the daemon's answers to the questions the page asked.
pub struct LogsView {
    pub tab: LogTab,
    /// The stream being looked at; None is all of them.
    pub stream: Option<String>,
    pub search: String,
    pub streams: Vec<StreamInfo>,
    pub data: Option<LogResult>,
    pub error: Option<String>,
    /// Whether the Logs page is the one on screen.
    pub active: bool,
}

impl Default for LogsView {
    fn default() -> Self {
        return Self { tab: LogTab::Transcript, stream: None, search: String::new(), streams: Vec::new(), data: None, error: None, active: false };
    }
}

fn tab_of(result: &LogResult) -> Option<LogTab> {
    return match result {
        LogResult::Streams { .. } => None,
        LogResult::Transcript { .. } => Some(LogTab::Transcript),
        LogResult::Summaries { .. } => Some(LogTab::Summaries),
        LogResult::CommandHistory { .. } => Some(LogTab::Commands),
        LogResult::DaemonLog { .. } => Some(LogTab::Daemon),
    };
}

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
    pub logs: LogsView,
    /// A fresh connection should ask the daemon to run its readiness checks when its snapshot arrives.
    health_pending: bool,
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
            logs: LogsView::default(),
            health_pending: true,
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

    /// The checks only this app can make, for the readiness list.
    pub fn local_health(&self) -> Vec<kyoshi_core::HealthItem> {
        return crate::format::local_health(self.hotkey_status(), self.hotkey_error.as_deref(), self.tray_error.as_deref());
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
            Update::Connection(c) => {
                if c == Connection::Connected {
                    self.health_pending = true;
                }
                self.connection = c;
            }
            Update::Snapshot(s) => {
                if let Some(h) = self.hotkeys.as_mut() {
                    h.apply(&s.info.hotkeys);
                }
                self.snapshot = s;
                self.has_snapshot = true;
                if std::mem::take(&mut self.health_pending) {
                    self.send(Command::CheckHealth);
                }
                if self.logs.active {
                    self.refresh_logs();
                }
            }
            Update::Event(e) => {
                self.snapshot.apply(&e);
                // The hotkey bindings are a setting, so they can change while the app runs.
                if let (kyoshi_core::Event::SettingsChanged { .. }, Some(h)) = (&e, self.hotkeys.as_mut()) {
                    h.apply(&self.snapshot.info.hotkeys);
                }
            }
            Update::CommandFailed { error, .. } => self.last_error = Some(error),
            Update::QueryResult(result) => self.on_query_result(result),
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

    fn log_query(&self) -> LogQuery {
        let l = &self.logs;
        return match l.tab {
            LogTab::Transcript => LogQuery::Transcript { stream: l.stream.clone(), search: Some(l.search.clone()).filter(|s| !s.trim().is_empty()), limit: 300 },
            LogTab::Summaries => LogQuery::Summaries { stream: l.stream.clone() },
            LogTab::Commands => LogQuery::CommandHistory { stream: l.stream.clone(), limit: 300 },
            LogTab::Daemon => {
                // A stream's own part of the daemon log: from when it began to a minute after its last record.
                let range = l.stream.as_ref().and_then(|id| l.streams.iter().find(|s| &s.id == id));
                LogQuery::DaemonLog { from_ms: range.map(|s| s.first_ms), to_ms: range.map(|s| s.last_ms + 60_000), min_level: LogLevel::Info, limit: 500 }
            }
        };
    }

    /// Asks the daemon for the streams and for what the current tab shows.
    pub fn refresh_logs(&mut self) {
        let asks = [LogQuery::Streams, self.log_query()];
        for q in asks {
            if let Err(e) = self.link.query(q) {
                self.logs.error = Some(e);
                return;
            }
        }
        self.logs.error = None;
    }

    /// Called when the Logs page comes on or off screen.
    pub fn set_logs_active(&mut self, active: bool) {
        self.logs.active = active;
        if active {
            self.refresh_logs();
        }
    }

    pub fn show_log_tab(&mut self, tab: LogTab) {
        self.logs.tab = tab;
        self.logs.data = None;
        self.refresh_logs();
    }

    pub fn show_log_stream(&mut self, stream: Option<String>) {
        self.logs.stream = stream;
        self.logs.data = None;
        self.refresh_logs();
    }

    pub fn search_logs(&mut self, text: String) {
        self.logs.search = text;
        self.logs.tab = LogTab::Transcript;
        self.logs.data = None;
        self.refresh_logs();
    }

    fn on_query_result(&mut self, result: Result<LogResult, String>) {
        match result {
            Ok(LogResult::Streams { streams }) => {
                if self.logs.stream.as_ref().is_some_and(|id| !streams.iter().any(|s| &s.id == id)) {
                    self.logs.stream = None;
                }
                self.logs.streams = streams;
            }
            // An answer to an earlier tab's question is out of date by now.
            Ok(data) if tab_of(&data) == Some(self.logs.tab) => self.logs.data = Some(data),
            Ok(_) => {}
            Err(e) => self.logs.error = Some(e),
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
