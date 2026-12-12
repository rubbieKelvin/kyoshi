use super::{ChatIngest, IngestError};
use crate::auth::TokenSource;
use crate::quota::{COST_LIST, COST_STREAM_LIST, Quota};
use crate::runtime::{Broadcast, LiveChat, YoutubeHandle};
use kyoshi_core::{Author, Badges, ChatMessage, MessageKind, Platform, YoutubeStatus};
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tonic::transport::{Channel, ClientTlsConfig};
use tonic::{Code, Request};

#[allow(dead_code)]
pub mod pb {
    tonic::include_proto!("youtube.api.v3");
}

use pb::live_chat_message_snippet::DisplayedContent;
use pb::live_chat_message_snippet::type_wrapper::Type;
use pb::v3_data_live_chat_message_service_client::V3DataLiveChatMessageServiceClient;
use pb::{LiveChatMessage, LiveChatMessageListRequest};

const ENDPOINT: &str = "https://youtube.googleapis.com";
const MAX_BACKOFF_SECS: u64 = 30;
/// Reconnect gaps when the day's quota is running low, so reading chat degrades instead of using it all up.
const LOW_QUOTA_PACE_SECS: u64 = 20;
const VERY_LOW_QUOTA_PACE_SECS: u64 = 60;

/// How long to wait before reconnecting. Every connection costs 5 units, and the server may close
/// one every few seconds, so as the remaining quota nears the reserve the gap grows: messages are
/// never lost (the page token resumes where it left off) but arrive in bigger, later batches.
fn pace_secs(q: &kyoshi_core::QuotaState, backoff: u64) -> u64 {
    let remaining = q.remaining();
    let pace = if remaining <= q.reserve {
        VERY_LOW_QUOTA_PACE_SECS
    } else if remaining <= q.reserve.saturating_mul(2) {
        LOW_QUOTA_PACE_SECS
    } else {
        0
    };

    return backoff.max(pace);
}

