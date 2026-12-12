use crate::dispatch;
use crate::queries;
use crate::runtime::Runtime;
use futures_util::{SinkExt, StreamExt};
use kyoshi_core::{ClientMessage, Command, PROTOCOL_VERSION, ServerMessage};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::broadcast::error::RecvError;
use tokio_util::codec::{Framed, LinesCodec};

const MAX_LINE_BYTES: usize = 64 * 1024;
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

type Conn = Framed<UnixStream, LinesCodec>;

/// Binds the socket (owner-only). A stale file from a crashed daemon is replaced;
/// a live one means another kyoshid is running.
pub async fn bind(path: &Path) -> std::io::Result<UnixListener> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }

    if path.exists() {
        if UnixStream::connect(path).await.is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "kyoshid is already running",
            ));
        }

        std::fs::remove_file(path)?;
    }

    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    return Ok(listener);
}

pub fn spawn(rt: &Runtime, listener: UnixListener, path: PathBuf) {
    tracing::info!(socket = %path.display(), "local api listening");
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => break,
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => {
                        let rt = rt.clone();
                        rt.clone().tasks.spawn(async move {
                            connection(stream, rt).await;
                            tracing::debug!("api client left");
                        });
                    }

                    Err(e) => tracing::warn!("accepting api connection: {e}"),
                },
            }
        }

        let _ = std::fs::remove_file(&path);
    });
}

async fn send(conn: &mut Conn, msg: &ServerMessage) -> bool {
    let Ok(json) = serde_json::to_string(msg) else {
        return false;
    };

    return conn.send(json).await.is_ok();
}

async fn send_snapshot(conn: &mut Conn, rt: &Runtime) -> bool {
    return match rt.snapshot().await {
        Ok(snapshot) => send(conn, &ServerMessage::Snapshot { snapshot }).await,
        Err(e) => {
            tracing::error!("building snapshot: {e}");
            false
        }
    };
}

