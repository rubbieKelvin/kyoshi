use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    YouTube,
}

/// Permission level; also the author's highest role. Ordered lowest to highest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Everyone,
    Member,
    Moderator,
    Owner,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Badges {
    pub owner: bool,
    pub moderator: bool,
    pub member: bool,
    pub verified: bool,
}

impl Badges {
    pub fn role(&self) -> Role {
        if self.owner {
            return Role::Owner;
        }

        if self.moderator {
            return Role::Moderator;
        }

        if self.member {
            return Role::Member;
        }

        return Role::Everyone;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub badges: Badges,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MessageKind {
    Text,
    SuperChat {
        amount_micros: u64,
        currency: String,
        amount_display: String,
        tier: u32,
    },
    NewMember {
        level: Option<String>,
    },
    MemberMilestone {
        level: Option<String>,
        months: u32,
    },
    MembershipGift {
        count: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub platform: Platform,
    pub author: Author,
    pub text: String,
    pub kind: MessageKind,
    pub published_at_ms: i64,
}

impl ChatMessage {
    pub fn is_command(&self) -> bool {
        return matches!(self.kind, MessageKind::Text) && self.text.trim_start().starts_with('!');
    }
}

/// A message plus its overlay moderation state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEntry {
    pub message: ChatMessage,
    pub hidden: bool,
    pub highlighted: bool,
}
