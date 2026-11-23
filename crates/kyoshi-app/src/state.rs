use crate::daemon::{Connection, DaemonLink, Update};
use crate::hotkeys::{HotkeyStatus, Hotkeys};
use crate::tray::{Tray, TrayAction, command_for};
use kyoshi_core::{Command, LogLevel, LogQuery, LogResult, SessionId, SessionSummary, StateSnapshot};

/// What one session's page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionTab {
    Overview,
    Chat,
    Tasks,
    Transcript,
    Summaries,
    Commands,
}

impl SessionTab {
    pub const ALL: [SessionTab; 6] = [SessionTab::Overview, SessionTab::Chat, SessionTab::Tasks, SessionTab::Transcript, SessionTab::Summaries, SessionTab::Commands];

    pub fn title(self) -> &'static str {
        return match self {
            SessionTab::Overview => "Overview",
            SessionTab::Chat => "Chat",
            SessionTab::Tasks => "Tasks",
            SessionTab::Transcript => "Transcript",
            SessionTab::Summaries => "Summaries",
            SessionTab::Commands => "Commands",
        };
    }
}

/// The history pages, which ask the daemon for what they show while they are on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryPage {
    Sessions,
    Diagnostics,
}

/// What the Sessions page shows: every session, and the daemon's answers about the selected one.
pub struct SessionsView {
    pub sessions: Vec<SessionSummary>,
    /// None follows the open session.
    pub selected: Option<SessionId>,
    pub tab: SessionTab,
    pub search: String,
    pub data: Option<LogResult>,
    pub error: Option<String>,
    /// The delete button has been pressed once and waits for a second press.
    pub delete_armed: bool,
    /// Likewise for wiping the shown session's voice log.
    pub wipe_armed: bool,
}

impl Default for SessionsView {
    fn default() -> Self {
        return Self { sessions: Vec::new(), selected: None, tab: SessionTab::Overview, search: String::new(), data: None, error: None, delete_armed: false, wipe_armed: false };
    }
}

impl SessionsView {
    pub fn selected_summary(&self, open: SessionId) -> Option<&SessionSummary> {
        let id = self.selected.unwrap_or(open);
        return self.sessions.iter().find(|s| s.info.id == id);
    }
}

