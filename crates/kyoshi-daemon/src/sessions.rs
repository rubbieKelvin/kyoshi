//! Sessions: one per stream. Exactly one is open (planned or live) at any time, and everything the stream
//! tools record goes into it. See docs/SESSIONS.md.

use crate::bus::EventBus;
use crate::notices::now_ms;
use crate::runtime::Runtime;
use crate::storage::{Result, Storage};
use kyoshi_core::{
    CommandError, Event, Platform, PomodoroAction, SessionId, SessionInfo, SessionSource,
    SessionState, SessionStatus, YoutubeStatus,
};

use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_TITLE_CHARS: usize = 120;
const MAX_TOPIC_CHARS: usize = 500;
/// How much chat a client gets with the session; older messages are on the Sessions page.
const STATE_CHAT_LIMIT: u32 = 100;
const WATCH_TICK: Duration = Duration::from_secs(5);

/// The open session, cached. Every change goes through here so the cache and clients stay in step.
#[derive(Clone)]
pub struct Sessions {
    storage: Storage,
    bus: EventBus,
    open: Arc<tokio::sync::Mutex<Option<SessionInfo>>>,
}

fn invalid(reason: &str) -> CommandError {
    return CommandError::Invalid {
        reason: reason.into(),
    };
}

impl Sessions {
    pub fn new(storage: Storage, bus: EventBus) -> Self {
        return Self {
            storage,
            bus,
            open: Arc::default(),
        };
    }

    /// The open session, opening a planned one if there is none.
    pub async fn current(&self) -> Result<SessionInfo> {
        let mut open = self.open.lock().await;
        return self.ensure(&mut open).await;
    }

    pub async fn id(&self) -> Result<SessionId> {
        return Ok(self.current().await?.id);
    }

    async fn ensure(&self, open: &mut Option<SessionInfo>) -> Result<SessionInfo> {
        if let Some(info) = open.as_ref() {
            return Ok(info.clone());
        }

        let info = match self.storage.open_session().await? {
            Some(info) => info,
            None => self.storage.create_session(now_ms()).await?,
        };

        *open = Some(info.clone());
        return Ok(info);
    }

    /// Rereads the open session and tells clients when it changed.
    async fn reload(&self, open: &mut Option<SessionInfo>, id: SessionId) -> Result<SessionInfo> {
        let fresh = self.storage.session(id).await?.unwrap_or_default();
        if open.as_ref() != Some(&fresh) {
            self.bus.publish(Event::SessionChanged {
                info: fresh.clone(),
            });
        }

        *open = Some(fresh.clone());
        return Ok(fresh);
    }

    /// Takes the planned session live. Does nothing when it already is.
    pub async fn go_live(&self) -> Result<SessionInfo> {
        let mut open = self.open.lock().await;
        let info = self.ensure(&mut open).await?;
        if info.status == SessionStatus::Live {
            return Ok(info);
        }

        self.storage
            .set_session_status(info.id, SessionStatus::Live, now_ms())
            .await?;
        tracing::info!(session = %info.id, "session live");
        return self.reload(&mut open, info.id).await;
    }

    /// Ends the live session and opens a fresh planned one, which it returns. None when nothing is live.
    pub async fn end(&self) -> Result<Option<SessionInfo>> {
        let mut open = self.open.lock().await;
        let info = self.ensure(&mut open).await?;
        if info.status != SessionStatus::Live {
            return Ok(None);
        }

        self.storage
            .set_session_status(info.id, SessionStatus::Ended, now_ms())
            .await?;
        tracing::info!(session = %info.id, "session ended");
        *open = None;
        return Ok(Some(self.ensure(&mut open).await?));
    }

