use crate::auth::TokenSource;
use crate::quota::COST_INSERT;
use crate::runtime::Runtime;
use reqwest::StatusCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const DEFAULT_BASE: &str = "https://www.googleapis.com/youtube/v3";
/// YouTube rejects longer chat messages.
pub const MAX_MESSAGE_CHARS: usize = 200;

/// Where chat commands queue their replies. Until a bot account is signed in, replies are only logged.
#[derive(Clone, Default)]
pub struct BotHandle {
    tx: Arc<Mutex<Option<mpsc::Sender<String>>>>,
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
        return match tx.try_send(clip(text)) {
            Ok(()) => true,
            Err(_) => {
                tracing::warn!(%text, "bot queue full; reply dropped");
                false
            }
        };
    }

    fn attach(&self, tx: mpsc::Sender<String>) {
        *self.tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    QuotaExceeded,
    Rejected(StatusCode, String),
    Network(String),
}

/// Posts one message with `liveChatMessages.insert`.
async fn deliver(http: &reqwest::Client, base: &str, token: &str, chat_id: &str, text: &str) -> Result<(), SendError> {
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
    let status = res.status();
    if status.is_success() {
        return Ok(());
    }
    let v: serde_json::Value = res.json().await.unwrap_or_default();
    let reason = v["error"]["errors"][0]["reason"].as_str().unwrap_or("").to_string();
    if matches!(reason.as_str(), "quotaExceeded" | "dailyLimitExceeded") {
        return Err(SendError::QuotaExceeded);
    }
    let detail = if reason.is_empty() { v["error"]["message"].as_str().unwrap_or("").to_string() } else { reason };
    return Err(SendError::Rejected(status, detail));
}

/// Sends queued replies one at a time, no faster than `interval`, and only while the quota allows.
async fn run_sender<T: TokenSource>(
    rt: Runtime,
    tokens: T,
    base: String,
    mut rx: mpsc::Receiver<String>,
    interval: Duration,
) {
    let http = reqwest::Client::new();
    let mut last: Option<Instant> = None;
    loop {
        let text = tokio::select! {
            _ = rt.shutdown.cancelled() => return,
            t = rx.recv() => match t {
                Some(t) => t,
                None => return,
            },
        };
        if let Some(l) = last {
            let wait = interval.saturating_sub(l.elapsed());
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tokio::time::sleep(wait) => {}
            }
        }
        let Some(chat_id) = rt.live_chat.get() else {
            tracing::warn!(%text, "no active live chat; reply dropped");
            continue;
        };
        let now = crate::notices::now_ms();
        if !rt.quota.allow_reply(now).await {
            tracing::warn!(%text, "quota reserve reached; reply refused");
            continue;
        }
        let token = match tokens.access_token().await {
            Ok(t) => t,
            Err(e) => {
                tracing::error!("bot token: {e}");
                continue;
            }
        };
        last = Some(Instant::now());
        match deliver(&http, &base, &token, &chat_id, &text).await {
            Ok(()) => rt.quota.record(COST_INSERT, crate::notices::now_ms()).await,
            Err(SendError::QuotaExceeded) => {
                tracing::error!("YouTube reports the daily quota is spent; replies paused until it resets");
                rt.quota.mark_exhausted(crate::notices::now_ms()).await;
            }
            Err(e) => tracing::error!(?e, %text, "bot reply failed"),
        }
    }
}

