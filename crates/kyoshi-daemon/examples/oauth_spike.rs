//! Milestone 0.2 spike: Google OAuth via loopback redirect.
//! Run: KYOSHI_CLIENT_ID=... KYOSHI_CLIENT_SECRET=... cargo run -p kyoshi-daemon --example oauth_spike [login|refresh]
use oauth2::basic::BasicClient;
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, PkceCodeChallenge, RedirectUrl,
    RefreshToken, Scope, TokenResponse, TokenUrl,
};

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TOKEN_FILE: &str = ".spike/tokens.json";

#[derive(Serialize, Deserialize)]
struct Saved {
    refresh_token: String,
    issued_at: u64,
}

fn now() -> u64 {
    return SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
}

fn env(key: &str) -> String {
    return std::env::var(key).unwrap_or_else(|_| panic!("set {key}"));
}

#[tokio::main]
async fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "login".into());
    let http = reqwest::ClientBuilder::new()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let redirect = format!("http://127.0.0.1:{port}");

    let client = BasicClient::new(ClientId::new(env("KYOSHI_CLIENT_ID")))
        .set_client_secret(ClientSecret::new(env("KYOSHI_CLIENT_SECRET")))
        .set_auth_uri(AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".into()).unwrap())
        .set_token_uri(TokenUrl::new("https://oauth2.googleapis.com/token".into()).unwrap())
        .set_redirect_uri(RedirectUrl::new(redirect).unwrap());

    if mode == "refresh" {
        let saved: Saved =
            serde_json::from_str(&std::fs::read_to_string(TOKEN_FILE).unwrap()).unwrap();
        let age_h = (now() - saved.issued_at) / 3600;
        println!("refresh token age: {age_h}h");
        match client
            .exchange_refresh_token(&RefreshToken::new(saved.refresh_token))
            .request_async(&http)
            .await
        {
            Ok(t) => println!("refresh OK, access token ttl {:?}", t.expires_in()),
            Err(e) => println!("refresh FAILED after {age_h}h: {e}"),
        }

        return;
    }

    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, csrf) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("https://www.googleapis.com/auth/youtube".into()))
        .add_extra_param("access_type", "offline")
        .add_extra_param("prompt", "consent")
        .set_pkce_challenge(challenge)
        .url();

    println!("opening browser; if nothing opens visit:\n{url}");
    let _ = std::process::Command::new("open")
        .arg(url.as_str())
        .status();

    let (mut sock, _) = listener.accept().await.unwrap();
    let mut buf = vec![0u8; 4096];
    let n = sock.read(&mut buf).await.unwrap();
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req.split_whitespace().nth(1).unwrap_or("/");
    let parsed = reqwest::Url::parse(&format!("http://127.0.0.1{path}")).unwrap();
    let q: std::collections::HashMap<_, _> = parsed.query_pairs().into_owned().collect();
    let body = "Kyoshi sign-in complete. You can close this tab.";
    let _ = sock
        .write_all(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
        .await;

    assert_eq!(
        q.get("state").map(String::as_str),
        Some(csrf.secret().as_str()),
        "state mismatch"
    );
    let code = q.get("code").expect("no code in redirect");
    let tok = client
        .exchange_code(AuthorizationCode::new(code.clone()))
        .set_pkce_verifier(verifier)
        .request_async(&http)
        .await
        .unwrap();

    let refresh = tok
        .refresh_token()
        .expect("no refresh token returned")
        .secret()
        .clone();
    std::fs::create_dir_all(".spike").unwrap();
    std::fs::write(
        TOKEN_FILE,
        serde_json::to_string_pretty(&Saved {
            refresh_token: refresh,
            issued_at: now(),
        })
        .unwrap(),
    )
    .unwrap();
    println!(
        "signed in; access token ttl {:?}; refresh token saved to {TOKEN_FILE}",
        tok.expires_in()
    );

    let me = http
        .get("https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true")
        .bearer_auth(tok.access_token().secret())
        .send()
        .await
        .unwrap();
    println!("channels.list(mine) -> {}", me.status());
    println!("{}", me.text().await.unwrap());
}
