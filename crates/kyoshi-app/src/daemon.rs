//! The connection to kyoshid. One OS thread owns the socket and blocks on reading, so no async runtime
//! is involved; the UI receives updates over a channel and sends commands through a cloneable handle.

use kyoshi_core::{Client, ClientError, Command, Event, LogQuery, LogResult, Sender, ServerMessage, StateSnapshot};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RETRY_MIN: Duration = Duration::from_millis(500);
const RETRY_MAX: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connection {
    Connecting,
    Connected,
    /// The daemon isn't running, or the connection dropped. Retrying.
    Disconnected { reason: String },
    /// The daemon speaks another protocol version; the app or the daemon needs updating.
    VersionMismatch { server: u32, client: u32 },
}

#[derive(Debug)]
pub enum Update {
    Connection(Connection),
    Snapshot(StateSnapshot),
    Event(Event),
    /// A command failed; successful commands only show up through the events they cause.
    CommandFailed { id: u64, error: String },
    /// The answer to a `LogQuery`.
    QueryResult(Result<LogResult, String>),
}

/// Sends commands to the daemon from any thread.
#[derive(Clone)]
pub struct DaemonLink {
    sender: Arc<Mutex<Option<Sender>>>,
}

impl DaemonLink {
    /// Returns the request id, or why the command couldn't be sent.
    pub fn send(&self, command: Command) -> Result<u64, String> {
        let sender = self.sender.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(sender) = sender else {
            return Err("not connected to kyoshid".into());
        };
        return sender.send(command).map_err(|e| e.to_string());
    }
}

impl DaemonLink {
    /// Asks the daemon a read-only question; the answer arrives as `Update::QueryResult`.
    pub fn query(&self, query: LogQuery) -> Result<u64, String> {
        let sender = self.sender.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(sender) = sender else {
            return Err("not connected to kyoshid".into());
        };
        return sender.query(query).map_err(|e| e.to_string());
    }
}

fn describe(e: &ClientError) -> String {
    return match e {
        ClientError::Io(io) if matches!(io.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused) => {
            "kyoshid is not running".into()
        }
        other => other.to_string(),
    };
}