    /// Links a broadcast to the open session, naming the session after it if it has no title yet.
    pub async fn link(&self, source: SessionSource) -> Result<()> {
        let mut open = self.open.lock().await;
        let info = self.ensure(&mut open).await?;
        if !self.storage.add_session_source(info.id, &source).await? {
            return Ok(());
        }

        let named = source.title.as_deref().filter(|t| !t.trim().is_empty());
        if let (true, Some(title)) = (info.title.trim().is_empty(), named) {
            let title: String = title.trim().chars().take(MAX_TITLE_CHARS).collect();
            self.storage
                .update_session(info.id, Some(&title), None)
                .await?;
        }

        tracing::info!(session = %info.id, chat = %source.live_chat_id, "broadcast linked");
        self.reload(&mut open, info.id).await?;
        return Ok(());
    }

    pub async fn update(
        &self,
        title: Option<String>,
        topic: Option<String>,
    ) -> std::result::Result<(), CommandError> {
        let clean = |v: Option<String>, max: usize| {
            v.map(|t| t.trim().chars().take(max).collect::<String>())
        };

        let (title, topic) = (clean(title, MAX_TITLE_CHARS), clean(topic, MAX_TOPIC_CHARS));
        let mut open = self.open.lock().await;
        let info = self.ensure(&mut open).await?;
        self.storage
            .update_session(info.id, title.as_deref(), topic.as_deref())
            .await?;
        self.reload(&mut open, info.id).await?;
        return Ok(());
    }

    /// Copies the previous session's leftovers into the planned one, once.
    pub async fn carry_over(&self) -> std::result::Result<(), CommandError> {
        let mut open = self.open.lock().await;
        let info = self.ensure(&mut open).await?;
        if info.status != SessionStatus::Planned {
            return Err(invalid(
                "only a stream that hasn't started can take over the last one's tasks",
            ));
        }

        if info.carried_over {
            return Err(invalid("already carried over"));
        }

        let Some(previous) = self.storage.previous_session(info.id).await? else {
            return Err(CommandError::NotFound);
        };

        let (tasks, notices) = self.storage.carry_over(previous.id, info.id).await?;
        let todo = self.storage.todo(info.id).await?;
        if todo.active.is_none() {
            let first = todo.tasks.iter().find(|t| !t.done).map(|t| t.id);
            self.storage.set_active_task(info.id, first).await?;
        }

        tracing::info!(from = %previous.id, to = %info.id, tasks, notices, "carried over");
        *open = self.storage.session(info.id).await?;
        return Ok(());
    }

    /// Forgets the cache, for tests that change the database underneath.
    #[cfg(test)]
    pub async fn forget(&self) {
        *self.open.lock().await = None;
    }
}

/// Everything a client mirrors for the open session.
pub async fn state(rt: &Runtime) -> Result<SessionState> {
    let info = rt.sessions.current().await?;
    let s = &rt.storage;
    let previous = match info.status {
        SessionStatus::Planned => s.previous_session(info.id).await?,
        _ => None,
    };

    return Ok(SessionState {
        chat: s.recent_chat(info.id, STATE_CHAT_LIMIT).await?,
        pinned: s.pinned(info.id).await?,
        todo: s.todo(info.id).await?,
        notices: s.notices(info.id).await?,
        summary: rt.digest.state(),
        screen_snapshots: s.screen_snapshots(info.id).await?,
        previous,
        info,
    });
}

async fn publish_opened(rt: &Runtime) -> std::result::Result<(), CommandError> {
    rt.bus.publish(Event::SessionOpened {
        state: Box::new(state(rt).await?),
    });

    return Ok(());
}

pub async fn start(rt: &Runtime) -> std::result::Result<(), CommandError> {
    rt.sessions.go_live().await?;
    return Ok(());
}

