pub mod youtube;

use crate::runtime::Runtime;
use kyoshi_core::{ChatMessage, Event};
use std::future::Future;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    #[error("chat unavailable: {0}")]
    Unavailable(String),
    #[error("auth: {0}")]
    Auth(String),
}

/// A platform's chat feed. Implementations own their connection and reconnect
/// logic, and return when the chat ends, shutdown fires or the error is permanent.
pub trait ChatIngest: Send + 'static {
    fn run(
        &mut self,
        out: mpsc::Sender<ChatMessage>,
        shutdown: CancellationToken,
    ) -> impl Future<Output = Result<(), IngestError>> + Send;
}

/// Runs a source until it ends or `stop` fires, feeding its messages into storage and the event bus.
/// Messages already stored (reconnect replays, restarts) are dropped.
pub async fn run<I: ChatIngest>(rt: &Runtime, mut source: I, stop: CancellationToken) {
    let (tx, mut rx) = mpsc::channel::<ChatMessage>(256);
    let consumer = {
        let rt = rt.clone();
        tokio::spawn(async move {
            while let Some(message) = rx.recv().await {
                accept(&rt, message).await;
            }
        })
    };

    match source.run(tx, stop).await {
        Ok(()) => tracing::info!("chat ingest finished"),
        Err(e) => tracing::error!("chat ingest stopped: {e}"),
    }

    // The source dropped its sender, so the consumer drains what is left and ends.
    let _ = consumer.await;
}

/// Runs a source in the background for as long as the daemon runs.
#[cfg(test)]
pub fn spawn<I: ChatIngest>(rt: &Runtime, source: I) {
    let rt = rt.clone();
    rt.clone()
        .tasks
        .spawn(async move { run(&rt, source, rt.shutdown.clone()).await });
}

/// Stores a message in the open session and publishes it unless it was already stored.
pub async fn accept(rt: &Runtime, message: ChatMessage) {
    let session = match rt.sessions.id().await {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("reading the session for chat message {}: {e}", message.id);
            return;
        }
    };

    match rt.storage.insert_message(session, &message).await {
        Ok(true) => rt.bus.publish(Event::ChatMessage { message }),
        Ok(false) => {}
        Err(e) => tracing::error!("storing chat message {}: {e}", message.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;
    use kyoshi_core::{Author, Badges, MessageKind, Platform};

    fn msg(id: &str) -> ChatMessage {
        return ChatMessage {
            id: id.into(),
            platform: Platform::YouTube,
            author: Author {
                id: "a".into(),
                name: "n".into(),
                avatar_url: None,
                badges: Badges::default(),
            },
            text: "hi".into(),
            kind: MessageKind::Text,
            published_at_ms: 1,
        };
    }

    struct Fake(Vec<&'static str>);

    impl ChatIngest for Fake {
        async fn run(
            &mut self,
            out: mpsc::Sender<ChatMessage>,
            _: CancellationToken,
        ) -> Result<(), IngestError> {
            for id in &self.0 {
                out.send(msg(id)).await.unwrap();
            }

            return Ok(());
        }
    }

    #[tokio::test]
    async fn pipeline_stores_publishes_and_drops_duplicates() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let mut sub = rt.bus.subscribe();
        spawn(&rt, Fake(vec!["a", "b", "a", "c"]));
        rt.tasks.close();
        rt.tasks.wait().await;

        let mut ids = Vec::new();
        while let Ok(Event::ChatMessage { message }) = sub.try_recv() {
            ids.push(message.id);
        }

        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(
            rt.storage
                .recent_chat(rt.sessions.id().await.unwrap(), 10)
                .await
                .unwrap()
                .len(),
            3
        );
    }
}