/// Starts the connection thread. It reconnects with backoff and ends when the receiver is dropped.
pub fn start(socket: PathBuf) -> (DaemonLink, async_channel::Receiver<Update>) {
    let (tx, rx) = async_channel::unbounded();
    let slot: Arc<Mutex<Option<Sender>>> = Arc::default();
    let link = DaemonLink { sender: slot.clone() };

    std::thread::Builder::new()
        .name("kyoshi-daemon-link".into())
        .spawn(move || {
            let mut backoff = RETRY_MIN;
            loop {
                if tx.send_blocking(Update::Connection(Connection::Connecting)).is_err() {
                    return;
                }
                let status = match Client::connect(&socket) {
                    Ok(mut client) => {
                        *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(client.sender());
                        backoff = RETRY_MIN;
                        if tx.send_blocking(Update::Connection(Connection::Connected)).is_err() {
                            return;
                        }
                        let end = loop {
                            let update = match client.next_message() {
                                Ok(ServerMessage::Snapshot { snapshot }) => Update::Snapshot(snapshot),
                                Ok(ServerMessage::Event { event }) => Update::Event(event),
                                Ok(ServerMessage::Response { id, result: Err(e) }) => Update::CommandFailed { id, error: e.to_string() },
                                Ok(ServerMessage::QueryResult { result, .. }) => Update::QueryResult(result.map_err(|e| e.to_string())),
                                Ok(_) => continue,
                                Err(e) => break e,
                            };
                            if tx.send_blocking(update).is_err() {
                                return;
                            }
                        };
                        *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                        Connection::Disconnected { reason: describe(&end) }
                    }
                    Err(ClientError::VersionMismatch { server, client }) => Connection::VersionMismatch { server, client },
                    Err(e) => Connection::Disconnected { reason: describe(&e) },
                };
                if tx.send_blocking(Update::Connection(status)).is_err() {
                    return;
                }
                std::thread::sleep(backoff);
                backoff = (backoff * 2).min(RETRY_MAX);
            }
        })
        .expect("spawning the daemon link thread");

    return (link, rx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::{ClientMessage, PROTOCOL_VERSION, TaskId};
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    fn line(m: &ServerMessage) -> Vec<u8> {
        let mut v = serde_json::to_vec(m).unwrap();
        v.push(b'\n');
        return v;
    }

    fn next(rx: &async_channel::Receiver<Update>) -> Update {
        return rx.recv_blocking().unwrap();
    }

    /// Skips the `Connecting` updates, which are timing-dependent.
    fn next_real(rx: &async_channel::Receiver<Update>) -> Update {
        loop {
            match next(rx) {
                Update::Connection(Connection::Connecting) => continue,
                other => return other,
            }
        }
    }

    #[test]
    fn connects_streams_snapshot_and_events_and_sends_commands() {
        let dir = tempfile::Builder::new().prefix("ka").tempdir_in("/tmp").unwrap();
        let path = dir.path().join("k.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let (link, rx) = start(path);

        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut hello = String::new();
        reader.read_line(&mut hello).unwrap();
        assert_eq!(serde_json::from_str::<ClientMessage>(&hello).unwrap(), ClientMessage::Hello { protocol_version: PROTOCOL_VERSION });
        writer.write_all(&line(&ServerMessage::Welcome { protocol_version: PROTOCOL_VERSION })).unwrap();
        let mut snapshot = StateSnapshot::default();
        snapshot.quota.used = 25;
        writer.write_all(&line(&ServerMessage::Snapshot { snapshot })).unwrap();

        assert!(matches!(next_real(&rx), Update::Connection(Connection::Connected)));
        let Update::Snapshot(s) = next_real(&rx) else { panic!("snapshot") };
        assert_eq!(s.quota.used, 25);

        writer.write_all(&line(&ServerMessage::Event { event: Event::TaskDone { id: TaskId(4) } })).unwrap();
        assert!(matches!(next_real(&rx), Update::Event(Event::TaskDone { id: TaskId(4) })));

        // A command from the UI thread reaches the daemon with an id.
        let id = link.send(Command::ClearNotices).unwrap();
        let mut req = String::new();
        reader.read_line(&mut req).unwrap();
        assert_eq!(serde_json::from_str::<ClientMessage>(&req).unwrap(), ClientMessage::Request { id, command: Command::ClearNotices });

        // A failed command is reported; a successful one is silent.
        let ok = ServerMessage::Response { id, result: Ok(()) };
        let failed = ServerMessage::Response { id: id + 1, result: Err(kyoshi_core::CommandError::NotFound) };
        writer.write_all(&line(&ok)).unwrap();
        writer.write_all(&line(&failed)).unwrap();
        let Update::CommandFailed { id: failed_id, error } = next_real(&rx) else { panic!("failure") };
        assert_eq!((failed_id, error.as_str()), (id + 1, "not found"));

        // Dropping the connection is reported and sending fails until it is back.
        drop(writer);
        drop(reader);
        let Update::Connection(Connection::Disconnected { .. }) = next_real(&rx) else { panic!("disconnect") };
        assert!(link.send(Command::ClearNotices).is_err());
    }

    #[test]
    fn version_mismatch_is_reported() {
        let dir = tempfile::Builder::new().prefix("ka").tempdir_in("/tmp").unwrap();
        let path = dir.path().join("k.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let (_link, rx) = start(path);
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut hello = String::new();
        BufReader::new(stream).read_line(&mut hello).unwrap();
        writer.write_all(&line(&ServerMessage::VersionMismatch { server: 99, client: PROTOCOL_VERSION })).unwrap();
        assert_eq!(
            next_real(&rx).connection(),
            Some(Connection::VersionMismatch { server: 99, client: PROTOCOL_VERSION })
        );
    }

    #[test]
    fn waits_for_the_daemon_and_connects_when_it_appears() {
        let dir = tempfile::Builder::new().prefix("ka").tempdir_in("/tmp").unwrap();
        let path = dir.path().join("k.sock");
        let (_link, rx) = start(path.clone());
        let first = next_real(&rx).connection().unwrap();
        assert_eq!(first, Connection::Disconnected { reason: "kyoshid is not running".into() });

        let listener = UnixListener::bind(&path).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut hello = String::new();
        BufReader::new(stream).read_line(&mut hello).unwrap();
        writer.write_all(&line(&ServerMessage::Welcome { protocol_version: PROTOCOL_VERSION })).unwrap();
        assert_eq!(next_real(&rx).connection(), Some(Connection::Connected));
    }

    impl Update {
        fn connection(self) -> Option<Connection> {
            return match self {
                Update::Connection(c) => Some(c),
                _ => None,
            };
        }
    }
}