/// Ends the live stream: the timer stops, the summary caches clear and clients switch to the new session.
pub async fn end(rt: &Runtime) -> std::result::Result<(), CommandError> {
    if rt.sessions.end().await?.is_none() {
        return Err(invalid("the stream hasn't started"));
    }

    for e in rt.pomodoro.apply(PomodoroAction::Reset, now_ms()) {
        rt.bus.publish(e);
    }

    rt.answers.clear();
    if let Ok(current) = rt.sessions.current().await {
        let prev = rt
            .storage
            .previous_session(current.id)
            .await
            .ok()
            .flatten()
            .map(|p| p.id);
        if let Err(e) = crate::screen::prune_except(&rt, current.id, prev).await {
            tracing::warn!("pruning old session screenshots: {e}");
        }
    }

    rt.digest.reset();
    return publish_opened(rt).await;
}

pub async fn carry_over(rt: &Runtime) -> std::result::Result<(), CommandError> {
    rt.sessions.carry_over().await?;
    return publish_opened(rt).await;
}

pub async fn delete(rt: &Runtime, id: SessionId) -> std::result::Result<(), CommandError> {
    let Some(info) = rt.storage.session(id).await? else {
        return Err(CommandError::NotFound);
    };

    if info.is_open() {
        return Err(invalid("only an ended stream can be deleted"));
    }

    rt.storage.delete_session(id).await?;
    tracing::info!(session = %id, "session deleted");
    return Ok(());
}

/// Links the broadcast being read, and in automatic mode starts and ends sessions as broadcasts come
/// and go. A session stays live for the rejoin window after its broadcast goes away, so a broadcast
/// that comes back (or a new one after a crash) continues it.
pub fn spawn_watcher(rt: &Runtime) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let mut events = rt.bus.subscribe();
        let mut tick = tokio::time::interval(WATCH_TICK);
        // Counted from startup too, so a session left live by a crash still ends if nothing comes back.
        let mut offline_since = Some(Instant::now());
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                e = events.recv() => match e {
                    Ok(Event::YoutubeChanged { state }) if state.status == YoutubeStatus::Live => {
                        offline_since = None;
                        on_air(&rt).await;
                    }

                    Ok(Event::YoutubeChanged { .. }) => {
                        offline_since.get_or_insert_with(Instant::now);
                    }

                    _ => {}
                },
                _ = tick.tick() => {
                    if let Some(since) = offline_since {
                        expire(&rt, since.elapsed()).await;
                    }
                }
            }
        }
    });
}

async fn on_air(rt: &Runtime) {
    let started = if rt.cfg().sessions.auto {
        rt.sessions.go_live().await.map(|_| ())
    } else {
        Ok(())
    };

    if let Err(e) = started {
        tracing::error!("taking the session live: {e}");
    }

    let Some(b) = rt.live_chat.broadcast() else {
        return;
    };

    let source = SessionSource {
        platform: Platform::YouTube,
        live_chat_id: b.live_chat_id,
        broadcast_id: b.broadcast_id,
        title: b.title,
        linked_at_ms: now_ms(),
    };

    if let Err(e) = rt.sessions.link(source).await {
        tracing::error!("linking the broadcast: {e}");
    }
}