/// Version handshake: the client speaks first with `Hello`.
async fn handshake(conn: &mut Conn) -> bool {
    let line = match tokio::time::timeout(HELLO_TIMEOUT, conn.next()).await {
        Ok(Some(Ok(line))) => line,
        _ => return false,
    };

    let Ok(ClientMessage::Hello {
        protocol_version: client,
    }) = serde_json::from_str(&line)
    else {
        return false;
    };

    if client != PROTOCOL_VERSION {
        send(
            conn,
            &ServerMessage::VersionMismatch {
                server: PROTOCOL_VERSION,
                client,
            },
        )
        .await;
        return false;
    }

    return send(
        conn,
        &ServerMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await;
}

/// Subscribes before the snapshot, as the overlay gateway does, so no event is lost in between.
async fn connection(stream: UnixStream, rt: Runtime) {
    let mut conn = Framed::new(stream, LinesCodec::new_with_max_length(MAX_LINE_BYTES));
    if !handshake(&mut conn).await {
        return;
    }

    tracing::info!("api client connected");
    let mut events = rt.bus.subscribe();
    if !send_snapshot(&mut conn, &rt).await {
        return;
    }

    loop {
        tokio::select! {
            _ = rt.shutdown.cancelled() => return,
            event = events.recv() => match event {
                Ok(event) => {
                    if !send(&mut conn, &ServerMessage::Event { event }).await {
                        return;
                    }
                }

                Err(RecvError::Lagged(n)) => {
                    tracing::warn!(skipped = n, "api client lagged; resending snapshot");
                    if !send_snapshot(&mut conn, &rt).await {
                        return;
                    }
                }

                Err(RecvError::Closed) => return,
            },
            line = conn.next() => {
                let Some(Ok(line)) = line else { return };
                match serde_json::from_str::<ClientMessage>(&line) {
                    Ok(ClientMessage::Request { id, command }) => {
                        if command == Command::GetSnapshot && !send_snapshot(&mut conn, &rt).await {
                            return;
                        }

                        let result = dispatch::execute(&rt, command).await;
                        if !send(&mut conn, &ServerMessage::Response { id, result }).await {
                            return;
                        }
                    }

                    Ok(ClientMessage::Query { id, query }) => {
                        let result = queries::run(&rt, query).await;
                        if !send(&mut conn, &ServerMessage::QueryResult { id, result }).await {
                            return;
                        }
                    }

                    Ok(ClientMessage::Hello { .. }) => {}
                    Err(e) => {
                        tracing::warn!("bad api message: {e}");
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;
    use kyoshi_core::{
        Client, ClientError, CommandError, Event, MessageKind, ModerationAction, Role,
        StateSnapshot, TaskId,
    };

    async fn start(dir: &Path) -> (Runtime, PathBuf) {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let path = dir.join("k.sock");
        spawn(&rt, bind(&path).await.unwrap(), path.clone());
        return (rt, path);
    }

    async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        return tokio::task::spawn_blocking(f).await.unwrap();
    }

    fn short_dir() -> tempfile::TempDir {
        return tempfile::Builder::new()
            .prefix("ky")
            .tempdir_in("/tmp")
            .unwrap();
    }

    #[tokio::test]
    async fn questions_are_answered_alongside_commands() {
        let dir = short_dir();
        let (rt, path) = start(dir.path()).await;
        rt.storage
            .add_segment(rt.sessions.id().await.unwrap(), 5, 0.0, 1.0, "hello there")
            .await
            .unwrap();
        let found = blocking(move || {
            let mut c = Client::connect(&path).unwrap();
            let streams = c.ask(kyoshi_core::LogQuery::Sessions).unwrap();
            let search = c
                .ask(kyoshi_core::LogQuery::Transcript {
                    session: None,
                    search: Some("hello".into()),
                    limit: 5,
                    before: None,
                })
                .unwrap();
            (streams, search)
        })
        .await;
        let (
            kyoshi_core::LogResult::Sessions { sessions: streams },
            kyoshi_core::LogResult::Transcript { lines },
        ) = found
        else {
            panic!()
        };
        assert_eq!((streams.len(), lines.len()), (1, 1));
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn handshake_snapshot_command_and_event_stream() {
        let dir = short_dir();
        let (rt, path) = start(dir.path()).await;
        rt.storage
            .add_task(rt.sessions.id().await.unwrap(), "existing")
            .await
            .unwrap();

        blocking(move || {
            let mut c = Client::connect(&path).unwrap();
            let ServerMessage::Snapshot { snapshot } = c.next_message().unwrap() else {
                panic!("snapshot first")
            };
            assert_eq!(snapshot.session.todo.tasks[0].title, "existing");

            c.call(Command::AddTask {
                title: "from client".into(),
            })
            .unwrap();
            // The response came back first; the events it caused are still delivered.
            let ServerMessage::Event { event } = c.next_message().unwrap() else {
                panic!()
            };
            assert!(matches!(event, Event::TaskAdded { ref task } if task.title == "from client"));

            let err = c
                .call(Command::CompleteTask { id: TaskId(999) })
                .unwrap_err();
            assert!(matches!(err, ClientError::Command(CommandError::NotFound)));

            c.call(Command::GetSnapshot).unwrap();
            let mut snaps = 0;
            while let Ok(m) = {
                c.set_read_timeout(Some(Duration::from_millis(200)))
                    .unwrap();
                c.next_message()
            } {
                if let ServerMessage::Snapshot {
                    snapshot: StateSnapshot { session, .. },
                } = m
                {
                    assert_eq!(session.todo.tasks.len(), 2);
                    snaps += 1;
                }
            }

            assert_eq!(snaps, 1);
        })
        .await;
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn simulated_chat_and_moderation_flow_through_the_socket() {
        let dir = short_dir();
        let (rt, path) = start(dir.path()).await;
        blocking(move || {
            let mut c = Client::connect(&path).unwrap();
            c.next_message().unwrap();
            c.call(Command::SimulateChat {
                name: "Ada".into(),
                role: Role::Member,
                text: "hello".into(),
                kind: MessageKind::Text,
            })
            .unwrap();
            let ServerMessage::Event {
                event: Event::ChatMessage { message },
            } = c.next_message().unwrap()
            else {
                panic!()
            };
            assert_eq!(message.author.name, "Ada");
            c.call(Command::Moderate {
                message_id: message.id.clone(),
                action: ModerationAction::Hide,
            })
            .unwrap();
            let ServerMessage::Event { event } = c.next_message().unwrap() else {
                panic!()
            };
            assert_eq!(
                event,
                Event::MessageHidden {
                    id: message.id,
                    hidden: true
                }
            );
        })
        .await;
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn version_mismatch_is_reported_to_the_client() {
        let dir = short_dir();
        let (rt, path) = start(dir.path()).await;
        let reply = {
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
            let mut s = UnixStream::connect(&path).await.unwrap();
            s.write_all(b"{\"type\":\"hello\",\"protocol_version\":999}\n")
                .await
                .unwrap();
            let mut line = String::new();
            BufReader::new(s).read_line(&mut line).await.unwrap();
            serde_json::from_str::<ServerMessage>(&line).unwrap()
        };

        assert_eq!(
            reply,
            ServerMessage::VersionMismatch {
                server: PROTOCOL_VERSION,
                client: 999
            }
        );
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn second_daemon_is_refused_and_stale_socket_is_replaced() {
        let dir = short_dir();
        let (rt, path) = start(dir.path()).await;
        let err = bind(&path).await.unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::AddrInUse);

        rt.shutdown.cancel();
        rt.tasks.close();
        rt.tasks.wait().await;
        assert!(!path.exists(), "socket removed on shutdown");

        // A leftover file nobody listens on is stale.
        std::fs::write(&path, b"").unwrap();
        bind(&path).await.unwrap();
    }

    #[tokio::test]
    async fn socket_is_owner_only() {
        let dir = short_dir();
        let (rt, path) = start(dir.path()).await;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        rt.shutdown.cancel();
    }
}
