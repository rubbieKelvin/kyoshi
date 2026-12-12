//! Runs the `kyoshi-stt` helper while a broadcast is live and the voice log isn't paused, restarts it
//! with backoff if it dies, and publishes its status. Transcribed segments go to `VoiceHandle::segments`.

use crate::bus::EventBus;
use crate::runtime::Runtime;
use kyoshi_core::{Event, VoiceState, VoiceStatus, YoutubeStatus};
use serde::Deserialize;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{broadcast, mpsc, watch};
use tokio::time::Instant;

const MAX_BACKOFF_SECS: u64 = 30;
/// A helper that listened this long before dying counts as healthy, so the backoff starts over.
const STEADY_SECS: u64 = 30;
const STOP_GRACE: Duration = Duration::from_secs(3);

/// One finished phrase from the microphone.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub at_ms: i64,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// What the helper prints, one JSON object per line.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum HelperEvent {
    Ready,
    Status {
        state: String,
    },
    Segment {
        at_ms: i64,
        start: f64,
        end: f64,
        text: String,
    },
    Partial {
        at_ms: i64,
        start: f64,
        end: f64,
        text: String,
    },
    Permissions {},
    Error {
        code: String,
        message: String,
        #[serde(default)]
        fatal: bool,
    },
}

/// The voice log's status and pause switch, shared with the rest of the daemon.
#[derive(Clone)]
pub struct VoiceHandle {
    state: Arc<Mutex<VoiceState>>,
    bus: EventBus,
    paused: Arc<AtomicBool>,
    wake: Arc<watch::Sender<u64>>,
    pub segments: broadcast::Sender<Segment>,
    pub partials: broadcast::Sender<Segment>,
}

impl VoiceHandle {
    pub fn new(bus: EventBus) -> Self {
        return Self {
            state: Arc::default(),
            bus,
            paused: Arc::default(),
            wake: Arc::new(watch::channel(0).0),
            segments: broadcast::channel(256).0,
            partials: broadcast::channel(256).0,
        };
    }

    pub fn get(&self) -> VoiceState {
        return self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }

    pub fn paused(&self) -> bool {
        return self.paused.load(Ordering::Relaxed);
    }

    /// Pauses or resumes; resuming also retries a helper that was waiting for a fix.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        self.wake.send_modify(|n| *n += 1);
    }

    pub fn toggle_paused(&self) {
        self.set_paused(!self.paused());
    }

    fn update(&self, f: impl FnOnce(&mut VoiceState)) {
        let changed = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let before = s.clone();
            f(&mut s);
            (*s != before).then(|| s.clone())
        };

        if let Some(state) = changed {
            self.bus.publish(Event::VoiceChanged { state });
        }
    }

    fn set(&self, status: VoiceStatus, detail: Option<String>) {
        self.update(|s| (s.status, s.detail) = (status, detail));
    }
}

/// Where the helper binary is: the configured path, `KYOSHI_STT`, next to the daemon, or the
/// development build under `kyoshi-stt/`. When built with `embed-stt`, falls back to extracting
/// the bundled binary.
pub fn helper_path(configured: Option<&str>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = configured.filter(|p| !p.trim().is_empty()) {
        candidates.push(p.into());
    }

    if let Some(p) = std::env::var_os("KYOSHI_STT") {
        candidates.push(p.into());
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("kyoshi-stt"));
            for up in dir.ancestors().take(4) {
                for profile in ["release", "debug"] {
                    candidates.push(
                        up.join("kyoshi-stt/.build")
                            .join(profile)
                            .join("kyoshi-stt"),
                    );
                }
            }
        }
    }

    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(found);
    }

    return extract_embedded_helper();
}