/// Whether a result answers what `tab` asks for the session being shown.
fn answers(result: &LogResult, tab: SessionTab, session: SessionId) -> bool {
    return match (result, tab) {
        (LogResult::Chat { session: s, .. }, SessionTab::Chat) | (LogResult::Tasks { session: s, .. }, SessionTab::Tasks) => *s == session,
        // These carry their session on every line, so an empty answer can't be told apart; the newest one wins.
        (LogResult::Transcript { lines }, SessionTab::Transcript) => lines.iter().all(|l| l.session == session),
        (LogResult::Summaries { lines }, SessionTab::Summaries) => lines.iter().all(|l| l.session == session),
        (LogResult::CommandHistory { lines }, SessionTab::Commands) => lines.iter().all(|l| l.session == session),
        _ => false,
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
    /// The End stream button has been pressed once and waits for a second press.
    pub end_armed: bool,
    pub sessions: SessionsView,
    /// The daemon's own log, for the Diagnostics page.
    pub daemon_log: Option<LogResult>,
    /// Which history page is on screen, if any.
    pub history: Option<HistoryPage>,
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
            end_armed: false,
            sessions: SessionsView::default(),
            daemon_log: None,
            history: None,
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
                self.refresh_history();
            }
            Update::Event(e) => {
                if matches!(e, kyoshi_core::Event::SessionOpened { .. }) {
                    // A stream ended: the list gains a row and the open session is a new one.
                    self.end_armed = false;
                    self.refresh_history();
                }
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

    /// The wipe-log button: the first press arms it, the second deletes the open session's log.
    pub fn press_wipe(&mut self) {
        if self.wipe_armed {
            self.wipe_armed = false;
            self.send(Command::WipeVoiceLog { session: None });
        } else {
            self.wipe_armed = true;
        }
    }

    /// End stream: the first press arms it, the second ends the live session.
    pub fn press_end(&mut self) {
        if self.end_armed {
            self.end_armed = false;
            self.send(Command::EndSession);
        } else {
            self.end_armed = true;
        }
    }

    /// The session the Sessions page is showing.
    pub fn shown_session(&self) -> SessionId {
        return self.sessions.selected.unwrap_or(self.snapshot.session.info.id);
    }

    fn session_query(&self) -> Option<LogQuery> {
        let (v, session) = (&self.sessions, self.shown_session());
        return match v.tab {
            SessionTab::Overview => None,
            SessionTab::Chat => Some(LogQuery::Chat { session, limit: 500 }),
            SessionTab::Tasks => Some(LogQuery::Tasks { session }),
            SessionTab::Transcript => {
                Some(LogQuery::Transcript { session: Some(session), search: Some(v.search.clone()).filter(|s| !s.trim().is_empty()), limit: 300 })
            }
            SessionTab::Summaries => Some(LogQuery::Summaries { session: Some(session) }),
            SessionTab::Commands => Some(LogQuery::CommandHistory { session: Some(session), limit: 300 }),
        };
    }

    fn ask(&mut self, queries: impl IntoIterator<Item = LogQuery>) {
        for q in queries {
            if let Err(e) = self.link.query(q) {
                self.sessions.error = Some(e);
                return;
            }
        }
        self.sessions.error = None;
    }

    /// Asks the daemon for what the history page on screen shows.
    pub fn refresh_history(&mut self) {
        match self.history {
            Some(HistoryPage::Sessions) => {
                let asks: Vec<LogQuery> = std::iter::once(LogQuery::Sessions).chain(self.session_query()).collect();
                self.ask(asks);
            }
            Some(HistoryPage::Diagnostics) => {
                self.ask([LogQuery::DaemonLog { from_ms: None, to_ms: None, min_level: LogLevel::Info, limit: 500 }]);
            }
            None => {}
        }
    }

    /// Called when the page on screen changes.
    pub fn set_history_page(&mut self, page: Option<HistoryPage>) {
        self.history = page;
        self.refresh_history();
    }

    pub fn show_session(&mut self, session: Option<SessionId>) {
        self.sessions.selected = session;
        self.sessions.delete_armed = false;
        self.sessions.wipe_armed = false;
        self.sessions.data = None;
        self.refresh_history();
    }

    pub fn show_session_tab(&mut self, tab: SessionTab) {
        self.sessions.tab = tab;
        self.sessions.data = None;
        self.refresh_history();
    }

    pub fn search_transcript(&mut self, text: String) {
        self.sessions.search = text;
        self.sessions.tab = SessionTab::Transcript;
        self.sessions.data = None;
        self.refresh_history();
    }

    /// Delete on the Sessions page: the first press arms it, the second deletes the shown session.
    pub fn press_delete_session(&mut self) {
        if !self.sessions.delete_armed {
            self.sessions.delete_armed = true;
            return;
        }
        let id = self.shown_session();
        self.sessions.delete_armed = false;
        self.sessions.selected = None;
        self.send(Command::DeleteSession { id });
        self.refresh_history();
    }

    fn on_query_result(&mut self, result: Result<LogResult, String>) {
        match result {
            Ok(LogResult::Sessions { sessions }) => {
                if self.sessions.selected.is_some_and(|id| !sessions.iter().any(|s| s.info.id == id)) {
                    self.sessions.selected = None;
                }
                self.sessions.sessions = sessions;
            }
            Ok(data @ LogResult::DaemonLog { .. }) => self.daemon_log = Some(data),
            // An answer to an earlier tab's or session's question is out of date by now.
            Ok(data) if answers(&data, self.sessions.tab, self.shown_session()) => self.sessions.data = Some(data),
            Ok(_) => {}
            Err(e) => self.sessions.error = Some(e),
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
        snap.session.todo.tasks.push(kyoshi_core::Task { id: TaskId(1), title: "a".into(), done: false });
        s.apply(Update::Snapshot(snap));
        assert!(s.has_snapshot);
        s.apply(Update::Event(Event::TaskDone { id: TaskId(1) }));
        assert!(s.snapshot.session.todo.tasks[0].done);

        s.apply(Update::Connection(Connection::Disconnected { reason: "gone".into() }));
        assert!(s.snapshot.session.todo.tasks[0].done, "the last known state stays visible while disconnected");
        s.apply(Update::Snapshot(StateSnapshot::default()));
        assert!(s.snapshot.session.todo.tasks.is_empty(), "a fresh snapshot replaces everything");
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
    fn ending_the_stream_takes_two_presses_and_a_new_session_disarms_it() {
        let mut s = state();
        s.press_end();
        assert!(s.end_armed);
        s.apply(Update::Event(kyoshi_core::Event::SessionOpened { state: Default::default() }));
        assert!(!s.end_armed, "the stream already ended elsewhere");
    }

    #[test]
    fn stale_answers_for_another_session_or_tab_are_dropped() {
        let mut s = state();
        s.show_session(Some(SessionId(3)));
        s.show_session_tab(SessionTab::Tasks);
        let other = LogResult::Tasks { session: SessionId(4), todo: Default::default() };
        s.apply(Update::QueryResult(Ok(other)));
        assert!(s.sessions.data.is_none());
        let chat = LogResult::Chat { session: SessionId(3), entries: vec![] };
        s.apply(Update::QueryResult(Ok(chat)));
        assert!(s.sessions.data.is_none(), "the tab moved on");
        let mine = LogResult::Tasks { session: SessionId(3), todo: Default::default() };
        s.apply(Update::QueryResult(Ok(mine)));
        assert!(s.sessions.data.is_some());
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
