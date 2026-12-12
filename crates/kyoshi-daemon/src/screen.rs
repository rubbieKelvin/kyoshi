//! Periodic compressed screen capture and vision-model context extraction, scoped per session.

use crate::auth::{SECRET_DEEPSEEK, SECRET_VISION};
use crate::runtime::Runtime;
use kyoshi_core::{Event, ScreenSnapshotInfo, SessionId, SessionStatus};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_secs(5);
const VISION_TIMEOUT: Duration = Duration::from_secs(30);

const VISION_SYSTEM_PROMPT: &str = "You observe periodic screenshots of a solo developer's live coding stream. \
Summarize what is happening on screen so the stream's AI mascot co-host understands the context and vibe. \
Never output URLs, emails, passwords, API keys, or personal data visible on screen. \
Never use em-dashes or en-dashes. \
Reply with a single JSON object and nothing else: \
{\"activity\": \"3-6 word label of current activity\", \
\"vibe\": \"focused|debugging|building|chilling|brainstorming|testing|stuck|celebrating|browsing\", \
\"summary\": \"1-2 concise sentences describing what is visible on screen and what the streamer is working on\"}";

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct VisionContext {
    #[serde(default)]
    pub activity: String,
    #[serde(default)]
    pub vibe: String,
    #[serde(default)]
    pub summary: String,
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });

        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }

    return out;
}

pub fn parse_vision_json(raw: &str) -> Result<VisionContext, String> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .map(|s| s.trim_start())
        .and_then(|s| s.strip_suffix("```"))
        .map(str::trim)
        .unwrap_or(trimmed);
    return serde_json::from_str::<VisionContext>(stripped)
        .map_err(|e| format!("invalid vision JSON: {e}"));
}

#[cfg(target_os = "macos")]
fn parse_sips_dims(stdout: &str) -> Option<(u32, u32)> {
    let mut w = None;
    let mut h = None;
    for line in stdout.lines() {
        let line = line.trim();
        if let Some(val) = line.strip_prefix("pixelWidth:") {
            w = val.trim().parse::<u32>().ok();
        } else if let Some(val) = line.strip_prefix("pixelHeight:") {
            h = val.trim().parse::<u32>().ok();
        }
    }

    return w.zip(h);
}

#[cfg(target_os = "macos")]
async fn capture_and_compress(
    dest: &Path,
    max_width: u32,
    jpeg_quality: u8,
) -> Result<(u32, u32, u64), String> {
    use tokio::process::Command;

    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("creating screenshot dir: {e}"))?;
    }

    let tmp = dest.with_extension("raw.jpg");
    let cap = Command::new("screencapture")
        .args(["-x", "-C", "-t", "jpg"])
        .arg(&tmp)
        .output()
        .await
        .map_err(|e| format!("running screencapture: {e}"))?;
    if !cap.status.success() {
        let _ = tokio::fs::remove_file(&tmp).await;
        let err = String::from_utf8_lossy(&cap.stderr);
        return Err(format!("screencapture failed: {}", err.trim()));
    }

    let max_dim = max_width.clamp(320, 1920).to_string();
    let quality = jpeg_quality.clamp(20, 95).to_string();
    let sips = Command::new("sips")
        .args([
            "-Z",
            &max_dim,
            "-s",
            "format",
            "jpeg",
            "-s",
            "formatOptions",
            &quality,
        ])
        .arg(&tmp)
        .arg("--out")
        .arg(dest)
        .output()
        .await
        .map_err(|e| format!("running sips: {e}"))?;
    let _ = tokio::fs::remove_file(&tmp).await;
    if !sips.status.success() {
        let err = String::from_utf8_lossy(&sips.stderr);
        return Err(format!("sips failed: {}", err.trim()));
    }

    let info = Command::new("sips")
        .args(["-g", "pixelWidth", "-g", "pixelHeight"])
        .arg(dest)
        .output()
        .await
        .map_err(|e| format!("reading dimensions: {e}"))?;
    let (w, h) = parse_sips_dims(&String::from_utf8_lossy(&info.stdout))
        .unwrap_or((max_width, max_width * 9 / 16));
    let bytes = tokio::fs::metadata(dest)
        .await
        .map_err(|e| format!("stat screenshot: {e}"))?
        .len();
    return Ok((w, h, bytes));
}

#[cfg(not(target_os = "macos"))]
async fn capture_and_compress(
    _dest: &Path,
    _max_width: u32,
    _jpeg_quality: u8,
) -> Result<(u32, u32, u64), String> {
    return Err("screen capture is only supported on macOS".into());
}

fn is_local_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    return lower.contains("://127.0.0.1") || lower.contains("://localhost");
}

