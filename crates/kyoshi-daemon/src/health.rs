//! Readiness checks: whether the accounts, keys, OBS, microphone and speech model will work, so a
//! problem shows up before the stream starts instead of during it. Run at startup, when asked, when
//! credentials change, before connecting to a broadcast, and every so often.

use crate::auth::{
    Account, AuthError, KeychainTokenSource, SECRET_CLIENT, SECRET_DEEPSEEK, TokenSource,
};
use crate::bus::EventBus;
use crate::runtime::Runtime;
use kyoshi_core::{
    AuthAccount, Event, HealthFix, HealthItem, HealthState, HealthStatus, ObsStatus,
};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

const RECHECK: Duration = Duration::from_secs(15 * 60);
const NETWORK_TIMEOUT: Duration = Duration::from_secs(10);
const HELPER_CHECK_TIMEOUT: Duration = Duration::from_secs(15);
/// Downloading the speech model can take a while on a slow connection.
const HELPER_PREPARE_TIMEOUT: Duration = Duration::from_secs(600);

/// The latest results, shared with clients; `request` asks the loop for a fresh run.
#[derive(Clone)]
pub struct HealthHandle {
    state: Arc<Mutex<HealthState>>,
    bus: EventBus,
    wake: Arc<Notify>,
}

impl HealthHandle {
    pub fn new(bus: EventBus) -> Self {
        return Self {
            state: Arc::default(),
            bus,
            wake: Arc::new(Notify::new()),
        };
    }

    pub fn get(&self) -> HealthState {
        return self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }

    pub fn request(&self) {
        self.wake.notify_one();
    }

    fn set(&self, f: impl FnOnce(&mut HealthState)) {
        let next = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut s);
            s.clone()
        };

        self.bus.publish(Event::HealthChanged { state: next });
    }
}

fn item(
    id: &str,
    label: &str,
    status: HealthStatus,
    detail: Option<&str>,
    fix: Option<HealthFix>,
) -> HealthItem {
    return HealthItem {
        id: id.into(),
        label: label.into(),
        status,
        detail: detail.map(str::to_string),
        fix,
    };
}

fn account_label(account: AuthAccount) -> &'static str {
    return match account {
        AuthAccount::Streamer => "Your Google account",
        AuthAccount::Bot => "Bot Google account",
    };
}

fn account_id(account: AuthAccount) -> &'static str {
    return match account {
        AuthAccount::Streamer => "google-streamer",
        AuthAccount::Bot => "google-bot",
    };
}

/// What a token refresh result means for an account. The bot is optional, so a bot that was never
/// signed in is only a warning; an expired one is a problem, because replies would fail.
pub fn google_item(
    account: AuthAccount,
    refresh: Result<(), AuthError>,
    channel: Option<&str>,
) -> HealthItem {
    let (id, label) = (account_id(account), account_label(account));
    let sign_in = Some(HealthFix::SignIn { account });
    return match refresh {
        Ok(()) => item(
            id,
            label,
            HealthStatus::Ok,
            Some(&format!(
                "Signed in{}",
                channel.map(|c| format!(" as {c}")).unwrap_or_default()
            )),
            None,
        ),
        Err(AuthError::NotSignedIn) => {
            let status = if account == AuthAccount::Bot {
                HealthStatus::Warning
            } else {
                HealthStatus::Problem
            };
            let why = if account == AuthAccount::Bot {
                "Not signed in, so the bot won't reply in chat"
            } else {
                "Not signed in, so chat can't be read"
            };
            item(id, label, status, Some(why), sign_in)
        }

        Err(AuthError::OAuth(msg)) if msg.contains("invalid_grant") => item(
            id,
            label,
            HealthStatus::Problem,
            Some(
                "The sign-in expired or was revoked. Google apps in Testing status expire every 7 days",
            ),
            sign_in,
        ),
        Err(AuthError::Http(e)) => item(
            id,
            label,
            HealthStatus::Warning,
            Some(&format!(
                "Couldn't reach Google to check: {}",
                e.without_url()
            )),
            None,
        ),
        Err(e) => item(
            id,
            label,
            HealthStatus::Problem,
            Some(&e.to_string()),
            sign_in,
        ),
    };
}