#[cfg(feature = "embed-stt")]
fn extract_embedded_helper() -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::OnceLock;

    const EMBEDDED_STT: &[u8] = include_bytes!("../../../kyoshi-stt/.build/release/kyoshi-stt");
    static EXTRACTED: OnceLock<Option<PathBuf>> = OnceLock::new();

    return EXTRACTED
        .get_or_init(|| {
            let base = std::env::temp_dir();
            let dest = base.join("kyoshi-stt");
            let tmp = base.join(format!("kyoshi-stt.tmp.{}", std::process::id()));
            if let Err(e) = std::fs::write(&tmp, EMBEDDED_STT) {
                tracing::warn!("writing embedded kyoshi-stt: {e}");
                let _ = std::fs::remove_file(&tmp);
                return None;
            }

            if let Err(e) = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)) {
                tracing::warn!("setting permissions on kyoshi-stt: {e}");
                let _ = std::fs::remove_file(&tmp);
                return None;
            }

            if let Err(e) = std::fs::rename(&tmp, &dest) {
                tracing::warn!("installing embedded kyoshi-stt to {}: {e}", dest.display());
                let _ = std::fs::remove_file(&tmp);
                return None;
            }

            return Some(dest);
        })
        .clone();
}

#[cfg(not(feature = "embed-stt"))]
fn extract_embedded_helper() -> Option<PathBuf> {
    return None;
}

pub fn wanted(rt: &Runtime) -> bool {
    return rt.cfg().voice.enabled
        && !rt.voice.paused()
        && rt.youtube.get().status == YoutubeStatus::Live;
}

/// The status to show while the helper isn't running.
fn resting(rt: &Runtime) -> VoiceStatus {
    if rt.voice.paused() {
        return VoiceStatus::Paused;
    }

    return VoiceStatus::Idle;
}

enum Line {
    Event(HelperEvent),
    Closed,
}

struct Running {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: mpsc::Receiver<Line>,
    locale: String,
    listening_since: Option<Instant>,
}

impl Running {
    async fn send(&mut self, cmd: &str) {
        if let Some(stdin) = self.stdin.as_mut() {
            let _ = stdin
                .write_all(format!("{{\"cmd\":\"{cmd}\"}}\n").as_bytes())
                .await;
        }
    }

    /// Asks the helper to stop, and kills it if it doesn't within a few seconds.
    async fn stop(mut self) {
        self.send("stop").await;
        self.stdin = None;
        if tokio::time::timeout(STOP_GRACE, self.child.wait())
            .await
            .is_err()
        {
            let _ = self.child.kill().await;
        }
    }
}

fn start_helper(path: &PathBuf, locale: &str) -> std::io::Result<Running> {
    let mut child = Command::new(path)
        .arg("--locale")
        .arg(locale)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdin = child.stdin.take();
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let (tx, rx) = mpsc::channel(64);

    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            tracing::debug!(target: "kyoshi_stt", "{line}");
        }
    });

    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            match serde_json::from_str::<HelperEvent>(&line) {
                Ok(e) => {
                    if tx.send(Line::Event(e)).await.is_err() {
                        return;
                    }
                }

                Err(e) => tracing::warn!("unreadable line from kyoshi-stt ({e}): {line}"),
            }
        }

        let _ = tx.send(Line::Closed).await;
    });

    return Ok(Running {
        child,
        stdin,
        lines: rx,
        locale: locale.to_string(),
        listening_since: None,
    });
}

pub fn spawn(rt: &Runtime) {
    rt.tasks.spawn(run(rt.clone()));
    rt.tasks.spawn(record(rt.clone()));
}

/// Saves every segment the helper produces, into the open session.
async fn record(rt: Runtime) {
    let mut segments = rt.voice.segments.subscribe();
    loop {
        let segment = tokio::select! {
            _ = rt.shutdown.cancelled() => return,
            s = segments.recv() => s,
        };

        match segment {
            Ok(seg) => {
                let saved = match rt.sessions.id().await {
                    Ok(session) => rt
                        .storage
                        .add_segment(session, seg.at_ms, seg.start, seg.end, &seg.text)
                        .await
                        .map(|_| ()),
                    Err(e) => Err(e),
                };

                if let Err(e) = saved {
                    tracing::error!("saving transcript segment: {e}");
                }
            }

            Err(broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!("transcript writer fell behind; {n} segments lost")
            }
            Err(broadcast::error::RecvError::Closed) => return,
        }
    }
}

