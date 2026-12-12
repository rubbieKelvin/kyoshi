//! Milestone 0.3 spike: read live chat over gRPC `streamList`.
//! Needs a prior `oauth_spike login`. Run:
//! KYOSHI_CLIENT_ID=... KYOSHI_CLIENT_SECRET=... cargo run -p kyoshi-daemon --example stream_spike [live_chat_id]
use serde::Deserialize;
use std::collections::HashSet;
use std::time::Duration;
use tonic::transport::{Channel, ClientTlsConfig};
use tonic::{Code, Request};

pub mod pb {
    tonic::include_proto!("youtube.api.v3");
}

use pb::LiveChatMessageListRequest;
use pb::v3_data_live_chat_message_service_client::V3DataLiveChatMessageServiceClient;

#[derive(Deserialize)]
struct Saved {
    refresh_token: String,
}

#[derive(Deserialize)]
struct Refreshed {
    access_token: String,
}

fn env(key: &str) -> String {
    return std::env::var(key).unwrap_or_else(|_| panic!("set {key}"));
}

async fn access_token(http: &reqwest::Client) -> String {
    let saved: Saved = serde_json::from_str(
        &std::fs::read_to_string(".spike/tokens.json").expect("run oauth_spike login first"),
    )
    .unwrap();
    let res: Refreshed = http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", env("KYOSHI_CLIENT_ID")),
            ("client_secret", env("KYOSHI_CLIENT_SECRET")),
            ("refresh_token", saved.refresh_token),
            ("grant_type", "refresh_token".into()),
        ])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .expect("token refresh failed");
    return res.access_token;
}

async fn active_chat_id(http: &reqwest::Client, token: &str) -> String {
    let v: serde_json::Value = http
        .get("https://www.googleapis.com/youtube/v3/liveBroadcasts?part=snippet&broadcastStatus=active&broadcastType=all")
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    return v["items"][0]["snippet"]["liveChatId"]
        .as_str()
        .unwrap_or_else(|| panic!("no active broadcast with chat: {v}"))
        .to_string();
}

#[tokio::main]
async fn main() {
    let http = reqwest::Client::new();
    let mut token = access_token(&http).await;
    let chat_id = match std::env::args().nth(1) {
        Some(id) => id,
        None => active_chat_id(&http, &token).await,
    };

    println!("live chat id: {chat_id}");

    let channel = Channel::from_static("https://youtube.googleapis.com")
        .tls_config(ClientTlsConfig::new().with_native_roots())
        .unwrap()
        .connect_timeout(Duration::from_secs(10))
        .tcp_keepalive(Some(Duration::from_secs(30)))
        .connect_lazy();
    let mut client = V3DataLiveChatMessageServiceClient::new(channel);

    let mut seen: HashSet<String> = HashSet::new();
    let mut page_token: Option<String> = None;
    let (mut total, mut dups) = (0usize, 0usize);
    let mut backoff = 1u64;

    loop {
        let mut req = Request::new(LiveChatMessageListRequest {
            live_chat_id: Some(chat_id.clone()),
            part: vec!["id".into(), "snippet".into(), "authorDetails".into()],
            page_token: page_token.clone(),
            ..Default::default()
        });

        req.metadata_mut()
            .insert("authorization", format!("Bearer {token}").parse().unwrap());
        println!(
            "connecting (page_token={})",
            page_token.as_deref().unwrap_or("none")
        );

        match client.stream_list(req).await {
            Ok(res) => {
                let mut stream = res.into_inner();
                loop {
                    match stream.message().await {
                        Ok(Some(msg)) => {
                            backoff = 1;
                            if let Some(t) = msg.next_page_token.clone() {
                                page_token = Some(t);
                            }

                            if let Some(off) = &msg.offline_at {
                                println!("stream offline_at {off}");
                            }

                            for item in msg.items {
                                let id = item.id.clone().unwrap_or_default();
                                if !seen.insert(id.clone()) {
                                    dups += 1;
                                    println!("DUPLICATE {id}");
                                    continue;
                                }

                                total += 1;
                                let snip = item.snippet.unwrap_or_default();
                                let who = item
                                    .author_details
                                    .and_then(|a| a.display_name)
                                    .unwrap_or_default();
                                println!(
                                    "[{total}] type={:?} {who}: {}",
                                    snip.r#type,
                                    snip.display_message.unwrap_or_default()
                                );
                                if snip.r#type == Some(pb::live_chat_message_snippet::type_wrapper::Type::ChatEndedEvent as i32) {
                                    println!("chat ended event; total={total} dups={dups}");
                                    return;
                                }
                            }
                        }

                        Ok(None) => {
                            println!("server closed stream");
                            break;
                        }

                        Err(s) => {
                            println!("stream error: code={:?} message={}", s.code(), s.message());
                            if matches!(
                                s.code(),
                                Code::NotFound | Code::PermissionDenied | Code::FailedPrecondition
                            ) {
                                println!("non-retryable; total={total} dups={dups}");
                                return;
                            }

                            break;
                        }
                    }
                }
            }

            Err(s) => {
                println!("connect error: code={:?} message={}", s.code(), s.message());
                if matches!(
                    s.code(),
                    Code::NotFound | Code::PermissionDenied | Code::FailedPrecondition
                ) {
                    println!("non-retryable");
                    return;
                }

                if s.code() == Code::Unauthenticated {
                    token = access_token(&http).await;
                }
            }
        }

        println!("reconnecting in {backoff}s (total={total} dups={dups})");
        tokio::time::sleep(Duration::from_secs(backoff)).await;
        backoff = (backoff * 2).min(30);
    }
}
