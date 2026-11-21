use oauth2::basic::BasicClient;
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, PkceCodeChallenge, RedirectUrl, Scope,
    TokenResponse, TokenUrl,
};
use serde::Deserialize;
use std::collections::HashMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SERVICE: &str = "kyoshi";
const ACCOUNT_REFRESH: &str = "youtube-refresh-token";
const ACCOUNT_BOT_REFRESH: &str = "youtube-bot-refresh-token";
const ACCOUNT_SECRET: &str = "google-client-secret";
const ACCOUNT_OBS: &str = "obs-websocket-password";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const YOUTUBE_SCOPE: &str = "https://www.googleapis.com/auth/youtube";

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("keychain: {0}")]
    Keychain(#[from] keyring::Error),
    #[error("not signed in; run `kyoshid auth youtube` (or `auth bot` for the bot account)")]
    NotSignedIn,
    #[error("oauth: {0}")]
    OAuth(String),
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

fn entry(account: &str) -> Result<keyring::Entry, AuthError> {
    return Ok(keyring::Entry::new(SERVICE, account)?);
}

fn read_secret(account: &str) -> Result<Option<String>, AuthError> {
    return match entry(account)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    };
}

/// The streamer posts nothing but reads chat; the bot is a separate Google account that replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Account {
    Streamer,
    Bot,
}

impl Account {
    fn refresh_key(self) -> &'static str {
        return match self {
            Account::Streamer => ACCOUNT_REFRESH,
            Account::Bot => ACCOUNT_BOT_REFRESH,
        };
    }
}

pub fn store_client_secret(secret: &str) -> Result<(), AuthError> {
    return Ok(entry(ACCOUNT_SECRET)?.set_password(secret)?);
}

pub fn store_obs_password(password: &str) -> Result<(), AuthError> {
    return Ok(entry(ACCOUNT_OBS)?.set_password(password)?);
}

pub fn obs_password() -> Result<Option<String>, AuthError> {
    return read_secret(ACCOUNT_OBS);
}

pub fn client_secret() -> Result<Option<String>, AuthError> {
    return read_secret(ACCOUNT_SECRET);
}

/// Source of short-lived access tokens for API calls.
pub trait TokenSource: Send + Sync + 'static {
    fn access_token(&self) -> impl Future<Output = Result<String, AuthError>> + Send;
}

#[derive(Deserialize)]
struct Refreshed {
    access_token: String,
}

/// Exchanges the Keychain-held refresh token for access tokens on demand.
pub struct KeychainTokenSource {
    client_id: String,
    client_secret: String,
    refresh_token: String,
    http: reqwest::Client,
}

impl KeychainTokenSource {
    pub fn load(client_id: &str, account: Account) -> Result<Self, AuthError> {
        let client_secret = read_secret(ACCOUNT_SECRET)?.ok_or(AuthError::NotSignedIn)?;
        let refresh_token = read_secret(account.refresh_key())?.ok_or(AuthError::NotSignedIn)?;
        return Ok(Self { client_id: client_id.into(), client_secret, refresh_token, http: reqwest::Client::new() });
    }
}

impl TokenSource for KeychainTokenSource {
    async fn access_token(&self) -> Result<String, AuthError> {
        let res = self
            .http
            .post(TOKEN_URL)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("refresh_token", self.refresh_token.as_str()),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await?;
        if !res.status().is_success() {
            return Err(AuthError::OAuth(format!("refresh failed: {}", res.text().await.unwrap_or_default())));
        }
        return Ok(res.json::<Refreshed>().await?.access_token);
    }
}

/// Browser sign-in via a loopback redirect; stores the refresh token in the Keychain.
pub async fn login(client_id: &str, client_secret: &str, account: Account) -> Result<(), AuthError> {
    let oauth = |e: &dyn std::fmt::Display| AuthError::OAuth(e.to_string());
    let http = reqwest::ClientBuilder::new().redirect(reqwest::redirect::Policy::none()).build()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();

    let client = BasicClient::new(ClientId::new(client_id.into()))
        .set_client_secret(ClientSecret::new(client_secret.into()))
        .set_auth_uri(AuthUrl::new(AUTH_URL.into()).map_err(|e| oauth(&e))?)
        .set_token_uri(TokenUrl::new(TOKEN_URL.into()).map_err(|e| oauth(&e))?)
        .set_redirect_uri(RedirectUrl::new(format!("http://127.0.0.1:{port}")).map_err(|e| oauth(&e))?);

    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, csrf) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new(YOUTUBE_SCOPE.into()))
        .add_extra_param("access_type", "offline")
        .add_extra_param("prompt", "consent")
        .set_pkce_challenge(challenge)
        .url();
    println!("Opening your browser to sign in. If nothing opens, visit:\n{url}");
    let _ = std::process::Command::new("open").arg(url.as_str()).status();

    let (mut sock, _) = listener.accept().await?;
    let mut buf = vec![0u8; 4096];
    let n = sock.read(&mut buf).await?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req.split_whitespace().nth(1).unwrap_or("/");
    let parsed = reqwest::Url::parse(&format!("http://127.0.0.1{path}")).map_err(|e| oauth(&e))?;
    let q: HashMap<_, _> = parsed.query_pairs().into_owned().collect();
    let body = "Kyoshi sign-in complete. You can close this tab.";
    sock.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes())
        .await?;

    if q.get("state").map(String::as_str) != Some(csrf.secret().as_str()) {
        return Err(AuthError::OAuth("state mismatch".into()));
    }
    let code = q.get("code").ok_or_else(|| AuthError::OAuth("no code in redirect".into()))?;
    let tok = client
        .exchange_code(AuthorizationCode::new(code.clone()))
        .set_pkce_verifier(verifier)
        .request_async(&http)
        .await
        .map_err(|e| oauth(&e))?;
    let refresh = tok.refresh_token().ok_or_else(|| AuthError::OAuth("no refresh token returned".into()))?;

    store_client_secret(client_secret)?;
    entry(account.refresh_key())?.set_password(refresh.secret())?;
    return Ok(());
}

const API_BASE: &str = "https://www.googleapis.com/youtube/v3";

/// The signed-in account's own channel: (id, title).
pub async fn own_channel(token: &str) -> Result<(String, String), AuthError> {
    let v: serde_json::Value = reqwest::Client::new()
        .get(format!("{API_BASE}/channels?part=snippet&mine=true"))
        .bearer_auth(token)
        .send()
        .await?
        .json()
        .await?;
    let item = &v["items"][0];
    let (Some(id), Some(title)) = (item["id"].as_str(), item["snippet"]["title"].as_str()) else {
        return Err(AuthError::OAuth(format!("this account has no YouTube channel: {v}")));
    };
    return Ok((id.to_string(), title.to_string()));
}

/// Makes the bot's channel a moderator of the streamer's live chat (the streamer's token does this).
pub async fn add_chat_moderator(streamer_token: &str, live_chat_id: &str, bot_channel_id: &str) -> Result<(), AuthError> {
    let body = serde_json::json!({"snippet": {"liveChatId": live_chat_id, "moderatorDetails": {"channelId": bot_channel_id}}});
    let res = reqwest::Client::new()
        .post(format!("{API_BASE}/liveChat/moderators?part=snippet"))
        .bearer_auth(streamer_token)
        .json(&body)
        .send()
        .await?;
    if !res.status().is_success() {
        return Err(AuthError::OAuth(format!("adding moderator failed: {}", res.text().await.unwrap_or_default())));
    }
    return Ok(());
}