async fn run(rt: Runtime) {
    let mut bus = rt.bus.subscribe();
    let mut settings = rt.settings.subscribe();
    let mut wake = rt.voice.wake.subscribe();
    let mut running: Option<Running> = None;
    let mut backoff = 1u64;
    let mut retry_at: Option<Instant> = None;
    // Set after a problem that retrying alone won't fix; cleared when the user changes something.
    let mut blocked = false;
    let mut was_wanted = false;

    loop {
        let want = wanted(&rt);
        if want && !was_wanted {
            blocked = false;
        }

        was_wanted = want;
        let cfg = rt.cfg();

        if !want
            || running
                .as_ref()
                .is_some_and(|r| r.locale != cfg.voice.locale)
        {
            if let Some(r) = running.take() {
                r.stop().await;
            }

            if !want {
                retry_at = None;
                backoff = 1;
                rt.voice.update(|s| {
                    s.status = resting(&rt);
                    s.detail = None;
                    s.restarts = 0;
                });
            }
        }

        let due = retry_at.is_none_or(|t| Instant::now() >= t);
        if want && running.is_none() && !blocked && due {
            retry_at = None;
            match helper_path(cfg.voice.helper_path.as_deref()) {
                None => {
                    blocked = true;
                    rt.voice.set(
                        VoiceStatus::Unavailable,
                        Some("kyoshi-stt was not found".into()),
                    );
                }

                Some(path) => match start_helper(&path, &cfg.voice.locale) {
                    Ok(r) => {
                        tracing::info!(path = %path.display(), locale = %cfg.voice.locale, "voice helper started");
                        rt.voice.set(VoiceStatus::Starting, None);
                        running = Some(r);
                    }

                    Err(e) => {
                        blocked = true;
                        rt.voice.set(
                            VoiceStatus::Unavailable,
                            Some(format!("could not start {}: {e}", path.display())),
                        );
                    }
                },
            }
        }

        let idle = running.is_none();
        let line = async {
            match running.as_mut() {
                Some(r) => r.lines.recv().await,
                None => std::future::pending().await,
            }
        };

        let retry = async {
            match retry_at {
                Some(t) if idle => tokio::time::sleep_until(t).await,
                _ => std::future::pending().await,
            }
        };

        tokio::select! {
            _ = rt.shutdown.cancelled() => {
                if let Some(r) = running.take() {
                    r.stop().await;
                }

                return;
            }

            r = bus.recv() => {
                if let Err(broadcast::error::RecvError::Closed) = r {
                    return;
                }
            }

            _ = settings.changed() => blocked = false,
            _ = wake.changed() => blocked = false,
            _ = retry => {}
            line = line => {
                let Some(r) = running.as_mut() else { continue };
                match line {
                    Some(Line::Event(event)) => {
                        let mut failure = None;
                        match event {
                            HelperEvent::Ready => r.send("start").await,
                            HelperEvent::Status { state } => match state.as_str() {
                                "preparing" => rt.voice.set(VoiceStatus::Starting, None),
                                "listening" => {
                                    r.listening_since = Some(Instant::now());
                                    rt.voice.set(VoiceStatus::Listening, None);
                                }

                                _ => {}
                            },
                            HelperEvent::Segment { at_ms, start, end, text } => {
                                let _ = rt.voice.segments.send(Segment { at_ms, start, end, text });
                            }

                            HelperEvent::Partial { at_ms, start, end, text } => {
                                let _ = rt.voice.partials.send(Segment { at_ms, start, end, text });
                            }

                            HelperEvent::Permissions {} => {}
                            HelperEvent::Error { code, message, fatal } => {
                                tracing::warn!(%code, "voice helper: {message}");
                                let listening = rt.voice.get().status == VoiceStatus::Listening;
                                if code == "mic_denied" {
                                    failure = Some((VoiceStatus::NeedsPermission, message, true));
                                } else if fatal {
                                    failure = Some((VoiceStatus::Failed, message, true));
                                } else if !listening {
                                    failure = Some((VoiceStatus::Restarting, message, false));
                                }
                            }
                        }

                        if let Some((status, detail, hold)) = failure {
                            if let Some(r) = running.take() {
                                r.stop().await;
                            }

                            rt.voice.set(status, Some(detail));
                            if hold {
                                blocked = true;
                            } else {
                                retry_at = Some(Instant::now() + Duration::from_secs(backoff));
                                backoff = (backoff * 2).min(MAX_BACKOFF_SECS);
                            }
                        }
                    }

                    Some(Line::Closed) | None => {
                        let mut r = running.take().expect("checked above");
                        let code = r.child.wait().await.ok().and_then(|s| s.code());
                        if r.listening_since.is_some_and(|t| t.elapsed() >= Duration::from_secs(STEADY_SECS)) {
                            backoff = 1;
                            rt.voice.update(|s| s.restarts = 0);
                        }

                        tracing::warn!(?code, "voice helper exited; restarting in {backoff}s");
                        rt.voice.update(|s| {
                            s.status = VoiceStatus::Restarting;
                            s.detail = Some(format!("the helper stopped ({})", code.map_or("killed".to_string(), |c| format!("exit {c}"))));
                            s.restarts += 1;
                        });

                        retry_at = Some(Instant::now() + Duration::from_secs(backoff));
                        backoff = (backoff * 2).min(MAX_BACKOFF_SECS);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, VoiceConfig};
    use crate::storage::Storage;
    use std::os::unix::fs::PermissionsExt;

    /// A stand-in helper: speaks the protocol, and behaves as `mode` says.
    fn fake_helper(dir: &std::path::Path, mode: &str) -> PathBuf {
        let path = dir.join("kyoshi-stt");
        let script = format!(
            r#"#!/bin/bash
echo "$$ $@" >> "{dir}/starts"
echo '{{"type":"ready","locale":"en-US","version":1}}'
mode="{mode}"
if [ "$mode" = crash ]; then exit 3; fi
while read -r line; do
  case "$line" in
    *start*)
      if [ "$mode" = denied ]; then
        echo '{{"type":"error","code":"mic_denied","message":"microphone access is denied","fatal":false}}'
      else
        echo '{{"type":"status","state":"listening","at_ms":1}}'
        echo '{{"type":"partial","at_ms":4,"start":0.0,"end":0.8,"text":"hello"}}'
        echo '{{"type":"segment","at_ms":5,"start":0.0,"end":1.5,"text":"hello world"}}'
      fi;;
    *stop*) echo '{{"type":"status","state":"stopped"}}'; exit 0;;
  esac
done
"#,
            dir = dir.display(),
            mode = mode
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        return path;
    }

    async fn rt_with_helper(path: &std::path::Path) -> Runtime {
        let config = Config {
            voice: VoiceConfig {
                helper_path: Some(path.display().to_string()),
                ..VoiceConfig::default()
            },
            ..Config::default()
        };

        return Runtime::new(config, Storage::open_memory().await.unwrap());
    }

    async fn wait_for(rt: &Runtime, status: VoiceStatus) -> bool {
        for _ in 0..200 {
            if rt.voice.get().status == status {
                return true;
            }

            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        return false;
    }

    fn starts(dir: &std::path::Path) -> usize {
        return std::fs::read_to_string(dir.join("starts")).map_or(0, |s| s.lines().count());
    }

    #[tokio::test]
    async fn listens_only_while_live_and_not_paused() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_helper(dir.path(), "ok");
        let rt = rt_with_helper(&path).await;
        let mut segments = rt.voice.segments.subscribe();
        let mut partials = rt.voice.partials.subscribe();
        spawn(&rt);

        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            starts(dir.path()),
            0,
            "not started while no broadcast is live"
        );
        assert_eq!(rt.voice.get().status, VoiceStatus::Idle);

        rt.youtube.set_status(YoutubeStatus::Live, None);
        assert!(wait_for(&rt, VoiceStatus::Listening).await);
        let partial = tokio::time::timeout(Duration::from_secs(2), partials.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!((partial.text.as_str(), partial.at_ms), ("hello", 4));
        let seg = tokio::time::timeout(Duration::from_secs(2), segments.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!((seg.text.as_str(), seg.at_ms), ("hello world", 5));

        rt.voice.set_paused(true);
        assert!(wait_for(&rt, VoiceStatus::Paused).await);
        rt.voice.set_paused(false);
        assert!(wait_for(&rt, VoiceStatus::Listening).await);
        let mut saved = Vec::new();
        for _ in 0..100 {
            saved = rt
                .storage
                .search_transcript("hello", None, 10)
                .await
                .unwrap();
            if saved.len() >= 2 {
                break;
            }

            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        let session = rt.sessions.id().await.unwrap();
        assert!(
            saved.iter().all(|s| s.session == session),
            "every phrase is filed under the open session"
        );
        assert_eq!(
            starts(dir.path()),
            2,
            "pausing stops the helper; resuming starts a new one"
        );

        rt.youtube.set_status(YoutubeStatus::Ended, None);
        assert!(wait_for(&rt, VoiceStatus::Idle).await);
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn a_crashing_helper_is_restarted_with_backoff() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_helper(dir.path(), "crash");
        let rt = rt_with_helper(&path).await;
        rt.youtube.set_status(YoutubeStatus::Live, None);
        spawn(&rt);

        assert!(wait_for(&rt, VoiceStatus::Restarting).await);
        // Backoff 1s then 2s: a third start needs about 3s.
        for _ in 0..200 {
            if starts(dir.path()) >= 3 {
                break;
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        assert!(starts(dir.path()) >= 3, "{} starts", starts(dir.path()));
        assert!(rt.voice.get().restarts >= 2);
        assert!(rt.voice.get().detail.unwrap().contains("exit 3"));
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn a_refused_microphone_waits_for_the_user_instead_of_retrying() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_helper(dir.path(), "denied");
        let rt = rt_with_helper(&path).await;
        rt.youtube.set_status(YoutubeStatus::Live, None);
        spawn(&rt);

        assert!(wait_for(&rt, VoiceStatus::NeedsPermission).await);
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert_eq!(
            starts(dir.path()),
            1,
            "no retry loop while the permission is missing"
        );

        rt.voice.set_paused(false);
        for _ in 0..100 {
            if starts(dir.path()) == 2 {
                break;
            }

            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        assert_eq!(starts(dir.path()), 2, "resuming tries again");
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn a_missing_helper_is_reported_not_retried() {
        let rt = rt_with_helper(std::path::Path::new("/nonexistent/kyoshi-stt")).await;
        rt.youtube.set_status(YoutubeStatus::Live, None);
        spawn(&rt);
        // The configured path is skipped, and none of the fallbacks exist in a test run.
        if helper_path(Some("/nonexistent/kyoshi-stt")).is_none() {
            assert!(wait_for(&rt, VoiceStatus::Unavailable).await);
        }

        rt.shutdown.cancel();
    }

    /// Needs the built helper and microphone access: `cargo test -p kyoshi-daemon real_helper -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn real_helper_starts_listens_and_stops() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        assert!(helper_path(None).is_some(), "build kyoshi-stt first");
        rt.youtube.set_status(YoutubeStatus::Live, None);
        spawn(&rt);
        assert!(
            wait_for(&rt, VoiceStatus::Listening).await,
            "{:?}",
            rt.voice.get()
        );
        rt.voice.set_paused(true);
        assert!(wait_for(&rt, VoiceStatus::Paused).await);
        rt.voice.set_paused(false);
        assert!(wait_for(&rt, VoiceStatus::Listening).await);
        rt.shutdown.cancel();
    }
}
