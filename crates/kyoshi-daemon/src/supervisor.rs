//! Starts, stops and restarts the YouTube chat reader and the bot as accounts, secrets and settings
//! change, so signing in from the app takes effect without restarting the daemon.

use crate::auth::{Account, KeychainTokenSource};
use crate::ingest::{self, youtube::YouTubeIngest};
use crate::runtime::Runtime;
use kyoshi_core::YoutubeStatus;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// A chat reader ready to run, or why there isn't one.
fn build_source(
    rt: &Runtime,
) -> Result<YouTubeIngest<KeychainTokenSource>, (YoutubeStatus, String)> {
    let cfg = rt.cfg();
    let Some(client_id) = cfg
        .youtube
        .client_id
        .clone()
        .filter(|s| !s.trim().is_empty())
    else {
        return Err((
            YoutubeStatus::NotConfigured,
            "Enter the Google client ID in Settings".into(),
        ));
    };

    let tokens =
        KeychainTokenSource::load(&*rt.secrets, &client_id, Account::Streamer).map_err(|_| {
            (
                YoutubeStatus::Disconnected,
                "Sign in with your Google account in Settings".to_string(),
            )
        })?;
    let live_chat_id = cfg
        .youtube
        .live_chat_id
        .clone()
        .filter(|s| !s.trim().is_empty());
    return Ok(YouTubeIngest::new(
        tokens,
        live_chat_id,
        rt.quota.clone(),
        rt.live_chat.clone(),
        rt.youtube.clone(),
    ));
}

/// One try at finding the live broadcast and reading its chat, until the chat ends or it is stopped.
async fn attempt(rt: &Runtime) {
    match build_source(rt) {
        Err((status, reason)) => rt.youtube.set_status(status, Some(reason)),
        Ok(source) => {
            let stop = rt.shutdown.child_token();
            *rt.youtube_session.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop.clone());
            ingest::run(rt, source, stop).await;
            *rt.youtube_session.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
}

async fn youtube_loop(rt: Runtime) {
    let mut links = rt.links.subscribe();
    let mut connect = rt.connect_requests.subscribe();
    let mut settings = rt.settings.subscribe();
    let mut was_ready = false;
    let mut attempt_now = true;
    loop {
        if attempt_now {
            attempt_now = false;
            attempt(&rt).await;
        }

        let auto = rt.cfg().youtube.auto_connect_secs;
        let auto_wait = async {
            if auto > 0 && !rt.youtube_paused.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_secs(auto)).await;
            } else {
                std::future::pending::<()>().await;
            }
        };

        tokio::select! {
            _ = rt.shutdown.cancelled() => return,
            _ = connect.changed() => attempt_now = true,
            _ = auto_wait => attempt_now = true,
            _ = links.changed() => {
                // Signing in (or entering the client ID or secret) just made reading possible: try once.
                let ready = build_source(&rt).is_ok();
                attempt_now = ready && !was_ready && !rt.youtube_paused.load(Ordering::Relaxed);
                was_ready = ready;
                if !ready {
                    if let Err((status, reason)) = build_source(&rt) {
                        rt.youtube.set_status(status, Some(reason));
                    }
                }
            }

            _ = settings.changed() => {
                if let Err((status, reason)) = build_source(&rt) {
                    rt.youtube.set_status(status, Some(reason));
                }
            }
        }
    }
}

/// Runs the bot while its account is signed in, and stops it when it isn't.
fn sync_bot(rt: &Runtime) {
    let cfg = rt.cfg();
    let tokens = cfg
        .youtube
        .client_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .and_then(|id| KeychainTokenSource::load(&*rt.secrets, &id, Account::Bot).ok());
    // Restart it even if it is running, so a changed account or secret is picked up.
    rt.bot.detach();
    match tokens {
        Some(tokens) => {
            crate::bot::spawn(rt, tokens);
            rt.youtube.update(|y| y.bot_ready = true);
        }

        None => rt.youtube.update(|y| y.bot_ready = false),
    }
}

async fn bot_loop(rt: Runtime) {
    let mut links = rt.links.subscribe();
    let mut settings = rt.settings.subscribe();
    loop {
        sync_bot(&rt);
        tokio::select! {
            _ = rt.shutdown.cancelled() => return,
            _ = links.changed() => {}
            _ = settings.changed() => {}
        }
    }
}

pub fn spawn(rt: &Runtime) {
    rt.tasks.spawn(youtube_loop(rt.clone()));
    rt.tasks.spawn(bot_loop(rt.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SECRET_CLIENT;
    use crate::config::{Config, YouTubeConfig};
    use crate::storage::Storage;

    async fn rt_with(client_id: Option<&str>) -> Runtime {
        let config = Config {
            youtube: YouTubeConfig {
                client_id: client_id.map(str::to_string),
                ..Default::default()
            },
            ..Config::default()
        };
        return Runtime::new(config, Storage::open_memory().await.unwrap());
    }

    fn reason(
        r: Result<YouTubeIngest<KeychainTokenSource>, (YoutubeStatus, String)>,
    ) -> (YoutubeStatus, String) {
        return r.err().expect("expected the reader not to be ready");
    }

    #[tokio::test]
    async fn the_reader_says_what_is_missing_before_it_can_start() {
        let rt = rt_with(None).await;
        let (status, why) = reason(build_source(&rt));
        assert_eq!(status, YoutubeStatus::NotConfigured);
        assert!(why.contains("client ID"));

        let rt = rt_with(Some("id.apps.googleusercontent.com")).await;
        let (status, why) = reason(build_source(&rt));
        assert_eq!(status, YoutubeStatus::Disconnected);
        assert!(why.contains("Sign in"), "{why}");

        rt.secrets.set(SECRET_CLIENT, "secret").unwrap();
        rt.secrets
            .set(Account::Streamer.refresh_key(), "refresh")
            .unwrap();
        assert!(build_source(&rt).is_ok());
    }

    #[tokio::test]
    async fn the_bot_runs_while_its_account_is_signed_in_and_stops_when_it_is_not() {
        let rt = rt_with(Some("id.apps.googleusercontent.com")).await;
        sync_bot(&rt);
        assert!(!rt.bot.is_attached() && !rt.youtube.get().bot_ready);

        rt.secrets.set(SECRET_CLIENT, "secret").unwrap();
        rt.secrets
            .set(Account::Bot.refresh_key(), "refresh")
            .unwrap();
        sync_bot(&rt);
        assert!(rt.bot.is_attached() && rt.youtube.get().bot_ready);
        sync_bot(&rt);
        assert!(rt.bot.is_attached(), "syncing again keeps it running");

        rt.secrets.delete(Account::Bot.refresh_key()).unwrap();
        sync_bot(&rt);
        assert!(!rt.bot.is_attached() && !rt.youtube.get().bot_ready);
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn disconnect_pauses_automatic_reconnects_until_connect_is_requested() {
        let rt = rt_with(None).await;
        rt.disconnect_youtube();
        assert!(rt.youtube_paused.load(Ordering::Relaxed));
        let rx = rt.connect_requests.subscribe();
        rt.request_connect();
        assert!(!rt.youtube_paused.load(Ordering::Relaxed));
        assert!(rx.has_changed().unwrap());
    }

    #[tokio::test]
    async fn disconnect_stops_a_running_session() {
        let rt = rt_with(None).await;
        let stop = tokio_util::sync::CancellationToken::new();
        *rt.youtube_session.lock().unwrap() = Some(stop.clone());
        rt.disconnect_youtube();
        assert!(stop.is_cancelled());
    }
}