async fn analyze_image(
    http: &reqwest::Client,
    provider_url: &str,
    model: &str,
    api_key: Option<&str>,
    jpeg_bytes: &[u8],
) -> Result<VisionContext, String> {
    let base = provider_url.trim_end_matches('/');
    if base.is_empty() {
        return Err("screen.provider_url is empty".into());
    }

    if !is_local_url(base) && api_key.is_none_or(|k| k.trim().is_empty()) {
        return Err("no Vision API key is set".into());
    }

    let b64 = base64_encode(jpeg_bytes);
    let data_url = format!("data:image/jpeg;base64,{b64}");
    let body = serde_json::json!({
        "model": model,
        "messages": [
            { "role": "system", "content": VISION_SYSTEM_PROMPT },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": "Analyze this stream screenshot and return the JSON summary." },
                    { "type": "image_url", "image_url": { "url": data_url } }
                ]
            }
        ],
        "temperature": 0.3,
        "max_tokens": 180
    });

    let mut req = http
        .post(format!("{base}/chat/completions"))
        .timeout(VISION_TIMEOUT)
        .json(&body);
    if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
        req = req.bearer_auth(key);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("vision request failed: {e}"))?;
    let status = resp.status();
    let raw_body = resp
        .text()
        .await
        .map_err(|e| format!("reading vision response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "vision API {status}: {}",
            raw_body.chars().take(200).collect::<String>()
        ));
    }

    let val: serde_json::Value =
        serde_json::from_str(&raw_body).map_err(|e| format!("vision JSON envelope: {e}"))?;
    let content = val["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| "vision response missing message content".to_string())?;
    return parse_vision_json(content);
}

fn screenshots_dir(data_dir: &Path) -> PathBuf {
    return data_dir.join("screenshots");
}

pub async fn prune_except(
    rt: &Runtime,
    keep_a: SessionId,
    keep_b: Option<SessionId>,
) -> Result<(), String> {
    let pruned_db = rt
        .storage
        .prune_screen_snapshots_except(keep_a, keep_b)
        .await
        .map_err(|e| e.to_string())?;
    let root = screenshots_dir(&rt.config.data_dir);
    for id in pruned_db {
        let _ = tokio::fs::remove_dir_all(root.join(id.0.to_string())).await;
    }

    if let Ok(mut entries) = tokio::fs::read_dir(&root).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            if let Ok(name) = entry.file_name().into_string()
                && let Ok(id) = name.parse::<u64>()
            {
                let sid = SessionId(id);
                if sid != keep_a && Some(sid) != keep_b {
                    let _ = tokio::fs::remove_dir_all(entry.path()).await;
                }
            }
        }
    }

    return Ok(());
}

pub async fn capture_once(rt: &Runtime) -> Result<ScreenSnapshotInfo, String> {
    let session = rt.sessions.current().await.map_err(|e| e.to_string())?;
    let cfg = rt.cfg().screen.clone();
    let at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let file_name = format!("{at_ms}.jpg");
    let dest = screenshots_dir(&rt.config.data_dir)
        .join(session.id.0.to_string())
        .join(&file_name);

    let (width, height, bytes) =
        capture_and_compress(&dest, cfg.max_width, cfg.jpeg_quality).await?;
    let jpeg_bytes = tokio::fs::read(&dest)
        .await
        .map_err(|e| format!("reading compressed screenshot: {e}"))?;

    let vision_key = rt
        .secrets
        .get(SECRET_VISION)
        .ok()
        .flatten()
        .filter(|k| !k.trim().is_empty());
    let fallback_key = rt
        .secrets
        .get(SECRET_DEEPSEEK)
        .ok()
        .flatten()
        .filter(|k| !k.trim().is_empty());
    let api_key = vision_key.or(fallback_key);

    let http = reqwest::Client::new();
    let ctx = match analyze_image(
        &http,
        &cfg.provider_url,
        &cfg.model,
        api_key.as_deref(),
        &jpeg_bytes,
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("vision analysis failed (screenshot still logged): {e}");
            VisionContext {
                activity: "captured".into(),
                vibe: String::new(),
                summary: format!("Screenshot captured (vision unavailable: {e})"),
            }
        }
    };

    let snapshot = rt
        .storage
        .insert_screen_snapshot(
            session.id,
            at_ms,
            &file_name,
            width,
            height,
            bytes,
            &ctx.summary,
            &ctx.vibe,
            &ctx.activity,
        )
        .await
        .map_err(|e| e.to_string())?;
    rt.bus.publish(Event::ScreenContextUpdated {
        snapshot: snapshot.clone(),
    });

    return Ok(snapshot);
}

pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let mut tick = tokio::time::interval(POLL);
        let mut last_capture: Option<Instant> = None;
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tick.tick() => {}
            }

            let cfg = rt.cfg().screen.clone();
            if !cfg.enabled {
                continue;
            }

            if rt.mascot.brb_mode() && !cfg.capture_in_brb {
                continue;
            }

            let Ok(session) = rt.sessions.current().await else {
                continue;
            };

            if session.status != SessionStatus::Live {
                continue;
            }

            let interval = Duration::from_secs(cfg.interval_secs.max(30));
            if last_capture.is_some_and(|t| t.elapsed() < interval) {
                continue;
            }

            last_capture = Some(Instant::now());
            if let Err(e) = capture_once(&rt).await {
                tracing::warn!("periodic screen capture failed: {e}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_bytes_with_padding() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn parses_vision_json_with_or_without_code_fences() {
        let plain = r#"{"activity":"Debugging Rust daemon","vibe":"focused","summary":"Editing screen.rs in IDE."}"#;
        let parsed = parse_vision_json(plain).unwrap();
        assert_eq!(parsed.activity, "Debugging Rust daemon");
        assert_eq!(parsed.vibe, "focused");
        assert_eq!(parsed.summary, "Editing screen.rs in IDE.");

        let fenced = "```json\n{\"activity\":\"Testing\",\"vibe\":\"chilling\",\"summary\":\"Running cargo test.\"}\n```";
        let parsed2 = parse_vision_json(fenced).unwrap();
        assert_eq!(parsed2.vibe, "chilling");
    }
}