async fn google(rt: &Runtime, account: AuthAccount) -> HealthItem {
    let cfg = rt.cfg();
    let Some(client_id) = cfg
        .youtube
        .client_id
        .clone()
        .filter(|s| !s.trim().is_empty())
    else {
        return item(
            account_id(account),
            account_label(account),
            HealthStatus::Problem,
            Some("Enter the Google client ID in Settings"),
            None,
        );
    };

    if rt.secrets.get(SECRET_CLIENT).ok().flatten().is_none() {
        return item(
            account_id(account),
            account_label(account),
            HealthStatus::Problem,
            Some("Enter the Google client secret in Settings"),
            None,
        );
    }

    let channel = rt.auth.state().entry(account).channel.clone();
    let refresh = match KeychainTokenSource::load(&*rt.secrets, &client_id, Account::from(account))
    {
        Err(e) => Err(e),
        Ok(source) => match tokio::time::timeout(NETWORK_TIMEOUT, source.access_token()).await {
            Ok(r) => r.map(|_| ()),
            Err(_) => Err(AuthError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "timed out",
            ))),
        },
    };

    // A timeout is a network problem, not a bad sign-in.
    let refresh = match refresh {
        Err(AuthError::Io(e)) if e.kind() == std::io::ErrorKind::TimedOut => {
            return item(
                account_id(account),
                account_label(account),
                HealthStatus::Warning,
                Some("Couldn't reach Google to check"),
                None,
            );
        }

        other => other,
    };

    return google_item(account, refresh, channel.as_deref());
}

/// Asks DeepSeek's free model-list endpoint, which needs a valid key but costs nothing.
async fn deepseek(rt: &Runtime) -> HealthItem {
    let label = "DeepSeek key";
    let Some(key) = rt
        .secrets
        .get(SECRET_DEEPSEEK)
        .ok()
        .flatten()
        .filter(|k| !k.trim().is_empty())
    else {
        return item(
            "deepseek",
            label,
            HealthStatus::Warning,
            Some("No key set, so summaries and !whatsup answers are off"),
            None,
        );
    };

    let base = rt.cfg().summary.base_url.trim_end_matches('/').to_string();
    let call = reqwest::Client::new()
        .get(format!("{base}/models"))
        .bearer_auth(key.trim())
        .timeout(NETWORK_TIMEOUT)
        .send()
        .await;
    return match call {
        Ok(r) if r.status().as_u16() == 401 => item(
            "deepseek",
            label,
            HealthStatus::Problem,
            Some("DeepSeek rejected the key"),
            None,
        ),
        Ok(r) if r.status().is_success() => item(
            "deepseek",
            label,
            HealthStatus::Ok,
            Some("Key accepted"),
            None,
        ),
        Ok(r) => item(
            "deepseek",
            label,
            HealthStatus::Warning,
            Some(&format!("DeepSeek answered {}", r.status())),
            None,
        ),
        Err(e) => item(
            "deepseek",
            label,
            HealthStatus::Warning,
            Some(&format!(
                "Couldn't reach DeepSeek to check: {}",
                e.without_url()
            )),
            None,
        ),
    };
}

fn obs(rt: &Runtime) -> Option<HealthItem> {
    if !rt.cfg().obs.enabled {
        return None;
    }

    let state = rt.obs.state();
    return Some(match state.status {
        ObsStatus::Connected => item(
            "obs",
            "OBS",
            HealthStatus::Ok,
            Some(&format!(
                "Connected{}",
                state
                    .scene
                    .map(|s| format!(", scene {s}"))
                    .unwrap_or_default()
            )),
            None,
        ),
        ObsStatus::Connecting => item(
            "obs",
            "OBS",
            HealthStatus::Warning,
            Some("Connecting…"),
            None,
        ),
        _ => item(
            "obs",
            "OBS",
            HealthStatus::Problem,
            Some(
                "Not connected. Is OBS open with its WebSocket server on, and the password set in Settings?",
            ),
            None,
        ),
    });
}

pub fn mic_item(state: &str) -> HealthItem {
    let label = "Microphone";
    return match state {
        "granted" => item(
            "microphone",
            label,
            HealthStatus::Ok,
            Some("Access granted"),
            None,
        ),
        "undetermined" => item(
            "microphone",
            label,
            HealthStatus::Warning,
            Some("macOS hasn't asked yet; the voice log needs access"),
            Some(HealthFix::RequestMicrophone),
        ),
        "restricted" => item(
            "microphone",
            label,
            HealthStatus::Problem,
            Some("Access is restricted on this Mac"),
            Some(HealthFix::OpenMicrophoneSettings),
        ),
        _ => item(
            "microphone",
            label,
            HealthStatus::Problem,
            Some("Access is denied. Turn it on for Kyoshi in System Settings"),
            Some(HealthFix::OpenMicrophoneSettings),
        ),
    };
}