/// Starts the sender with the bot account's tokens and attaches it to `rt.bot`.
pub fn spawn<T: TokenSource>(rt: &Runtime, tokens: T) {
    let cap = rt.config.bot.queue_cap.max(1);
    let interval = Duration::from_secs_f64(rt.config.bot.min_interval_secs.max(0.0));
    let (tx, rx) = mpsc::channel(cap);
    rt.bot.attach(tx);
    tracing::info!("bot sender ready");
    rt.tasks.spawn(run_sender(rt.clone(), tokens, DEFAULT_BASE.to_string(), rx, interval));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthError;
    use crate::config::{BotConfig, Config, QuotaConfig};
    use crate::storage::Storage;
    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode as Code};
    use axum::routing::post;
    use axum::{Json, Router};
    use kyoshi_core::Event;
    use serde_json::Value;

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
        async fn handle(
            State((seen, status, body)): State<(Seen, u16, Value)>,
            headers: HeaderMap,
            Json(req): Json<Value>,
        ) -> (Code, Json<Value>) {
            let auth = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            seen.lock().unwrap().push((Instant::now(), req, auth));
            return (Code::from_u16(status).unwrap(), Json(body));
        }
        let app = Router::new().route("/liveChat/messages", post(handle)).with_state((seen.clone(), status, body));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        return (base, seen);
    }

    async fn runtime(budget: u32, reserve: u32, chat: Option<&str>) -> Runtime {
        let config = Config { quota: QuotaConfig { daily_budget: budget, reserve }, bot: BotConfig::default(), ..Config::default() };
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        if let Some(c) = chat {
            rt.live_chat.set(c.to_string());
        }
        return rt;
    }

    fn start(rt: &Runtime, base: &str, interval: Duration) -> mpsc::Sender<String> {
        let (tx, rx) = mpsc::channel(10);
        rt.tasks.spawn(run_sender(rt.clone(), Fixed, base.to_string(), rx, interval));
        return tx;
    }

    async fn settle(rt: &Runtime, tx: mpsc::Sender<String>) {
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
        deliver(&reqwest::Client::new(), &base, "tok", "chat-1", "Commands: !help").await.unwrap();
        let (_, body, auth) = seen.lock().unwrap()[0].clone();
        assert_eq!(auth, "Bearer tok");
        assert_eq!(body["snippet"]["liveChatId"], "chat-1");
        assert_eq!(body["snippet"]["type"], "textMessageEvent");
        assert_eq!(body["snippet"]["textMessageDetails"]["messageText"], "Commands: !help");
    }

    #[tokio::test]
    async fn deliver_classifies_quota_and_other_errors() {
        let quota = serde_json::json!({"error": {"errors": [{"reason": "quotaExceeded"}]}});
        let (base, _) = mock(403, quota).await;
        assert_eq!(deliver(&reqwest::Client::new(), &base, "t", "c", "x").await, Err(SendError::QuotaExceeded));

        let ended = serde_json::json!({"error": {"errors": [{"reason": "liveChatEnded"}]}});
        let (base, _) = mock(403, ended).await;
        assert_eq!(
            deliver(&reqwest::Client::new(), &base, "t", "c", "x").await,
            Err(SendError::Rejected(StatusCode::FORBIDDEN, "liveChatEnded".into()))
        );
    }

    #[tokio::test]
    async fn sender_spaces_messages_and_pays_for_each() {
        let (base, seen) = mock(200, serde_json::json!({})).await;
        let rt = runtime(10_000, 1_000, Some("chat-1")).await;
        let mut sub = rt.bus.subscribe();
        let tx = start(&rt, &base, Duration::from_millis(300));
        for t in ["one", "two", "three"] {
            tx.send(t.into()).await.unwrap();
        }
        settle(&rt, tx).await;

        let seen = seen.lock().unwrap().clone();
        let texts: Vec<_> = seen.iter().map(|(_, b, _)| b["snippet"]["textMessageDetails"]["messageText"].as_str().unwrap().to_string()).collect();
        assert_eq!(texts, ["one", "two", "three"]);
        for pair in seen.windows(2) {
            assert!(pair[1].0 - pair[0].0 >= Duration::from_millis(290), "messages must be spaced out");
        }
        assert_eq!(rt.quota.state(crate::notices::now_ms()).await.unwrap().used, 60);
        assert!(matches!(sub.try_recv(), Ok(Event::QuotaChanged { .. })));
    }

    #[tokio::test]
    async fn replies_stop_when_the_reserve_would_be_breached() {
        let (base, seen) = mock(200, serde_json::json!({})).await;
        let rt = runtime(200, 150, Some("chat-1")).await;
        let tx = start(&rt, &base, Duration::ZERO);
        for t in ["a", "b", "c", "d"] {
            tx.send(t.into()).await.unwrap();
        }
        settle(&rt, tx).await;
        assert_eq!(seen.lock().unwrap().len(), 2, "budget 200, reserve 150: only two 20-unit replies fit");
    }

    #[tokio::test]
    async fn nothing_is_sent_without_an_active_chat() {
        let (base, seen) = mock(200, serde_json::json!({})).await;
        let rt = runtime(10_000, 1_000, None).await;
        let tx = start(&rt, &base, Duration::ZERO);
        tx.send("hello".into()).await.unwrap();
        settle(&rt, tx).await;
        assert!(seen.lock().unwrap().is_empty());
        assert_eq!(rt.quota.state(crate::notices::now_ms()).await.unwrap().used, 0);
    }

    #[tokio::test]
    async fn quota_exceeded_from_the_api_pauses_replies_for_the_day() {
        let quota = serde_json::json!({"error": {"errors": [{"reason": "quotaExceeded"}]}});
        let (base, seen) = mock(403, quota).await;
        let rt = runtime(10_000, 1_000, Some("chat-1")).await;
        let tx = start(&rt, &base, Duration::ZERO);
        tx.send("first".into()).await.unwrap();
        tx.send("second".into()).await.unwrap();
        settle(&rt, tx).await;
        assert_eq!(seen.lock().unwrap().len(), 1, "after the API says no, the governor stops further attempts");
        assert!(!rt.quota.allow_reply(crate::notices::now_ms()).await);
    }
}
