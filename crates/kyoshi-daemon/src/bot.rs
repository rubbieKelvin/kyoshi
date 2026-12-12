use crate::auth::TokenSource;
use crate::quota::{COST_DELETE, COST_INSERT};
use crate::runtime::Runtime;
use kyoshi_core::Event;
use reqwest::StatusCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

const DEFAULT_BASE: &str = "https://www.googleapis.com/youtube/v3";
/// YouTube rejects longer chat messages.
pub const MAX_MESSAGE_CHARS: usize = 200;

/// Where chat commands queue their replies. Until a bot account is signed in, replies are only logged.
#[derive(Clone, Default)]
pub struct BotHandle {
    tx: Arc<Mutex<Option<mpsc::Sender<BotJob>>>>,
    stop: Arc<Mutex<Option<CancellationToken>>>,
}

/// What the bot account does on YouTube.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotJob {
    Say(String),
    Delete(String),
}

pub fn clip(text: &str) -> String {
    let t = text.trim();
    if t.chars().count() <= MAX_MESSAGE_CHARS {
        return t.to_string();
    }

    let cut: String = t.chars().take(MAX_MESSAGE_CHARS - 1).collect();
    return format!("{cut}…");
}

impl BotHandle {
    /// Queues a reply without waiting; false when it was dropped (no bot, or the queue is full).
    pub fn send(&self, text: &str) -> bool {
        let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(tx) = tx else {
            tracing::info!(%text, "bot not signed in; reply not sent");
            return false;
        };

        return match tx.try_send(BotJob::Say(clip(text))) {
            Ok(()) => true,
            Err(_) => {
                tracing::warn!(%text, "bot queue full; reply dropped");
                false
            }
        };
    }

    /// Queues the deletion of a chat message; the bot must be a moderator of the chat.
    pub fn delete(&self, message_id: &str) -> Result<(), &'static str> {
        let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(tx) = tx else {
            return Err("the bot account is not signed in");
        };

        return tx
            .try_send(BotJob::Delete(message_id.to_string()))
            .map_err(|_| "the bot queue is full");
    }

    fn attach(&self, tx: mpsc::Sender<BotJob>, stop: CancellationToken) {
        *self.tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        *self.stop.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop);
    }

    #[cfg(test)]
    pub fn is_attached(&self) -> bool {
        return self.tx.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    }

    /// Stops the sender, for when the bot account signs out. Replies go back to being only logged.
    pub fn detach(&self) {
        *self.tx.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(stop) = self.stop.lock().unwrap_or_else(|e| e.into_inner()).take() {
            stop.cancel();
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    QuotaExceeded,
    Rejected(StatusCode, String),
    Network(String),
}

/// Turns an API response into success or a classified error.
async fn check(res: reqwest::Response) -> Result<(), SendError> {
    let status = res.status();
    if status.is_success() {
        return Ok(());
    }

    let v: serde_json::Value = res.json().await.unwrap_or_default();
    let reason = v["error"]["errors"][0]["reason"]
        .as_str()
        .unwrap_or("")
        .to_string();
    if matches!(reason.as_str(), "quotaExceeded" | "dailyLimitExceeded") {
        return Err(SendError::QuotaExceeded);
    }

    let detail = if reason.is_empty() {
        v["error"]["message"].as_str().unwrap_or("").to_string()
    } else {
        reason
    };
    return Err(SendError::Rejected(status, detail));
}

/// Posts one message with `liveChatMessages.insert`.
async fn deliver(
    http: &reqwest::Client,
    base: &str,
    token: &str,
    chat_id: &str,
    text: &str,
) -> Result<(), SendError> {
    let body = serde_json::json!({
        "snippet": {"liveChatId": chat_id, "type": "textMessageEvent", "textMessageDetails": {"messageText": text}}
    });

    let res = http
        .post(format!("{base}/liveChat/messages?part=snippet"))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|e| SendError::Network(e.to_string()))?;
    return check(res).await;
}

/// Removes a message with `liveChatMessages.delete`.
async fn remove(
    http: &reqwest::Client,
    base: &str,
    token: &str,
    message_id: &str,
) -> Result<(), SendError> {
    let res = http
        .delete(format!("{base}/liveChat/messages"))
        .query(&[("id", message_id)])
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| SendError::Network(e.to_string()))?;
    return check(res).await;
}

