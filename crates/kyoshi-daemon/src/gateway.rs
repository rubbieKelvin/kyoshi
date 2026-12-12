use crate::runtime::Runtime;
use crate::{dispatch, queries};
use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use kyoshi_core::{ClientMessage, Command, PROTOCOL_VERSION, ServerMessage};
use rust_embed::RustEmbed;
use serde::Deserialize;
use std::net::Ipv4Addr;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::TcpListener;
use tokio::sync::broadcast::error::RecvError;

const MAX_MEDIA_BYTES: usize = 100 * 1024 * 1024;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct Overlays;

/// Binds loopback only; port 0 picks a free one.
pub async fn bind(port: u16) -> std::io::Result<TcpListener> {
    return TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await;
}

pub fn spawn(rt: &Runtime, listener: TcpListener) {
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .route(
            "/media/brb",
            post(upload_brb_media).layer(DefaultBodyLimit::max(MAX_MEDIA_BYTES)),
        )
        .route(
            "/media/screenshots/{session_id}/{name}",
            get(serve_screenshot),
        )
        .route("/media/{name}", get(serve_media))
        .fallback(static_handler)
        .with_state(rt.clone());
    let shutdown = rt.shutdown.clone();
    if let Ok(addr) = listener.local_addr() {
        tracing::info!(%addr, "overlay gateway listening");
    }

    rt.tasks.spawn(async move {
        let served = axum::serve(listener, app)
            .with_graceful_shutdown(async move { shutdown.cancelled().await })
            .await;
        if let Err(e) = served {
            tracing::error!("overlay gateway stopped: {e}");
        }
    });
}

const SPA_ROUTES: [&str; 8] = [
    "",
    "chat",
    "tools",
    "hud",
    "sessions",
    "commands",
    "settings",
    "diagnostics",
];

/// `/overlay/<name>` maps to `<name>/index.html` in the Vite build output; `/` and dashboard SPA
/// routes serve `index.html`.
async fn static_handler(uri: Uri) -> Response {
    let raw_path = uri.path().trim_matches('/');
    if !raw_path.starts_with("overlay") && SPA_ROUTES.contains(&raw_path) {
        if let Some(file) = Overlays::get("index.html") {
            return (
                [
                    (header::CONTENT_TYPE, file.metadata.mimetype().to_string()),
                    (header::CACHE_CONTROL, "no-cache".to_string()),
                ],
                file.data.into_owned(),
            )
                .into_response();
        }
    }

    let path = raw_path
        .strip_prefix("overlay")
        .unwrap_or(raw_path)
        .trim_matches('/');
    let candidates = [
        path.to_string(),
        format!("{path}/index.html")
            .trim_start_matches('/')
            .to_string(),
    ];
    for candidate in candidates {
        let candidate = if candidate.is_empty() {
            "index.html".to_string()
        } else {
            candidate
        };
        if let Some(file) = Overlays::get(&candidate) {
            return (
                [
                    (header::CONTENT_TYPE, file.metadata.mimetype().to_string()),
                    (header::CACHE_CONTROL, "no-cache".to_string()),
                ],
                file.data.into_owned(),
            )
                .into_response();
        }
    }

    return StatusCode::NOT_FOUND.into_response();
}

#[derive(Deserialize)]
struct UploadQuery {
    name: Option<String>,
}

fn media_ext(content_type: Option<&str>, name: Option<&str>) -> Option<&'static str> {
    if let Some(ct) = content_type.map(|s| {
        s.split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
    }) {
        match ct.as_str() {
            "image/png" => return Some("png"),
            "image/jpeg" | "image/jpg" => return Some("jpg"),
            "image/gif" => return Some("gif"),
            "image/webp" => return Some("webp"),
            "image/svg+xml" => return Some("svg"),
            "image/avif" => return Some("avif"),
            "video/mp4" => return Some("mp4"),
            "video/webm" => return Some("webm"),
            "video/quicktime" => return Some("mov"),
            "video/ogg" => return Some("ogv"),
            _ => {}
        }
    }

    let ext = name
        .and_then(|n| n.rsplit('.').next())
        .map(|e| e.trim().to_ascii_lowercase());
    return match ext.as_deref() {
        Some("png") => Some("png"),
        Some("jpg") | Some("jpeg") => Some("jpg"),
        Some("gif") => Some("gif"),
        Some("webp") => Some("webp"),
        Some("svg") => Some("svg"),
        Some("avif") => Some("avif"),
        Some("mp4") => Some("mp4"),
        Some("webm") => Some("webm"),
        Some("mov") => Some("mov"),
        Some("ogv") | Some("ogg") => Some("ogv"),
        _ => None,
    };
}