fn parse_time_ms(s: Option<&str>) -> i64 {
    let now = || (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64;
    return match s.and_then(|s| OffsetDateTime::parse(s, &Rfc3339).ok()) {
        Some(t) => (t.unix_timestamp_nanos() / 1_000_000) as i64,
        None => now(),
    };
}

fn level(name: Option<String>) -> Option<String> {
    return name.filter(|n| !n.is_empty());
}

pub fn is_chat_ended(item: &LiveChatMessage) -> bool {
    return item.snippet.as_ref().map(|s| s.r#type()) == Some(Type::ChatEndedEvent);
}

/// Maps a YouTube message to the platform-neutral type. Returns None for events
/// that aren't chat content (tombstones, bans, mode changes, polls, ...).
pub fn normalize(item: LiveChatMessage) -> Option<ChatMessage> {
    let id = item.id?;
    let snippet = item.snippet?;
    let details = item.author_details.unwrap_or_default();

    let (text, kind) = match (snippet.r#type(), snippet.displayed_content) {
        (Type::TextMessageEvent, Some(DisplayedContent::TextMessageDetails(d))) => {
            (d.message_text.unwrap_or_default(), MessageKind::Text)
        }

        (Type::TextMessageEvent, _) => (
            snippet.display_message.unwrap_or_default(),
            MessageKind::Text,
        ),
        (Type::SuperChatEvent, Some(DisplayedContent::SuperChatDetails(d))) => (
            d.user_comment.unwrap_or_default(),
            MessageKind::SuperChat {
                amount_micros: d.amount_micros.unwrap_or(0),
                currency: d.currency.unwrap_or_default(),
                amount_display: d.amount_display_string.unwrap_or_default(),
                tier: d.tier.unwrap_or(0),
            },
        ),
        (Type::SuperStickerEvent, Some(DisplayedContent::SuperStickerDetails(d))) => (
            String::new(),
            MessageKind::SuperChat {
                amount_micros: d.amount_micros.unwrap_or(0),
                currency: d.currency.unwrap_or_default(),
                amount_display: d.amount_display_string.unwrap_or_default(),
                tier: d.tier.unwrap_or(0),
            },
        ),
        (Type::NewSponsorEvent, d) => {
            let lvl = match d {
                Some(DisplayedContent::NewSponsorDetails(d)) => level(d.member_level_name),
                _ => None,
            };

            (String::new(), MessageKind::NewMember { level: lvl })
        }

        (Type::MemberMilestoneChatEvent, Some(DisplayedContent::MemberMilestoneChatDetails(d))) => {
            (
                d.user_comment.unwrap_or_default(),
                MessageKind::MemberMilestone {
                    level: level(d.member_level_name),
                    months: d.member_month.unwrap_or(0),
                },
            )
        }

        (Type::MembershipGiftingEvent, Some(DisplayedContent::MembershipGiftingDetails(d))) => (
            String::new(),
            MessageKind::MembershipGift {
                count: d.gift_memberships_count.unwrap_or(0).max(0) as u32,
            },
        ),
        _ => return None,
    };

    let author_id = details
        .channel_id
        .or(snippet.author_channel_id)
        .unwrap_or_default();
    return Some(ChatMessage {
        id,
        platform: Platform::YouTube,
        author: Author {
            id: author_id,
            name: details.display_name.unwrap_or_default(),
            avatar_url: details.profile_image_url.filter(|u| !u.is_empty()),
            badges: Badges {
                owner: details.is_chat_owner.unwrap_or(false),
                moderator: details.is_chat_moderator.unwrap_or(false),
                member: details.is_chat_sponsor.unwrap_or(false),
                verified: details.is_verified.unwrap_or(false),
            },
        },
        text,
        kind,
        published_at_ms: parse_time_ms(snippet.published_at.as_deref()),
    });
}

pub struct YouTubeIngest<T: TokenSource> {
    tokens: T,
    live_chat_id: Option<String>,
    quota: Quota,
    live_chat: LiveChat,
    youtube: YoutubeHandle,
}

impl<T: TokenSource> YouTubeIngest<T> {
    /// `live_chat_id` None means "use the streamer's active broadcast".
    pub fn new(
        tokens: T,
        live_chat_id: Option<String>,
        quota: Quota,
        live_chat: LiveChat,
        youtube: YoutubeHandle,
    ) -> Self {
        return Self {
            tokens,
            live_chat_id,
            quota,
            live_chat,
            youtube,
        };
    }

    async fn resolve_chat(&self) -> Result<Broadcast, IngestError> {
        if let Some(id) = &self.live_chat_id {
            return Ok(Broadcast {
                live_chat_id: id.clone(),
                broadcast_id: None,
                title: None,
            });
        }

        let token = self
            .tokens
            .access_token()
            .await
            .map_err(|e| IngestError::Auth(e.to_string()))?;
        let found = active_broadcast(&token).await;
        self.quota.record(COST_LIST, crate::notices::now_ms()).await;
        return found;
    }
}

/// The live chat id of the account's active broadcast (1 quota unit).
pub async fn active_chat_id(token: &str) -> Result<String, IngestError> {
    return active_broadcast(token).await.map(|b| b.live_chat_id);
}

/// The account's active broadcast with a live chat (1 quota unit). `broadcastType=all` includes the
/// persistent "Stream now" broadcast, which the API's default (`event`) leaves out.
pub async fn active_broadcast(token: &str) -> Result<Broadcast, IngestError> {
    let res = reqwest::Client::new()
        .get("https://www.googleapis.com/youtube/v3/liveBroadcasts?part=snippet&broadcastStatus=active&broadcastType=all&maxResults=50")
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| IngestError::Unavailable(e.to_string()))?;
    let status = res.status();
    let v: serde_json::Value = res
        .json()
        .await
        .map_err(|e| IngestError::Unavailable(e.to_string()))?;
    if !status.is_success() {
        let msg = v["error"]["message"].as_str().unwrap_or("unknown error");
        return Err(IngestError::Unavailable(format!(
            "YouTube refused the broadcast lookup ({status}): {msg}"
        )));
    }

    let items = v["items"].as_array().cloned().unwrap_or_default();
    let found = items.iter().find_map(|i| {
        let chat = i["snippet"]["liveChatId"].as_str()?;
        let title = i["snippet"]["title"]
            .as_str()
            .map(str::to_string)
            .filter(|t| !t.trim().is_empty());
        Some(Broadcast {
            live_chat_id: chat.to_string(),
            broadcast_id: i["id"].as_str().map(str::to_string),
            title,
        })
    });

    if let Some(b) = found {
        return Ok(b);
    }

    let channel = crate::auth::own_channel(token)
        .await
        .map(|(_, title)| format!(" on channel \"{title}\""))
        .unwrap_or_default();
    let detail = if items.is_empty() {
        "no active broadcast"
    } else {
        "the active broadcast has live chat turned off"
    };
    return Err(IngestError::Unavailable(format!("{detail}{channel}")));
}

impl<T: TokenSource> ChatIngest for YouTubeIngest<T> {
    async fn run(
        &mut self,
        out: mpsc::Sender<ChatMessage>,
        shutdown: CancellationToken,
    ) -> Result<(), IngestError> {
        self.youtube.set_status(YoutubeStatus::Connecting, None);
        let result = self.session(out, shutdown).await;
        self.live_chat.clear();
        match &result {
            Err(e) => self
                .youtube
                .set_status(YoutubeStatus::Disconnected, Some(e.to_string())),
            Ok(()) if self.youtube.get().status != YoutubeStatus::Ended => {
                self.youtube.set_status(YoutubeStatus::Disconnected, None)
            }

            Ok(()) => {}
        }

        return result;
    }
}

impl<T: TokenSource> YouTubeIngest<T> {
    /// One run of the chat feed, from resolving the live chat to the chat ending or a permanent error.
    async fn session(
        &mut self,
        out: mpsc::Sender<ChatMessage>,
        shutdown: CancellationToken,
    ) -> Result<(), IngestError> {
        let broadcast = self.resolve_chat().await?;
        let chat_id = broadcast.live_chat_id.clone();
        self.live_chat.set_broadcast(broadcast);
        tracing::info!(%chat_id, "youtube chat ingest starting");

        let channel = Channel::from_static(ENDPOINT)
            .tls_config(ClientTlsConfig::new().with_native_roots())
            .map_err(|e| IngestError::Unavailable(e.to_string()))?
            .connect_timeout(Duration::from_secs(10))
            .tcp_keepalive(Some(Duration::from_secs(30)))
            .connect_lazy();
        let mut client = V3DataLiveChatMessageServiceClient::new(channel);

        let mut page_token: Option<String> = None;
        let mut backoff = 1u64;

        loop {
            let token = self
                .tokens
                .access_token()
                .await
                .map_err(|e| IngestError::Auth(e.to_string()))?;
            let mut req = Request::new(LiveChatMessageListRequest {
                live_chat_id: Some(chat_id.clone()),
                part: vec!["id".into(), "snippet".into(), "authorDetails".into()],
                page_token: page_token.clone(),
                ..Default::default()
            });

            req.metadata_mut().insert(
                "authorization",
                format!("Bearer {token}")
                    .parse()
                    .map_err(|_| IngestError::Auth("invalid token".into()))?,
            );

            self.quota
                .record(COST_STREAM_LIST, crate::notices::now_ms())
                .await;
            let connected = tokio::select! {
                _ = shutdown.cancelled() => return Ok(()),
                r = client.stream_list(req) => r,
            };

            match connected {
                Ok(res) => {
                    let mut stream = res.into_inner();
                    let (opened, mut responses, mut items_seen) =
                        (std::time::Instant::now(), 0u32, 0usize);
                    loop {
                        let next = tokio::select! {
                            _ = shutdown.cancelled() => return Ok(()),
                            m = stream.message() => m,
                        };

                        match next {
                            Ok(Some(resp)) => {
                                backoff = 1;
                                responses += 1;
                                items_seen += resp.items.len();
                                self.youtube.set_status(YoutubeStatus::Live, None);
                                if let Some(t) = resp.next_page_token {
                                    page_token = Some(t);
                                }

                                for item in resp.items {
                                    if is_chat_ended(&item) {
                                        tracing::info!("youtube chat ended");
                                        self.youtube.set_status(YoutubeStatus::Ended, None);
                                        return Ok(());
                                    }

                                    if let Some(m) = normalize(item) {
                                        if out.send(m).await.is_err() {
                                            return Ok(());
                                        }
                                    }
                                }
                            }

                            Ok(None) => {
                                tracing::warn!(
                                    open_secs = opened.elapsed().as_secs_f32(),
                                    responses,
                                    items = items_seen,
                                    "youtube stream closed by server"
                                );
                                break;
                            }

                            Err(s) => {
                                if permanent(s.code()) {
                                    return Err(IngestError::Unavailable(format!(
                                        "{:?}: {}",
                                        s.code(),
                                        s.message()
                                    )));
                                }

                                tracing::warn!(code = ?s.code(), "youtube stream error: {}", s.message());
                                break;
                            }
                        }
                    }
                }

                Err(s) => {
                    if permanent(s.code()) {
                        return Err(IngestError::Unavailable(format!(
                            "{:?}: {}",
                            s.code(),
                            s.message()
                        )));
                    }

                    tracing::warn!(code = ?s.code(), "youtube connect error: {}", s.message());
                }
            }

            let wait = match self.quota.state(crate::notices::now_ms()).await {
                Ok(q) => pace_secs(&q, backoff),
                Err(_) => backoff,
            };

            if wait > backoff {
                tracing::info!(
                    wait_secs = wait,
                    "quota is running low; reading chat less often"
                );
            }

            tokio::select! {
                _ = shutdown.cancelled() => return Ok(()),
                _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
            }

            backoff = (backoff * 2).min(MAX_BACKOFF_SECS);
        }
    }
}

fn permanent(code: Code) -> bool {
    return matches!(
        code,
        Code::NotFound | Code::PermissionDenied | Code::FailedPrecondition
    );
}

#[cfg(test)]
mod pace_tests {
    use super::*;
    use kyoshi_core::QuotaState;

    fn left(remaining: u32) -> QuotaState {
        return QuotaState {
            used: 10_000 - remaining,
            budget: 10_000,
            reserve: 1_000,
            resets_at_ms: 0,
        };
    }

    #[test]
    fn reconnects_slow_down_as_the_quota_runs_out() {
        assert_eq!(
            pace_secs(&left(8_000), 1),
            1,
            "plenty left: reconnect as soon as the backoff allows"
        );
        assert_eq!(pace_secs(&left(2_000), 1), LOW_QUOTA_PACE_SECS);
        assert_eq!(pace_secs(&left(1_000), 1), VERY_LOW_QUOTA_PACE_SECS);
        assert_eq!(pace_secs(&left(0), 1), VERY_LOW_QUOTA_PACE_SECS);
        assert_eq!(
            pace_secs(&left(2_000), 30),
            30,
            "an error backoff longer than the pace still wins"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pb::{
        LiveChatMemberMilestoneChatDetails, LiveChatMembershipGiftingDetails,
        LiveChatMessageAuthorDetails, LiveChatMessageSnippet, LiveChatNewSponsorDetails,
        LiveChatSuperChatDetails, LiveChatTextMessageDetails,
    };

    fn item(t: Type, content: Option<DisplayedContent>) -> LiveChatMessage {
        return LiveChatMessage {
            id: Some("m1".into()),
            snippet: Some(LiveChatMessageSnippet {
                r#type: Some(t as i32),
                published_at: Some("2026-01-02T03:04:05.250Z".into()),
                displayed_content: content,
                ..Default::default()
            }),
            author_details: Some(LiveChatMessageAuthorDetails {
                channel_id: Some("UC1".into()),
                display_name: Some("Ada".into()),
                profile_image_url: Some("https://img/a.png".into()),
                is_chat_moderator: Some(true),
                is_chat_sponsor: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        };
    }

    #[test]
    fn text_message_with_badges_avatar_and_time() {
        let m = normalize(item(
            Type::TextMessageEvent,
            Some(DisplayedContent::TextMessageDetails(
                LiveChatTextMessageDetails {
                    message_text: Some("hi!".into()),
                },
            )),
        ))
        .unwrap();
        assert_eq!(
            (m.id.as_str(), m.text.as_str(), m.kind),
            ("m1", "hi!", MessageKind::Text)
        );
        assert_eq!(m.author.id, "UC1");
        assert_eq!(m.author.avatar_url.as_deref(), Some("https://img/a.png"));
        assert!(m.author.badges.moderator && m.author.badges.member && !m.author.badges.owner);
        assert_eq!(m.author.badges.role(), kyoshi_core::Role::Moderator);
        assert_eq!(m.published_at_ms, 1_767_323_045_250);
    }

    #[test]
    fn super_chat() {
        let m = normalize(item(
            Type::SuperChatEvent,
            Some(DisplayedContent::SuperChatDetails(
                LiveChatSuperChatDetails {
                    amount_micros: Some(5_000_000),
                    currency: Some("USD".into()),
                    amount_display_string: Some("$5.00".into()),
                    user_comment: Some("great stream".into()),
                    tier: Some(3),
                },
            )),
        ))
        .unwrap();
        assert_eq!(m.text, "great stream");
        assert_eq!(
            m.kind,
            MessageKind::SuperChat {
                amount_micros: 5_000_000,
                currency: "USD".into(),
                amount_display: "$5.00".into(),
                tier: 3
            }
        );
    }

    #[test]
    fn member_events() {
        let m = normalize(item(
            Type::NewSponsorEvent,
            Some(DisplayedContent::NewSponsorDetails(
                LiveChatNewSponsorDetails {
                    member_level_name: Some("Gold".into()),
                    is_upgrade: None,
                },
            )),
        ))
        .unwrap();
        assert_eq!(
            m.kind,
            MessageKind::NewMember {
                level: Some("Gold".into())
            }
        );

        let m = normalize(item(
            Type::MemberMilestoneChatEvent,
            Some(DisplayedContent::MemberMilestoneChatDetails(
                LiveChatMemberMilestoneChatDetails {
                    member_level_name: Some(String::new()),
                    member_month: Some(6),
                    user_comment: Some("six months".into()),
                },
            )),
        ))
        .unwrap();
        assert_eq!(
            m.kind,
            MessageKind::MemberMilestone {
                level: None,
                months: 6
            }
        );
        assert_eq!(m.text, "six months");

        let m = normalize(item(
            Type::MembershipGiftingEvent,
            Some(DisplayedContent::MembershipGiftingDetails(
                LiveChatMembershipGiftingDetails {
                    gift_memberships_count: Some(5),
                    gift_memberships_level_name: None,
                },
            )),
        ))
        .unwrap();
        assert_eq!(m.kind, MessageKind::MembershipGift { count: 5 });
    }

    #[test]
    fn non_chat_events_are_skipped_and_chat_end_detected() {
        assert!(normalize(item(Type::Tombstone, None)).is_none());
        assert!(normalize(item(Type::UserBannedEvent, None)).is_none());
        assert!(is_chat_ended(&item(Type::ChatEndedEvent, None)));
        assert!(!is_chat_ended(&item(Type::TextMessageEvent, None)));
    }

    #[test]
    fn text_falls_back_to_display_message() {
        let mut i = item(Type::TextMessageEvent, None);
        i.snippet.as_mut().unwrap().display_message = Some("fallback".into());
        assert_eq!(normalize(i).unwrap().text, "fallback");
    }
}
