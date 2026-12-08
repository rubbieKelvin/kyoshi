use serde::{Deserialize, Serialize};
use std::fmt;

/// A secret travelling from the app to the daemon. It never prints itself, so it can't end up in a log.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        return Self(value.into());
    }

    pub fn expose(&self) -> &str {
        return &self.0;
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        return f.write_str("Secret(<hidden>)");
    }
}

/// Secrets kyoshid keeps in the macOS Keychain. Their values are never sent back to a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretKind {
    GoogleClientSecret,
    ObsPassword,
    DeepseekKey,
    VisionKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SecretsState {
    pub google_client_secret: bool,
    pub obs_password: bool,
    pub deepseek_key: bool,
    #[serde(default)]
    pub vision_key: bool,
}

/// The two Google accounts: yours, which reads chat, and the bot's, which replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthAccount {
    Streamer,
    Bot,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInStatus {
    #[default]
    SignedOut,
    /// The browser is open and the daemon is waiting for Google to answer.
    SigningIn,
    SignedIn,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthEntry {
    pub status: SignInStatus,
    /// The YouTube channel the account signed in as.
    pub channel: Option<String>,
    /// Why it failed, or what is needed next.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthState {
    pub streamer: AuthEntry,
    pub bot: AuthEntry,
}

impl AuthState {
    pub fn entry(&self, account: AuthAccount) -> &AuthEntry {
        return match account {
            AuthAccount::Streamer => &self.streamer,
            AuthAccount::Bot => &self.bot,
        };
    }

    pub fn entry_mut(&mut self, account: AuthAccount) -> &mut AuthEntry {
        return match account {
            AuthAccount::Streamer => &mut self.streamer,
            AuthAccount::Bot => &mut self.bot,
        };
    }
}