fn media_mime(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().map(|e| e.to_ascii_lowercase());
    return match ext.as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("avif") => "image/avif",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("ogv") | Some("ogg") => "video/ogg",
        _ => "application/octet-stream",
    };
}

async fn upload_brb_media(
    State(rt): State<Runtime>,
    Query(query): Query<UploadQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if body.is_empty() {
        return (StatusCode::BAD_REQUEST, "empty file").into_response();
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    let Some(ext) = media_ext(content_type, query.name.as_deref()) else {
        return (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported image or video format",
        )
            .into_response();
    };

    let media_dir = rt.config.data_dir.join("media");
    if let Err(e) = tokio::fs::create_dir_all(&media_dir).await {
        tracing::error!("creating media dir: {e}");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    if let Ok(mut entries) = tokio::fs::read_dir(&media_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            if entry.file_name().to_string_lossy().starts_with("brb-") {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let filename = format!("brb-{ts}.{ext}");
    let path = media_dir.join(&filename);
    if let Err(e) = tokio::fs::write(&path, &body).await {
        tracing::error!("writing media file: {e}");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    let url = format!("/media/{filename}");
    return (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        serde_json::json!({ "url": url }).to_string(),
    )
        .into_response();
}

fn parse_byte_range(range_header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }

    let spec = range_header
        .strip_prefix("bytes=")?
        .split(',')
        .next()?
        .trim();
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }

        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }

    let start: u64 = start_s.parse().ok()?;
    if start >= total {
        return None;
    }

    let end = if end_s.is_empty() {
        total - 1
    } else {
        end_s.parse::<u64>().ok()?.min(total - 1)
    };

    return (start <= end).then_some((start, end));
}

async fn serve_screenshot(
    State(rt): State<Runtime>,
    Path((session_id, name)): Path<(u64, String)>,
) -> Response {
    let valid_name = !name.is_empty()
        && name.len() <= 128
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if !valid_name {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let path = rt
        .config
        .data_dir
        .join("screenshots")
        .join(session_id.to_string())
        .join(&name);
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

    return (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, media_mime(&name)),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        bytes,
    )
        .into_response();
}

async fn serve_media(
    State(rt): State<Runtime>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Response {
    let valid_name = !name.is_empty()
        && name.len() <= 128
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if !valid_name {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let path = rt.config.data_dir.join("media").join(&name);
    let Ok(mut file) = tokio::fs::File::open(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let Ok(meta) = file.metadata().await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    let total = meta.len();
    let mime = media_mime(&name);

    if let Some(range_val) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        let Some((start, end)) = parse_byte_range(range_val, total) else {
            return (
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{total}"))],
            )
                .into_response();
        };

        let len = (end - start + 1) as usize;
        if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }

        let mut buf = vec![0u8; len];
        if file.read_exact(&mut buf).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }

        return (
            StatusCode::PARTIAL_CONTENT,
            [
                (header::CONTENT_TYPE, mime.to_string()),
                (header::ACCEPT_RANGES, "bytes".to_string()),
                (
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{end}/{total}"),
                ),
                (header::CONTENT_LENGTH, len.to_string()),
            ],
            buf,
        )
            .into_response();
    }

    let mut buf = Vec::with_capacity(total as usize);
    if file.read_to_end(&mut buf).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    return (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (header::ACCEPT_RANGES, "bytes".to_string()),
            (header::CONTENT_LENGTH, total.to_string()),
            (
                header::CACHE_CONTROL,
                "public, max-age=31536000, immutable".to_string(),
            ),
        ],
        buf,
    )
        .into_response();
}

async fn ws_handler(ws: WebSocketUpgrade, State(rt): State<Runtime>) -> Response {
    return ws.on_upgrade(move |socket| client(socket, rt));
}

async fn send(socket: &mut WebSocket, msg: &ServerMessage) -> bool {
    let Ok(json) = serde_json::to_string(msg) else {
        return false;
    };

    return socket.send(Message::Text(json.into())).await.is_ok();
}

async fn send_snapshot(socket: &mut WebSocket, rt: &Runtime) -> bool {
    return match rt.snapshot().await {
        Ok(snapshot) => send(socket, &ServerMessage::Snapshot { snapshot }).await,
        Err(e) => {
            tracing::error!("building snapshot: {e}");
            false
        }
    };
}

/// Subscribes before taking the snapshot, so nothing published in between is lost.
/// An event may therefore also be reflected in the snapshot; clients must apply events idempotently.
async fn client(mut socket: WebSocket, rt: Runtime) {
    let mut events = rt.bus.subscribe();
    if !send(
        &mut socket,
        &ServerMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await
        || !send_snapshot(&mut socket, &rt).await
    {
        return;
    }

    loop {
        tokio::select! {
            _ = rt.shutdown.cancelled() => {
                let _ = socket.send(Message::Close(None)).await;
                return;
            }

            event = events.recv() => match event {
                Ok(event) => {
                    if !send(&mut socket, &ServerMessage::Event { event }).await {
                        return;
                    }
                }

                Err(RecvError::Lagged(n)) => {
                    tracing::warn!(skipped = n, "overlay client lagged; resending snapshot");
                    if !send_snapshot(&mut socket, &rt).await {
                        return;
                    }
                }

                Err(RecvError::Closed) => return,
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                Some(Ok(Message::Text(text))) => {
                    match serde_json::from_str::<ClientMessage>(&text) {
                        Ok(ClientMessage::Request { id, command }) => {
                            if command == Command::GetSnapshot && !send_snapshot(&mut socket, &rt).await {
                                return;
                            }

                            let result = dispatch::execute(&rt, command).await;
                            if !send(&mut socket, &ServerMessage::Response { id, result }).await {
                                return;
                            }
                        }

                        Ok(ClientMessage::Query { id, query }) => {
                            let result = queries::run(&rt, query).await;
                            if !send(&mut socket, &ServerMessage::QueryResult { id, result }).await {
                                return;
                            }
                        }

                        Ok(ClientMessage::Hello { .. }) => {}
                        Err(e) => {
                            tracing::warn!("bad ws message: {e}");
                        }
                    }
                }

                Some(Ok(_)) => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;
    use futures_util::{SinkExt, StreamExt};
    use kyoshi_core::{Event, LogQuery, LogResult, TaskId};
    use tokio_tungstenite::tungstenite::Message as WsMessage;

    async fn start() -> (Runtime, u16) {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let listener = bind(0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        spawn(&rt, listener);
        return (rt, port);
    }

    async fn next(
        ws: &mut (
                 impl StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin
             ),
    ) -> ServerMessage {
        let msg = ws.next().await.unwrap().unwrap();
        return serde_json::from_str(msg.to_text().unwrap()).unwrap();
    }

    #[tokio::test]
    async fn ws_sends_welcome_snapshot_then_events() {
        let (rt, port) = start().await;
        rt.storage
            .add_task(rt.sessions.id().await.unwrap(), "write tests")
            .await
            .unwrap();

        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/ws"))
            .await
            .unwrap();
        assert_eq!(
            next(&mut ws).await,
            ServerMessage::Welcome {
                protocol_version: PROTOCOL_VERSION
            }
        );
        let ServerMessage::Snapshot { snapshot } = next(&mut ws).await else {
            panic!("expected snapshot");
        };

        assert_eq!(snapshot.session.todo.tasks[0].title, "write tests");

        rt.bus.publish(Event::TaskDone { id: TaskId(1) });
        assert_eq!(
            next(&mut ws).await,
            ServerMessage::Event {
                event: Event::TaskDone { id: TaskId(1) }
            }
        );

        rt.shutdown.cancel();
        rt.tasks.close();
        rt.tasks.wait().await;
    }

    #[tokio::test]
    async fn ws_handles_requests_and_queries() {
        let (rt, port) = start().await;
        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/ws"))
            .await
            .unwrap();
        let _welcome = next(&mut ws).await;
        let _snapshot = next(&mut ws).await;

        let req = serde_json::to_string(&ClientMessage::Request {
            id: 1,
            command: Command::AddTask {
                title: "from ws".into(),
            },
        })
        .unwrap();
        ws.send(WsMessage::Text(req.into())).await.unwrap();

        let mut got_response = false;
        for _ in 0..4 {
            match next(&mut ws).await {
                ServerMessage::Response {
                    id: 1,
                    result: Ok(()),
                } => {
                    got_response = true;
                    break;
                }

                ServerMessage::Event { .. } => continue,
                other => panic!("unexpected message: {other:?}"),
            }
        }

        assert!(got_response);

        let query = serde_json::to_string(&ClientMessage::Query {
            id: 2,
            query: LogQuery::Sessions,
        })
        .unwrap();
        ws.send(WsMessage::Text(query.into())).await.unwrap();
        let mut got_query = false;
        for _ in 0..4 {
            match next(&mut ws).await {
                ServerMessage::QueryResult {
                    id: 2,
                    result: Ok(LogResult::Sessions { sessions }),
                } => {
                    assert!(!sessions.is_empty());
                    got_query = true;
                    break;
                }

                ServerMessage::Event { .. } => continue,
                other => panic!("unexpected message: {other:?}"),
            }
        }

        assert!(got_query);

        rt.shutdown.cancel();
        rt.tasks.close();
        rt.tasks.wait().await;
    }

    #[tokio::test]
    async fn serves_embedded_pages_and_404s() {
        let (rt, port) = start().await;
        let http = reqwest::Client::new();
        for path in ["/", "/chat", "/tools", "/settings", "/overlay", "/overlay/"] {
            let res = http
                .get(format!("http://127.0.0.1:{port}{path}"))
                .send()
                .await
                .unwrap();
            assert_eq!(res.status(), 200, "{path}");
            assert!(
                res.headers()["content-type"]
                    .to_str()
                    .unwrap()
                    .starts_with("text/html")
            );
        }

        let res = http
            .get(format!("http://127.0.0.1:{port}/nope"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 404);
        rt.shutdown.cancel();
        rt.tasks.close();
        rt.tasks.wait().await;
    }

    #[tokio::test]
    async fn uploads_and_serves_brb_media_with_range_support() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.data_dir = dir.path().to_path_buf();
        let rt = Runtime::new(cfg, Storage::open_memory().await.unwrap());
        let listener = bind(0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        spawn(&rt, listener);

        let http = reqwest::Client::new();
        let payload = b"0123456789abcdef".to_vec();
        let up = http
            .post(format!("http://127.0.0.1:{port}/media/brb?name=bg.mp4"))
            .header("content-type", "video/mp4")
            .body(payload.clone())
            .send()
            .await
            .unwrap();
        assert_eq!(up.status(), 200);
        let body: serde_json::Value = up.json().await.unwrap();
        let url = body["url"].as_str().unwrap();
        assert!(url.starts_with("/media/brb-") && url.ends_with(".mp4"));

        let full = http
            .get(format!("http://127.0.0.1:{port}{url}"))
            .send()
            .await
            .unwrap();
        assert_eq!(full.status(), 200);
        assert_eq!(full.headers()["content-type"], "video/mp4");
        assert_eq!(full.bytes().await.unwrap().as_ref(), payload.as_slice());

        let partial = http
            .get(format!("http://127.0.0.1:{port}{url}"))
            .header("range", "bytes=4-7")
            .send()
            .await
            .unwrap();
        assert_eq!(partial.status(), 206);
        assert_eq!(partial.headers()["content-range"], "bytes 4-7/16");
        assert_eq!(partial.bytes().await.unwrap().as_ref(), b"4567");

        let bad = http
            .get(format!("http://127.0.0.1:{port}/media/..%2Fsecret"))
            .send()
            .await
            .unwrap();
        assert_eq!(bad.status(), 400);

        rt.shutdown.cancel();
        rt.tasks.close();
        rt.tasks.wait().await;
    }
}