/// Ends the live session in automatic mode once nothing has been read for the rejoin window.
async fn expire(rt: &Runtime, offline: Duration) {
    let cfg = rt.cfg();
    let window = Duration::from_secs_f64(cfg.sessions.rejoin_minutes.max(0.0) * 60.0);
    if !cfg.sessions.auto || offline < window {
        return;
    }

    match rt.sessions.current().await {
        Ok(info) if info.status == SessionStatus::Live => {
            tracing::info!(session = %info.id, "no broadcast within the rejoin window; ending the stream");
            if let Err(e) = end(rt).await {
                tracing::error!("ending the session: {e}");
            }
        }

        Ok(_) => {}
        Err(e) => tracing::error!("reading the session: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use kyoshi_core::{Command, NoticeMode};

    async fn rt() -> Runtime {
        return Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
    }

    fn source(chat: &str, title: Option<&str>) -> SessionSource {
        return SessionSource {
            platform: Platform::YouTube,
            live_chat_id: chat.into(),
            broadcast_id: None,
            title: title.map(Into::into),
            linked_at_ms: 1,
        };
    }

    #[tokio::test]
    async fn there_is_always_one_open_session() {
        let rt = rt().await;
        let first = rt.sessions.current().await.unwrap();
        assert_eq!(first.status, SessionStatus::Planned);
        assert_eq!(
            rt.sessions.id().await.unwrap(),
            first.id,
            "the same one until it ends"
        );
        rt.sessions.forget().await;
        assert_eq!(
            rt.sessions.id().await.unwrap(),
            first.id,
            "found again after a restart"
        );
        assert_eq!(end(&rt).await, Err(invalid("the stream hasn't started")));
    }

    #[tokio::test]
    async fn going_live_linking_and_ending_open_the_next_session() {
        let rt = rt().await;
        let mut sub = rt.bus.subscribe();
        let first = rt.sessions.go_live().await.unwrap();
        assert!(first.started_at_ms.is_some());
        assert!(
            matches!(sub.try_recv().unwrap(), Event::SessionChanged { info } if info.status == SessionStatus::Live)
        );

        rt.sessions
            .link(source("chat-1", Some("Building the mascot")))
            .await
            .unwrap();
        rt.sessions
            .link(source("chat-1", Some("ignored")))
            .await
            .unwrap();
        rt.sessions
            .link(source("chat-2", Some("Second broadcast")))
            .await
            .unwrap();
        let info = rt.sessions.current().await.unwrap();
        assert_eq!(
            info.title, "Building the mascot",
            "the first broadcast names it; later ones don't rename it"
        );
        assert_eq!(
            info.sources.len(),
            2,
            "a rejoining broadcast is a second source of the same session"
        );

        crate::dispatch::execute(
            &rt,
            Command::AddTask {
                title: "left over".into(),
            },
        )
        .await
        .unwrap();
        end(&rt).await.unwrap();
        let next = rt.sessions.current().await.unwrap();
        assert_ne!(next.id, first.id);
        assert_eq!(next.status, SessionStatus::Planned);
        let ended = rt.storage.session(first.id).await.unwrap().unwrap();
        assert_eq!(ended.status, SessionStatus::Ended);
        assert!(ended.ended_at_ms.is_some());

        let opened = std::iter::from_fn(|| sub.try_recv().ok()).find_map(|e| match e {
            Event::SessionOpened { state } => Some(state),
            _ => None,
        });

        let opened = opened.expect("clients are told about the new session");
        assert_eq!(opened.info.id, next.id);
        assert!(opened.todo.tasks.is_empty(), "the new session starts empty");
        assert_eq!(
            opened.previous.as_ref().map(|p| (p.id, p.open_tasks)),
            Some((first.id, 1))
        );
        assert!(opened.can_carry_over());
    }

    #[tokio::test]
    async fn carry_over_copies_open_tasks_and_lasting_notices_once() {
        let rt = rt().await;
        let first = rt.sessions.go_live().await.unwrap().id;
        let s = &rt.storage;
        let done = s.add_task(first, "done").await.unwrap();
        s.complete_task(first, done.id).await.unwrap();
        s.add_task(first, "second").await.unwrap();
        s.add_task(first, "third").await.unwrap();
        s.add_notice(first, "repo in description", NoticeMode::Scroll, None)
            .await
            .unwrap();
        s.add_notice(first, "back in 5", NoticeMode::Static, Some(i64::MAX))
            .await
            .unwrap();
        end(&rt).await.unwrap();

        let next = rt.sessions.id().await.unwrap();
        s.add_task(next, "new one").await.unwrap();
        carry_over(&rt).await.unwrap();
        let titles: Vec<_> = s
            .todo(next)
            .await
            .unwrap()
            .tasks
            .into_iter()
            .map(|t| t.title)
            .collect();
        assert_eq!(
            titles,
            ["new one", "second", "third"],
            "unfinished tasks only, in order, after what was there"
        );
        let todo = s.todo(next).await.unwrap();
        assert_eq!(
            todo.active,
            Some(todo.tasks[0].id),
            "with nothing active, the first unfinished task becomes active"
        );
        assert_eq!(
            s.notices(next)
                .await
                .unwrap()
                .iter()
                .map(|n| n.text.as_str())
                .collect::<Vec<_>>(),
            ["repo in description"]
        );
        assert_eq!(
            s.todo(first).await.unwrap().tasks.len(),
            3,
            "the old session keeps its history"
        );
        assert_eq!(carry_over(&rt).await, Err(invalid("already carried over")));
        assert!(!state(&rt).await.unwrap().can_carry_over());
    }

    #[tokio::test]
    async fn only_ended_sessions_can_be_deleted_and_take_their_records_with_them() {
        let rt = rt().await;
        let first = rt.sessions.go_live().await.unwrap().id;
        rt.storage
            .add_segment(first, 1, 0.0, 1.0, "said on the first stream")
            .await
            .unwrap();
        assert_eq!(
            delete(&rt, first).await,
            Err(invalid("only an ended stream can be deleted"))
        );
        end(&rt).await.unwrap();
        delete(&rt, first).await.unwrap();
        assert!(rt.storage.session(first).await.unwrap().is_none());
        assert!(
            rt.storage
                .search_transcript("first", None, 5)
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(delete(&rt, first).await, Err(CommandError::NotFound));
    }

    #[tokio::test]
    async fn automatic_mode_follows_the_broadcast_and_waits_out_the_rejoin_window() {
        let rt = rt().await;
        rt.live_chat.set_broadcast(crate::runtime::Broadcast {
            live_chat_id: "chat-1".into(),
            broadcast_id: Some("b1".into()),
            title: Some("Live now".into()),
        });

        on_air(&rt).await;
        let live = rt.sessions.current().await.unwrap();
        assert_eq!(
            (live.status, live.title.as_str(), live.sources.len()),
            (SessionStatus::Live, "Live now", 1)
        );

        expire(&rt, Duration::from_secs(9 * 60)).await;
        assert_eq!(
            rt.sessions.id().await.unwrap(),
            live.id,
            "still inside the ten-minute window"
        );
        expire(&rt, Duration::from_secs(10 * 60)).await;
        let next = rt.sessions.current().await.unwrap();
        assert_ne!(next.id, live.id);
        assert_eq!(next.status, SessionStatus::Planned);
    }

    #[tokio::test]
    async fn manual_mode_links_broadcasts_but_leaves_starting_and_ending_to_the_streamer() {
        let mut cfg = Config::default();
        cfg.sessions.auto = false;
        let rt = Runtime::new(cfg, Storage::open_memory().await.unwrap());
        rt.live_chat.set("chat-1".into());
        on_air(&rt).await;
        let info = rt.sessions.current().await.unwrap();
        assert_eq!(
            (info.status, info.sources.len()),
            (SessionStatus::Planned, 1)
        );
        start(&rt).await.unwrap();
        expire(&rt, Duration::from_secs(24 * 3600)).await;
        assert_eq!(
            rt.sessions.current().await.unwrap().status,
            SessionStatus::Live,
            "never ends by itself"
        );
        end(&rt).await.unwrap();
    }

    #[tokio::test]
    async fn title_and_topic_are_trimmed_and_published() {
        let rt = rt().await;
        rt.sessions.current().await.unwrap();
        let mut sub = rt.bus.subscribe();
        rt.sessions
            .update(Some("  Mascot day ".into()), None)
            .await
            .unwrap();
        rt.sessions
            .update(None, Some("drawing sprites".into()))
            .await
            .unwrap();
        let info = rt.sessions.current().await.unwrap();
        assert_eq!(
            (info.title.as_str(), info.topic.as_str()),
            ("Mascot day", "drawing sprites")
        );
        assert!(matches!(
            sub.try_recv().unwrap(),
            Event::SessionChanged { .. }
        ));
    }
}
