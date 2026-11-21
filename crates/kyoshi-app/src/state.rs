use crate::daemon::{Connection, DaemonLink, Update};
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
}

impl AppState {
    pub fn new(link: DaemonLink) -> Self {
        return Self {
            connection: Connection::Connecting,
            snapshot: StateSnapshot::default(),
            has_snapshot: false,
            last_error: None,
            link,
        };
    }

    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Connection(c) => self.connection = c,
            Update::Snapshot(s) => {
                self.snapshot = s;
                self.has_snapshot = true;
            }
            Update::Event(e) => self.snapshot.apply(&e),
            Update::CommandFailed { error, .. } => self.last_error = Some(error),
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
}
