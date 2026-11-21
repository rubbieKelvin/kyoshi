use crate::runtime::Runtime;
use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use kyoshi_core::{PROTOCOL_VERSION, ServerMessage};
use rust_embed::RustEmbed;
use std::net::Ipv4Addr;
use tokio::net::TcpListener;
use tokio::sync::broadcast::error::RecvError;

const SNAPSHOT_CHAT_LIMIT: u32 = 100;

#[derive(RustEmbed)]
#[folder = "../../overlay/dist"]
struct Overlays;

/// Binds loopback only; port 0 picks a free one.
pub async fn bind(port: u16) -> std::io::Result<TcpListener> {
    return TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await;
}

pub fn spawn(rt: &Runtime, listener: TcpListener) {
    let app = Router::new()
        .route("/ws", get(ws_handler))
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

/// `/overlay/<name>` maps to `<name>/index.html` in the Vite build output; `/` and `/overlay/` to its index.
async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_matches('/');
    let path = path.strip_prefix("overlay").unwrap_or(path).trim_matches('/');
    let candidates = [path.to_string(), format!("{path}/index.html").trim_start_matches('/').to_string()];
    for candidate in candidates {
        let candidate = if candidate.is_empty() { "index.html".to_string() } else { candidate };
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
    return match rt.storage.snapshot(SNAPSHOT_CHAT_LIMIT).await {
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
    if !send(&mut socket, &ServerMessage::Welcome { protocol_version: PROTOCOL_VERSION }).await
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
    use futures_util::StreamExt;
    use kyoshi_core::{Event, TaskId};
    use tokio_tungstenite::tungstenite::Message as WsMessage;

    async fn start() -> (Runtime, u16) {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let listener = bind(0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        spawn(&rt, listener);
        return (rt, port);
    }

    async fn next(ws: &mut (impl StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin)) -> ServerMessage {
        let msg = ws.next().await.unwrap().unwrap();
        return serde_json::from_str(msg.to_text().unwrap()).unwrap();
    }

    #[tokio::test]
    async fn ws_sends_welcome_snapshot_then_events() {
        let (rt, port) = start().await;
        rt.storage.add_task("write tests").await.unwrap();

        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/ws")).await.unwrap();
        assert_eq!(next(&mut ws).await, ServerMessage::Welcome { protocol_version: PROTOCOL_VERSION });
        let ServerMessage::Snapshot { snapshot } = next(&mut ws).await else {
            panic!("expected snapshot");
        };
        assert_eq!(snapshot.todo.tasks[0].title, "write tests");

        rt.bus.publish(Event::TaskDone { id: TaskId(1) });
        assert_eq!(next(&mut ws).await, ServerMessage::Event { event: Event::TaskDone { id: TaskId(1) } });

        rt.shutdown.cancel();
        rt.tasks.close();
        rt.tasks.wait().await;
    }

    #[tokio::test]
    async fn serves_embedded_pages_and_404s() {
        let (rt, port) = start().await;
        let http = reqwest::Client::new();
        for path in ["/", "/overlay", "/overlay/"] {
            let res = http.get(format!("http://127.0.0.1:{port}{path}")).send().await.unwrap();
            assert_eq!(res.status(), 200, "{path}");
            assert!(res.headers()["content-type"].to_str().unwrap().starts_with("text/html"));
        }
        let res = http.get(format!("http://127.0.0.1:{port}/nope")).send().await.unwrap();
        assert_eq!(res.status(), 404);
        rt.shutdown.cancel();
        rt.tasks.close();
        rt.tasks.wait().await;
    }
}
