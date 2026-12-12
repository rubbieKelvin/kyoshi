use crate::config::NoticesConfig;
use crate::runtime::Runtime;
use crate::storage::Storage;
use kyoshi_core::{CommandError, Event, NoticeId, NoticeMode, SessionId};
use std::time::Duration;

pub const MAX_TEXT_CHARS: usize = 200;
const EXPIRY_TICK: Duration = Duration::from_secs(1);

type Result = std::result::Result<Vec<Event>, CommandError>;

pub fn now_ms() -> i64 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    return since.as_millis() as i64;
}

/// Adds a notice, then drops the oldest ones beyond `cfg.max_active`.
pub async fn add(
    s: &Storage,
    session: SessionId,
    cfg: &NoticesConfig,
    text: &str,
    mode: NoticeMode,
    duration_secs: Option<u64>,
    now_ms: i64,
) -> Result {
    let text = text.trim();
    if text.is_empty() {
        return Err(CommandError::Invalid {
            reason: "notice text is empty".into(),
        });
    }

    let text: String = text.chars().take(MAX_TEXT_CHARS).collect();
    let expires = duration_secs.map(|d| now_ms.saturating_add((d as i64).saturating_mul(1000)));
    let notice = s.add_notice(session, &text, mode, expires).await?;
    let mut events = vec![Event::NoticeAdded { notice }];

    let all = s.notices(session).await?;
    let excess = all.len().saturating_sub(cfg.max_active.max(1));
    for old in all.into_iter().take(excess) {
        s.remove_notice(session, old.id).await?;
        events.push(Event::NoticeRemoved { id: old.id });
    }

    return Ok(events);
}

pub async fn remove(s: &Storage, session: SessionId, id: NoticeId) -> Result {
    if !s.remove_notice(session, id).await? {
        return Err(CommandError::NotFound);
    }

    return Ok(vec![Event::NoticeRemoved { id }]);
}

pub async fn clear(s: &Storage, session: SessionId) -> Result {
    let ids = s.clear_notices(session).await?;
    return Ok(ids
        .into_iter()
        .map(|id| Event::NoticeRemoved { id })
        .collect());
}

pub async fn expire(s: &Storage, session: SessionId, now_ms: i64) -> Result {
    let ids = s.take_expired_notices(session, now_ms).await?;
    return Ok(ids
        .into_iter()
        .map(|id| Event::NoticeRemoved { id })
        .collect());
}

async fn expire_open(rt: &Runtime) -> Result {
    let session = rt.sessions.id().await?;
    return expire(&rt.storage, session, now_ms()).await;
}

/// Removes the open session's notices as they expire, including any that expired while the daemon was down.
pub fn spawn_expiry(rt: &Runtime) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let mut tick = tokio::time::interval(EXPIRY_TICK);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tick.tick() => match expire_open(&rt).await {
                    Ok(events) => events.into_iter().for_each(|e| rt.bus.publish(e)),
                    Err(e) => tracing::error!("expiring notices: {e}"),
                },
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: SessionId = SessionId(1);

    /// A fresh database opens with a planned session, #1.
    async fn store() -> Storage {
        return Storage::open_memory().await.unwrap();
    }

    #[tokio::test]
    async fn add_validates_truncates_and_sets_expiry() {
        let s = store().await;
        let cfg = NoticesConfig::default();
        assert!(
            add(&s, S, &cfg, "  ", NoticeMode::Scroll, None, 0)
                .await
                .is_err()
        );
        let ev = add(
            &s,
            S,
            &cfg,
            &"x".repeat(500),
            NoticeMode::Static,
            Some(60),
            1_000,
        )
        .await
        .unwrap();
        let Event::NoticeAdded { notice } = &ev[0] else {
            panic!()
        };
        assert_eq!(notice.text.chars().count(), MAX_TEXT_CHARS);
        assert_eq!(notice.expires_at_ms, Some(61_000));
        let ev = add(&s, S, &cfg, "forever", NoticeMode::Scroll, None, 1_000)
            .await
            .unwrap();
        assert!(matches!(&ev[0], Event::NoticeAdded { notice } if notice.expires_at_ms.is_none()));
    }

    #[tokio::test]
    async fn oldest_notices_are_evicted_beyond_the_cap() {
        let s = store().await;
        let cfg = NoticesConfig {
            max_active: 2,
            ..Default::default()
        };
        let mut first = None;
        for t in ["a", "b", "c"] {
            let ev = add(&s, S, &cfg, t, NoticeMode::Scroll, None, 0)
                .await
                .unwrap();
            if let (None, Event::NoticeAdded { notice }) = (&first, &ev[0]) {
                first = Some(notice.id);
            }

            if t == "c" {
                assert_eq!(ev[1], Event::NoticeRemoved { id: first.unwrap() });
            }
        }

        let texts: Vec<_> = s
            .notices(S)
            .await
            .unwrap()
            .into_iter()
            .map(|n| n.text)
            .collect();
        assert_eq!(texts, ["b", "c"]);
    }

    #[tokio::test]
    async fn remove_clear_and_expire_report_events() {
        let s = store().await;
        let cfg = NoticesConfig::default();
        add(&s, S, &cfg, "short", NoticeMode::Scroll, Some(1), 0)
            .await
            .unwrap();
        add(&s, S, &cfg, "long", NoticeMode::Scroll, Some(100), 0)
            .await
            .unwrap();
        let ev = add(&s, S, &cfg, "keep", NoticeMode::Static, None, 0)
            .await
            .unwrap();
        let Event::NoticeAdded { notice: keep } = &ev[0] else {
            panic!()
        };

        assert_eq!(expire(&s, S, 500).await.unwrap(), []);
        assert_eq!(expire(&s, S, 1_000).await.unwrap().len(), 1);
        assert_eq!(
            remove(&s, S, NoticeId(999)).await,
            Err(CommandError::NotFound)
        );
        assert_eq!(clear(&s, S).await.unwrap().len(), 2);
        assert_eq!(remove(&s, S, keep.id).await, Err(CommandError::NotFound));
    }
}