pub fn speech_item(state: &str, locale: &str) -> HealthItem {
    let label = "Speech model";
    return match state {
        "installed" => item(
            "speech",
            label,
            HealthStatus::Ok,
            Some(&format!("{locale} is installed")),
            None,
        ),
        "not_installed" => item(
            "speech",
            label,
            HealthStatus::Warning,
            Some(&format!("The {locale} speech model isn't downloaded yet")),
            Some(HealthFix::PrepareSpeech),
        ),
        _ => item(
            "speech",
            label,
            HealthStatus::Problem,
            Some(&format!(
                "macOS doesn't offer speech recognition for {locale}; change the language in Settings"
            )),
            None,
        ),
    };
}

/// Runs the helper with one flag and returns the `permissions` line it prints.
async fn helper(
    path: &Path,
    flag: &str,
    locale: &str,
    timeout: Duration,
) -> Result<serde_json::Value, String> {
    let run = tokio::process::Command::new(path)
        .arg(flag)
        .arg("--locale")
        .arg(locale)
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(timeout, run)
        .await
        .map_err(|_| "timed out".to_string())?
        .map_err(|e| e.to_string())?;
    return String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|v| v["type"] == "permissions")
        .ok_or_else(|| "the helper gave no answer".to_string());
}

async fn voice_items(rt: &Runtime) -> Vec<HealthItem> {
    let cfg = rt.cfg();
    if !cfg.voice.enabled {
        return vec![item(
            "voice",
            "Voice log",
            HealthStatus::Ok,
            Some("Turned off in Settings"),
            None,
        )];
    }

    let Some(path) = crate::voice::helper_path(cfg.voice.helper_path.as_deref()) else {
        return vec![item(
            "helper",
            "Speech helper",
            HealthStatus::Problem,
            Some("kyoshi-stt wasn't found, so the voice log can't run"),
            None,
        )];
    };

    return match helper(&path, "--check", &cfg.voice.locale, HELPER_CHECK_TIMEOUT).await {
        Ok(v) => vec![
            mic_item(v["microphone"].as_str().unwrap_or("undetermined")),
            speech_item(
                v["speech"].as_str().unwrap_or("unsupported"),
                &cfg.voice.locale,
            ),
        ],
        Err(e) => vec![item(
            "helper",
            "Speech helper",
            HealthStatus::Problem,
            Some(&format!("Couldn't ask the helper: {e}")),
            None,
        )],
    };
}

/// Every check, concurrently, in the order they are shown.
pub async fn run_checks(rt: &Runtime) -> Vec<HealthItem> {
    let (streamer, bot, ds, voice) = tokio::join!(
        google(rt, AuthAccount::Streamer),
        google(rt, AuthAccount::Bot),
        deepseek(rt),
        voice_items(rt)
    );
    let mut items = vec![streamer, bot, ds];
    items.extend(obs(rt));
    items.extend(voice);
    return items;
}

async fn check_now(rt: &Runtime) {
    rt.health.set(|s| s.checking = true);
    let items = run_checks(rt).await;
    let now = crate::notices::now_ms();
    rt.health.set(|s| {
        s.items = items;
        s.checked_at_ms = Some(now);
        s.checking = false;
    });

    let (problems, warnings) = rt.health.get().counts();
    tracing::info!(problems, warnings, "health check finished");
}

pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let mut links = rt.links.subscribe();
        let mut every = tokio::time::interval(RECHECK);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = every.tick() => {}
                _ = rt.health.wake.notified() => {}
                _ = links.changed() => tokio::time::sleep(Duration::from_secs(1)).await,
            }

            check_now(&rt).await;
        }
    });
}

/// The helper-backed fixes: ask for microphone access, or download the speech model; then recheck.
pub fn fix(rt: &Runtime, flag: &'static str, timeout: Duration) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let cfg = rt.cfg();
        if let Some(path) = crate::voice::helper_path(cfg.voice.helper_path.as_deref()) {
            if let Err(e) = helper(&path, flag, &cfg.voice.locale, timeout).await {
                tracing::warn!("helper {flag}: {e}");
            }
        }

        rt.health.request();
    });
}

pub fn request_microphone(rt: &Runtime) {
    fix(rt, "--request-mic", HELPER_PREPARE_TIMEOUT);
}

