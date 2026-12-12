//! Blocking client for kyoshid's local socket. Plain std I/O, so UI code can run it on a
//! background thread without bringing in an async runtime.

use crate::PROTOCOL_VERSION;
use crate::command::Command;
use crate::logs::{LogQuery, LogResult};
use crate::protocol::{ClientMessage, CommandError, ServerMessage};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("bad message: {0}")]
    Json(#[from] serde_json::Error),
    #[error("version mismatch: daemon speaks protocol {server}, this client {client}")]
    VersionMismatch { server: u32, client: u32 },
    #[error("unexpected message from daemon: {0}")]
    Protocol(String),
    #[error("connection closed")]
    Closed,
    #[error("{0}")]
    Command(#[from] CommandError),
}

/// The write side of a connection. Cheap to clone and usable from any thread, so one thread can block
/// reading messages while others (such as a UI) send commands.
#[derive(Clone)]
pub struct Sender {
    writer: Arc<Mutex<UnixStream>>,
    next_id: Arc<AtomicU64>,
}

impl Sender {
    fn write(&self, msg: &ClientMessage) -> Result<(), ClientError> {
        let mut line = serde_json::to_vec(msg)?;
        line.push(b'\n');
        let mut w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        return Ok(w.write_all(&line)?);
    }

    /// Sends a command without waiting; its `Response` arrives on the read side. Returns the request id.
    pub fn send(&self, command: Command) -> Result<u64, ClientError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.write(&ClientMessage::Request { id, command })?;
        return Ok(id);
    }
}

impl Sender {
    /// Asks a read-only question without waiting; its `QueryResult` arrives on the read side.
    pub fn query(&self, query: LogQuery) -> Result<u64, ClientError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.write(&ClientMessage::Query { id, query })?;
        return Ok(id);
    }
}

pub struct Client {
    reader: BufReader<UnixStream>,
    sender: Sender,
    backlog: VecDeque<ServerMessage>,
}

impl Client {
    /// Connects and completes the version handshake.
    pub fn connect(path: &Path) -> Result<Self, ClientError> {
        let stream = UnixStream::connect(path)?;
        let sender = Sender {
            writer: Arc::new(Mutex::new(stream.try_clone()?)),
            next_id: Arc::new(AtomicU64::new(1)),
        };
        let mut client = Self {
            reader: BufReader::new(stream),
            sender,
            backlog: VecDeque::new(),
        };
        client.sender.write(&ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
        })?;
        return match client.read_wire()? {
            ServerMessage::Welcome { .. } => Ok(client),
            ServerMessage::VersionMismatch { server, client } => {
                Err(ClientError::VersionMismatch { server, client })
            }
            other => Err(ClientError::Protocol(format!("{other:?}"))),
        };
    }

    /// A handle for sending commands from other threads.
    pub fn sender(&self) -> Sender {
        return self.sender.clone();
    }

    /// A read that takes longer than this fails with an `Io` error (`WouldBlock`/`TimedOut`).
    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<(), ClientError> {
        return Ok(self.reader.get_ref().set_read_timeout(timeout)?);
    }

    fn read_wire(&mut self) -> Result<ServerMessage, ClientError> {
        let mut line = String::new();
        if self.reader.read_line(&mut line)? == 0 {
            return Err(ClientError::Closed);
        }

        return Ok(serde_json::from_str(&line)?);
    }

    /// Next snapshot, event or response, blocking.
    pub fn next_message(&mut self) -> Result<ServerMessage, ClientError> {
        return match self.backlog.pop_front() {
            Some(m) => Ok(m),
            None => self.read_wire(),
        };
    }

    /// Sends a command without waiting; returns its request id.
    pub fn send(&mut self, command: Command) -> Result<u64, ClientError> {
        return self.sender.send(command);
    }

    /// Asks a question and waits for the answer.
    pub fn ask(&mut self, query: LogQuery) -> Result<LogResult, ClientError> {
        let id = self.sender.query(query)?;
        loop {
            match self.read_wire()? {
                ServerMessage::QueryResult { id: rid, result } if rid == id => return Ok(result?),
                other => self.backlog.push_back(other),
            }
        }
    }

    /// Sends a command and waits for its response. Messages that arrive meanwhile are kept for `next_message`.
    pub fn call(&mut self, command: Command) -> Result<(), ClientError> {
        let id = self.send(command)?;
        loop {
            match self.read_wire()? {
                ServerMessage::Response { id: rid, result } if rid == id => return Ok(result?),
                other => self.backlog.push_back(other),
            }
        }
    }
}