/// Carries out one job. Returns whether a request was made, which is what the spacing counts.
async fn perform<T: TokenSource>(
    rt: &Runtime,
    tokens: &T,
    http: &reqwest::Client,
    base: &str,
    job: &BotJob,
) -> bool {
    let (cost, what) = match job {
        BotJob::Say(_) => (COST_INSERT, "reply"),
        BotJob::Delete(_) => (COST_DELETE, "delete"),
    };

    let chat_id = match job {
        BotJob::Say(text) => {
            let Some(id) = rt.live_chat.get() else {
                tracing::warn!(%text, "no active live chat; reply dropped");
                return false;
            };

            Some(id)
        }

        BotJob::Delete(_) => None,
    };

    if !rt.quota.allow(cost, crate::notices::now_ms()).await {
        tracing::warn!(?job, "quota reserve reached; {what} refused");
        return false;
    }

    let token = match tokens.access_token().await {
        Ok(t) => t,
        Err(e) => {
            tracing::error!("bot token: {e}");
            return false;
        }
    };

    let result = match (job, &chat_id) {
        (BotJob::Say(text), Some(chat)) => deliver(http, base, &token, chat, text).await,
        (BotJob::Delete(id), _) => remove(http, base, &token, id).await,
        _ => return false,
    };

    match result {
        Ok(()) => {
            rt.quota.record(cost, crate::notices::now_ms()).await;
            if let BotJob::Delete(id) = job {
                // Deleted on YouTube; hide it everywhere we show it too.
                match rt.storage.set_hidden(id, true).await {
                    Ok(true) => rt.bus.publish(Event::MessageHidden {
                        id: id.clone(),
                        hidden: true,
                    }),
                    Ok(false) => {}
                    Err(e) => tracing::error!("hiding deleted message: {e}"),
                }
            }
        }

        Err(SendError::QuotaExceeded) => {
            tracing::error!(
                "YouTube reports the daily quota is spent; bot actions paused until it resets"
            );
            rt.quota.mark_exhausted(crate::notices::now_ms()).await;
        }

        Err(e) => tracing::error!(?e, ?job, "bot {what} failed"),
    }

    return true;
}

/// Runs queued jobs one at a time, no faster than `interval`, and only while the quota allows.
async fn run_sender<T: TokenSource>(
    rt: Runtime,
    tokens: T,
    base: String,
    mut rx: mpsc::Receiver<BotJob>,
    fixed_interval: Option<Duration>,
    stop: CancellationToken,
) {
    let http = reqwest::Client::new();
    let mut last: Option<Instant> = None;
    loop {
        let job = tokio::select! {
            _ = stop.cancelled() => return,
            j = rx.recv() => match j {
                Some(j) => j,
                None => return,
            },
        };

        if let Some(l) = last {
            // Read each time, so a changed setting applies to the next message.
            let interval = fixed_interval.unwrap_or_else(|| {
                Duration::from_secs_f64(rt.cfg().bot.min_interval_secs.max(0.0))
            });
            let wait = interval.saturating_sub(l.elapsed());
            tokio::select! {
                _ = stop.cancelled() => return,
                _ = tokio::time::sleep(wait) => {}
            }
        }

        if perform(&rt, &tokens, &http, &base, &job).await {
            last = Some(Instant::now());
        }
    }
}

/// Starts the sender with the bot account's tokens and attaches it to `rt.bot`.
pub fn spawn<T: TokenSource>(rt: &Runtime, tokens: T) {
    spawn_with_base(rt, tokens, DEFAULT_BASE.to_string());
}