pub fn prepare_speech(rt: &Runtime) {
    fix(rt, "--prepare", HELPER_PREPARE_TIMEOUT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;

    #[test]
    fn google_results_say_what_to_do() {
        let ok = google_item(AuthAccount::Streamer, Ok(()), Some("Kyoshi Dev"));
        assert_eq!(
            (ok.status, ok.detail.as_deref()),
            (HealthStatus::Ok, Some("Signed in as Kyoshi Dev"))
        );

        let never = google_item(AuthAccount::Streamer, Err(AuthError::NotSignedIn), None);
        assert_eq!(
            (never.status, never.fix),
            (
                HealthStatus::Problem,
                Some(HealthFix::SignIn {
                    account: AuthAccount::Streamer
                })
            )
        );
        let bot = google_item(AuthAccount::Bot, Err(AuthError::NotSignedIn), None);
        assert_eq!(bot.status, HealthStatus::Warning, "the bot is optional");

        let expired = google_item(
            AuthAccount::Bot,
            Err(AuthError::OAuth(
                r#"refresh failed: {"error":"invalid_grant"}"#.into(),
            )),
            None,
        );
        assert_eq!(expired.status, HealthStatus::Problem);
        assert!(expired.detail.unwrap().contains("7 days"));
        assert!(expired.fix.is_some());
    }

    #[test]
    fn microphone_and_speech_states_have_the_right_fixes() {
        assert_eq!(mic_item("granted").status, HealthStatus::Ok);
        assert_eq!(
            mic_item("undetermined").fix,
            Some(HealthFix::RequestMicrophone)
        );
        assert_eq!(
            (mic_item("denied").status, mic_item("denied").fix),
            (
                HealthStatus::Problem,
                Some(HealthFix::OpenMicrophoneSettings)
            )
        );
        assert_eq!(mic_item("restricted").status, HealthStatus::Problem);
        assert_eq!(speech_item("installed", "en-US").status, HealthStatus::Ok);
        assert_eq!(
            speech_item("not_installed", "en-US").fix,
            Some(HealthFix::PrepareSpeech)
        );
        let bad = speech_item("unsupported", "xx-YY");
        assert_eq!(bad.status, HealthStatus::Problem);
        assert!(bad.detail.unwrap().contains("xx-YY"));
    }

    #[tokio::test]
    async fn a_missing_key_or_client_id_is_reported_without_calling_out() {
        let mut config = Config::default();
        config.voice.enabled = false;
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        let items = run_checks(&rt).await;
        let by_id = |id: &str| {
            items
                .iter()
                .find(|i| i.id == id)
                .unwrap_or_else(|| panic!("no {id}"))
                .clone()
        };
        assert!(
            by_id("google-streamer")
                .detail
                .unwrap()
                .contains("client ID")
        );
        assert_eq!(by_id("deepseek").status, HealthStatus::Warning);
        assert_eq!(by_id("voice").status, HealthStatus::Ok);
        assert!(
            items.iter().all(|i| i.id != "obs"),
            "OBS isn't listed when it isn't used"
        );
    }

    #[tokio::test]
    async fn the_deepseek_key_is_checked_against_the_model_list() {
        use axum::{Router, http::StatusCode, routing::get};
        let app = Router::new().route(
            "/models",
            get(|headers: axum::http::HeaderMap| async move {
                if headers["authorization"] == "Bearer good" {
                    StatusCode::OK
                } else {
                    StatusCode::UNAUTHORIZED
                }
            }),
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let mut config = Config::default();
        config.summary.base_url = url;
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        rt.secrets.set(SECRET_DEEPSEEK, "bad").unwrap();
        assert_eq!(deepseek(&rt).await.status, HealthStatus::Problem);
        rt.secrets.set(SECRET_DEEPSEEK, "good").unwrap();
        assert_eq!(deepseek(&rt).await.status, HealthStatus::Ok);
    }

    #[tokio::test]
    async fn checks_run_on_request_and_publish_the_results() {
        let mut config = Config::default();
        config.voice.enabled = false;
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        let mut events = rt.bus.subscribe();
        spawn(&rt);
        let state = loop {
            let ev = tokio::time::timeout(Duration::from_secs(5), events.recv())
                .await
                .unwrap()
                .unwrap();
            if let Event::HealthChanged { state } = ev {
                if state.checked_at_ms.is_some() {
                    break state;
                }
            }
        };

        assert!(!state.checking && !state.items.is_empty());
        assert_eq!(rt.health.get(), state);
        assert!(
            state.counts().0 >= 1,
            "an unconfigured Google account is a problem"
        );
        rt.shutdown.cancel();
    }
}
