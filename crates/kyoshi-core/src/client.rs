//! Blocking client for kyoshid's local socket. Plain std I/O, so UI code can run it on a
//! background thread without bringing in an async runtime.

use crate::command::Command;
use crate::protocol::{ClientMessage, CommandError, ServerMessage};
use crate::PROTOCOL_VERSION;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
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

pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
    backlog: VecDeque<ServerMessage>,
}

impl Client {
    /// Connects and completes the version handshake.
    pub fn connect(path: &Path) -> Result<Self, ClientError> {
        let stream = UnixStream::connect(path)?;
        let writer = stream.try_clone()?;
        let mut client = Self { reader: BufReader::new(stream), writer, next_id: 1, backlog: VecDeque::new() };
        client.write(&ClientMessage::Hello { protocol_version: PROTOCOL_VERSION })?;
        return match client.read_wire()? {
            ServerMessage::Welcome { .. } => Ok(client),
            ServerMessage::VersionMismatch { server, client } => Err(ClientError::VersionMismatch { server, client }),
            other => Err(ClientError::Protocol(format!("{other:?}"))),
        };
    }

    /// A read that takes longer than this fails with an `Io` error (`WouldBlock`/`TimedOut`).
    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<(), ClientError> {
        return Ok(self.reader.get_ref().set_read_timeout(timeout)?);
    }

    fn write(&mut self, msg: &ClientMessage) -> Result<(), ClientError> {
        let mut line = serde_json::to_vec(msg)?;
        line.push(b'\n');
        return Ok(self.writer.write_all(&line)?);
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
        let id = self.next_id;
        self.next_id += 1;
        self.write(&ClientMessage::Request { id, command })?;
        return Ok(id);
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