fn spawn_with_base<T: TokenSource>(rt: &Runtime, tokens: T, base: String) {
    let cap = rt.config.bot.queue_cap.max(1);
    let (tx, rx) = mpsc::channel(cap);
    let stop = rt.shutdown.child_token();
    rt.bot.attach(tx, stop.clone());
    tracing::info!("bot sender ready");
    rt.tasks
        .spawn(run_sender(rt.clone(), tokens, base, rx, None, stop));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthError;
    use crate::config::{BotConfig, Config, QuotaConfig};
    use crate::storage::Storage;
    use axum::extract::{Query, State};
    use axum::http::{HeaderMap, StatusCode as Code};
    use axum::routing::post;
    use axum::{Json, Router};
    use kyoshi_core::Event;
    use serde_json::{Value, json};

    struct Fixed;
    impl TokenSource for Fixed {
        async fn access_token(&self) -> Result<String, AuthError> {
            return Ok("bot-token".into());
        }
    }

    type Seen = Arc<Mutex<Vec<(Instant, Value, String)>>>;

    /// A stand-in for the YouTube API that records requests and answers with a fixed response.
    async fn mock(status: u16, body: Value) -> (String, Seen) {
        let seen: Seen = Arc::new(Mutex::new(Vec::new()));
        async fn handle_delete(
            State((seen, status, body)): State<(Seen, u16, Value)>,
            headers: HeaderMap,
            Query(q): Query<std::collections::HashMap<String, String>>,
        ) -> (Code, Json<Value>) {
            let auth = headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            seen.lock()
                .unwrap()
                .push((Instant::now(), json!({"delete": q.get("id")}), auth));
            return (Code::from_u16(status).unwrap(), Json(body));
        }

        async fn handle(
            State((seen, status, body)): State<(Seen, u16, Value)>,
            headers: HeaderMap,
            Json(req): Json<Value>,
        ) -> (Code, Json<Value>) {
            let auth = headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            seen.lock().unwrap().push((Instant::now(), req, auth));
            return (Code::from_u16(status).unwrap(), Json(body));
        }

        let app = Router::new()
            .route("/liveChat/messages", post(handle).delete(handle_delete))
            .with_state((seen.clone(), status, body));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        return (base, seen);
    }

    async fn runtime(budget: u32, reserve: u32, chat: Option<&str>) -> Runtime {
        let config = Config {
            quota: QuotaConfig {
                daily_budget: budget,
                reserve,
            },
            bot: BotConfig::default(),
            ..Config::default()
        };
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        if let Some(c) = chat {
            rt.live_chat.set(c.to_string());
        }

        return rt;
    }

    fn start(rt: &Runtime, base: &str, interval: Duration) -> mpsc::Sender<BotJob> {
        let (tx, rx) = mpsc::channel(10);
        rt.tasks.spawn(run_sender(
            rt.clone(),
            Fixed,
            base.to_string(),
            rx,
            Some(interval),
            rt.shutdown.clone(),
        ));
        return tx;
    }

    async fn settle(rt: &Runtime, tx: mpsc::Sender<BotJob>) {
        drop(tx);
        rt.tasks.close();
        rt.tasks.wait().await;
    }

    #[test]
    fn long_messages_are_clipped_to_youtubes_limit() {
        assert_eq!(clip("  hi  "), "hi");
        let long = "x".repeat(500);
        let c = clip(&long);
        assert_eq!(c.chars().count(), MAX_MESSAGE_CHARS);
        assert!(c.ends_with('…'));
    }

    #[test]
    fn handle_without_a_bot_drops_replies() {
        assert!(!BotHandle::default().send("hello"));
    }

    #[tokio::test]
    async fn deliver_posts_the_insert_request_with_the_bot_token() {
        let (base, seen) = mock(200, serde_json::json!({})).await;
        deliver(
            &reqwest::Client::new(),
            &base,
            "tok",
            "chat-1",
            "Commands: !help",
        )
        .await
        .unwrap();
        let (_, body, auth) = seen.lock().unwrap()[0].clone();
        assert_eq!(auth, "Bearer tok");
        assert_eq!(body["snippet"]["liveChatId"], "chat-1");
        assert_eq!(body["snippet"]["type"], "textMessageEvent");
        assert_eq!(
            body["snippet"]["textMessageDetails"]["messageText"],
            "Commands: !help"
        );
    }

    #[tokio::test]
    async fn deliver_classifies_quota_and_other_errors() {
        let quota = serde_json::json!({"error": {"errors": [{"reason": "quotaExceeded"}]}});
        let (base, _) = mock(403, quota).await;
        assert_eq!(
            deliver(&reqwest::Client::new(), &base, "t", "c", "x").await,
            Err(SendError::QuotaExceeded)
        );

        let ended = serde_json::json!({"error": {"errors": [{"reason": "liveChatEnded"}]}});
        let (base, _) = mock(403, ended).await;
        assert_eq!(
            deliver(&reqwest::Client::new(), &base, "t", "c", "x").await,
            Err(SendError::Rejected(
                StatusCode::FORBIDDEN,
                "liveChatEnded".into()
            ))
        );
    }

    #[tokio::test]
    async fn sender_spaces_messages_and_pays_for_each() {
        let (base, seen) = mock(200, serde_json::json!({})).await;
        let rt = runtime(10_000, 1_000, Some("chat-1")).await;
        let mut sub = rt.bus.subscribe();
        let tx = start(&rt, &base, Duration::from_millis(300));
        for t in ["one", "two", "three"] {
            tx.send(BotJob::Say(t.into())).await.unwrap();
        }

        settle(&rt, tx).await;

        let seen = seen.lock().unwrap().clone();
        let texts: Vec<_> = seen
            .iter()
            .map(|(_, b, _)| {
                b["snippet"]["textMessageDetails"]["messageText"]
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(texts, ["one", "two", "three"]);
        for pair in seen.windows(2) {
            assert!(
                pair[1].0 - pair[0].0 >= Duration::from_millis(290),
                "messages must be spaced out"
            );
        }

        assert_eq!(
            rt.quota.state(crate::notices::now_ms()).await.unwrap().used,
            60
        );
        assert!(matches!(sub.try_recv(), Ok(Event::QuotaChanged { .. })));
    }

    #[tokio::test]
    async fn replies_stop_when_the_reserve_would_be_breached() {
        let (base, seen) = mock(200, serde_json::json!({})).await;
        let rt = runtime(200, 150, Some("chat-1")).await;
        let tx = start(&rt, &base, Duration::ZERO);
        for t in ["a", "b", "c", "d"] {
            tx.send(BotJob::Say(t.into())).await.unwrap();
        }

        settle(&rt, tx).await;
        assert_eq!(
            seen.lock().unwrap().len(),
            2,
            "budget 200, reserve 150: only two 20-unit replies fit"
        );
    }

    #[tokio::test]
    async fn deleting_a_message_calls_youtube_pays_for_it_and_hides_it_locally() {
        use kyoshi_core::{Author, Badges, ChatMessage, MessageKind, Platform};
        let (base, seen) = mock(200, json!({})).await;
        let rt = runtime(10_000, 1_000, None).await;
        let message = ChatMessage {
            id: "msg-1".into(),
            platform: Platform::YouTube,
            author: Author {
                id: "a".into(),
                name: "n".into(),
                avatar_url: None,
                badges: Badges::default(),
            },
            text: "rude".into(),
            kind: MessageKind::Text,
            published_at_ms: 1,
        };

        rt.storage
            .insert_message(rt.sessions.id().await.unwrap(), &message)
            .await
            .unwrap();
        let mut sub = rt.bus.subscribe();
        let tx = start(&rt, &base, Duration::ZERO);
        tx.send(BotJob::Delete("msg-1".into())).await.unwrap();
        settle(&rt, tx).await;

        let (_, body, auth) = seen.lock().unwrap()[0].clone();
        assert_eq!(
            (body["delete"].as_str(), auth.as_str()),
            (Some("msg-1"), "Bearer bot-token")
        );
        assert_eq!(
            rt.quota.state(crate::notices::now_ms()).await.unwrap().used,
            20
        );
        assert!(
            rt.storage
                .recent_chat(rt.sessions.id().await.unwrap(), 5)
                .await
                .unwrap()[0]
                .hidden
        );
        let mut events = Vec::new();
        while let Ok(e) = sub.try_recv() {
            events.push(e);
        }

        assert!(events.contains(&Event::MessageHidden {
            id: "msg-1".into(),
            hidden: true
        }));
    }

    #[tokio::test]
    async fn detaching_stops_the_sender_and_goes_back_to_logging_only() {
        let rt = runtime(10_000, 1_000, Some("chat-1")).await;
        let (base, seen) = mock(200, json!({})).await;
        let _ = base;
        let tokens = Fixed;
        spawn_with_base(&rt, tokens, "http://127.0.0.1:1".into());
        assert!(rt.bot.is_attached());
        rt.bot.detach();
        assert!(!rt.bot.is_attached());
        assert!(!rt.bot.send("hello"), "no bot, so the reply is only logged");
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn delete_needs_a_signed_in_bot() {
        assert_eq!(
            BotHandle::default().delete("x"),
            Err("the bot account is not signed in")
        );
    }

    #[tokio::test]
    async fn nothing_is_sent_without_an_active_chat() {
        let (base, seen) = mock(200, serde_json::json!({})).await;
        let rt = runtime(10_000, 1_000, None).await;
        let tx = start(&rt, &base, Duration::ZERO);
        tx.send(BotJob::Say("hello".into())).await.unwrap();
        settle(&rt, tx).await;
        assert!(seen.lock().unwrap().is_empty());
        assert_eq!(
            rt.quota.state(crate::notices::now_ms()).await.unwrap().used,
            0
        );
    }

    #[tokio::test]
    async fn quota_exceeded_from_the_api_pauses_replies_for_the_day() {
        let quota = serde_json::json!({"error": {"errors": [{"reason": "quotaExceeded"}]}});
        let (base, seen) = mock(403, quota).await;
        let rt = runtime(10_000, 1_000, Some("chat-1")).await;
        let tx = start(&rt, &base, Duration::ZERO);
        tx.send(BotJob::Say("first".into())).await.unwrap();
        tx.send(BotJob::Say("second".into())).await.unwrap();
        settle(&rt, tx).await;
        assert_eq!(
            seen.lock().unwrap().len(),
            1,
            "after the API says no, the governor stops further attempts"
        );
        assert!(!rt.quota.allow(COST_INSERT, crate::notices::now_ms()).await);
    }
}
