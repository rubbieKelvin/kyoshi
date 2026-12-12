//! Signing in to Google from the app: the daemon opens the browser, waits for Google's answer, and
//! reports progress as `AuthChanged` events. Secrets are kept in the secret store, never sent to a client.

use crate::auth::{
    self, Account, KeychainTokenSource, SECRET_CLIENT, SECRET_DEEPSEEK, SECRET_OBS, SECRET_VISION,
    SecretStore, TokenSource,
};

use crate::bus::EventBus;
use crate::quota::COST_LIST;
use crate::runtime::Runtime;
use crate::storage::Storage;
use kyoshi_core::{
    AuthAccount, AuthEntry, AuthState, CommandError, Event, Secret, SecretKind, SecretsState,
    SignInStatus,
};

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);

fn invalid(reason: impl ToString) -> CommandError {
    return CommandError::Invalid {
        reason: reason.to_string(),
    };
}

fn channel_key(account: AuthAccount) -> &'static str {
    return match account {
        AuthAccount::Streamer => "account_streamer",
        AuthAccount::Bot => "account_bot",
    };
}

pub fn secret_name(kind: SecretKind) -> &'static str {
    return match kind {
        SecretKind::GoogleClientSecret => SECRET_CLIENT,
        SecretKind::ObsPassword => SECRET_OBS,
        SecretKind::DeepseekKey => SECRET_DEEPSEEK,
        SecretKind::VisionKey => SECRET_VISION,
    };
}

/// Who is signed in, and the sign-in in progress for each account.
#[derive(Clone)]
pub struct AuthService {
    state: Arc<Mutex<AuthState>>,
    runs: Arc<Mutex<HashMap<AuthAccount, CancellationToken>>>,
    bus: EventBus,
}

impl AuthService {
    pub fn new(bus: EventBus) -> Self {
        return Self {
            state: Arc::default(),
            runs: Arc::default(),
            bus,
        };
    }

    pub fn state(&self) -> AuthState {
        return self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }

    fn update(&self, account: AuthAccount, f: impl FnOnce(&mut AuthEntry)) {
        let changed = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let before = s.clone();
            f(s.entry_mut(account));
            (*s != before).then(|| s.clone())
        };

        if let Some(auth) = changed {
            self.bus.publish(Event::AuthChanged { auth });
        }
    }

    /// Reads who is already signed in from the secret store, at startup.
    pub async fn load(&self, secrets: &dyn SecretStore, storage: &Storage) {
        for account in [AuthAccount::Streamer, AuthAccount::Bot] {
            let signed_in = secrets
                .get(Account::from(account).refresh_key())
                .ok()
                .flatten()
                .is_some();
            let channel = storage
                .account_channel(channel_key(account))
                .await
                .ok()
                .flatten();
            self.update(account, |e| {
                e.status = if signed_in {
                    SignInStatus::SignedIn
                } else {
                    SignInStatus::SignedOut
                };

                e.channel = signed_in.then_some(channel).flatten();
                e.detail = None;
            });
        }
    }

    /// Starts a sign-in, replacing any earlier one for the account. The token cancels it.
    fn begin(&self, account: AuthAccount) -> CancellationToken {
        let token = CancellationToken::new();
        if let Some(old) = self
            .runs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(account, token.clone())
        {
            old.cancel();
        }

        self.update(account, |e| {
            e.status = SignInStatus::SigningIn;
            e.detail = Some("Finish signing in in your browser".into());
        });

        return token;
    }

    /// Records how a sign-in ended, unless a newer one has replaced it.
    async fn finish(
        &self,
        account: AuthAccount,
        run: &CancellationToken,
        outcome: Result<String, String>,
        storage: &Storage,
    ) {
        // A newer sign-in, or signing out, cancels this attempt's token; its late result is then stale.
        if run.is_cancelled() {
            return;
        }

        match outcome {
            Ok(channel) => {
                let _ = storage
                    .set_account_channel(channel_key(account), Some(&channel))
                    .await;
                self.update(account, |e| {
                    *e = AuthEntry {
                        status: SignInStatus::SignedIn,
                        channel: Some(channel),
                        detail: None,
                    }
                });
            }

            Err(reason) => self.update(account, |e| {
                *e = AuthEntry {
                    status: SignInStatus::Failed,
                    channel: None,
                    detail: Some(reason),
                }
            }),
        }
    }

    async fn forget(&self, account: AuthAccount, storage: &Storage) {
        if let Some(run) = self
            .runs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&account)
        {
            run.cancel();
        }

        let _ = storage
            .set_account_channel(channel_key(account), None)
            .await;
        self.update(account, |e| *e = AuthEntry::default());
    }
}

/// What the secret store holds, as booleans.
pub fn secrets_state(store: &dyn SecretStore) -> SecretsState {
    let has = |name: &str| store.get(name).ok().flatten().is_some();
    return SecretsState {
        google_client_secret: has(SECRET_CLIENT),
        obs_password: has(SECRET_OBS),
        deepseek_key: has(SECRET_DEEPSEEK),
        vision_key: has(SECRET_VISION),
    };
}

pub fn set_secret(rt: &Runtime, kind: SecretKind, value: Secret) -> Result<(), CommandError> {
    let text = value.expose();
    if text.trim().is_empty() {
        return Err(invalid("a secret can't be empty; use Clear to remove it"));
    }

    rt.secrets
        .set(secret_name(kind), text.trim())
        .map_err(|e| invalid(format!("saving to the Keychain: {e}")))?;
    rt.refresh_secrets();
    return Ok(());
}

pub fn clear_secret(rt: &Runtime, kind: SecretKind) -> Result<(), CommandError> {
    rt.secrets
        .delete(secret_name(kind))
        .map_err(|e| invalid(format!("removing from the Keychain: {e}")))?;
    rt.refresh_secrets();
    return Ok(());
}

async fn channel_name(
    rt: &Runtime,
    client_id: &str,
    account: Account,
) -> Result<String, auth::AuthError> {
    let tokens = KeychainTokenSource::load(&*rt.secrets, client_id, account)?;
    let token = tokens.access_token().await?;
    rt.quota.record(COST_LIST, crate::notices::now_ms()).await;
    return auth::own_channel(&token).await.map(|(_, title)| title);
}

/// Opens the browser for Google's sign-in and keeps going in the background.
pub fn sign_in(rt: &Runtime, account: AuthAccount) -> Result<(), CommandError> {
    let Some(client_id) = rt
        .cfg()
        .youtube
        .client_id
        .clone()
        .filter(|s| !s.trim().is_empty())
    else {
        return Err(invalid("Enter the Google client ID first"));
    };

    let Some(client_secret) = rt.secrets.get(SECRET_CLIENT).ok().flatten() else {
        return Err(invalid("Enter the Google client secret first"));
    };

    let run = rt.auth.begin(account);
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let who = Account::from(account);
        let flow = async {
            auth::login(&*rt.secrets, &client_id, &client_secret, who).await.map_err(|e| e.to_string())?;
            return channel_name(&rt, &client_id, who).await.map_err(|e| format!("signed in, but could not read the channel: {e}"));
        };

        let outcome = tokio::select! {
            _ = run.cancelled() => Err("Sign-in was cancelled".to_string()),
            r = tokio::time::timeout(SIGN_IN_TIMEOUT, flow) => r.unwrap_or_else(|_| Err("Timed out waiting for Google".to_string())),
        };

        if let Err(e) = &outcome {
            tracing::warn!("sign-in for {account:?} did not complete: {e}");
        }

        rt.auth.finish(account, &run, outcome, &rt.storage).await;
        rt.poke_links();
    });

    return Ok(());
}

pub async fn sign_out(rt: &Runtime, account: AuthAccount) -> Result<(), CommandError> {
    rt.secrets
        .delete(Account::from(account).refresh_key())
        .map_err(|e| invalid(format!("removing from the Keychain: {e}")))?;
    rt.auth.forget(account, &rt.storage).await;
    rt.poke_links();
    return Ok(());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::MemoryStore;

    async fn setup() -> (
        AuthService,
        Storage,
        tokio::sync::broadcast::Receiver<Event>,
    ) {
        let bus = EventBus::new();
        let rx = bus.subscribe();
        return (
            AuthService::new(bus),
            Storage::open_memory().await.unwrap(),
            rx,
        );
    }

    fn drain(rx: &mut tokio::sync::broadcast::Receiver<Event>) -> Vec<AuthState> {
        let mut out = Vec::new();
        while let Ok(e) = rx.try_recv() {
            if let Event::AuthChanged { auth } = e {
                out.push(auth);
            }
        }

        return out;
    }

    #[tokio::test]
    async fn a_sign_in_moves_through_signing_in_to_signed_in_and_remembers_the_channel() {
        let (svc, storage, mut rx) = setup().await;
        let run = svc.begin(AuthAccount::Streamer);
        assert_eq!(svc.state().streamer.status, SignInStatus::SigningIn);
        svc.finish(
            AuthAccount::Streamer,
            &run,
            Ok("My Channel".into()),
            &storage,
        )
        .await;
        let s = svc.state();
        assert_eq!(
            (s.streamer.status, s.streamer.channel.as_deref()),
            (SignInStatus::SignedIn, Some("My Channel"))
        );
        assert_eq!(
            s.bot,
            AuthEntry::default(),
            "the other account is untouched"
        );
        assert_eq!(
            storage
                .account_channel("account_streamer")
                .await
                .unwrap()
                .as_deref(),
            Some("My Channel")
        );
        assert_eq!(
            drain(&mut rx).len(),
            2,
            "one event for starting, one for finishing"
        );
    }

    #[tokio::test]
    async fn a_failed_sign_in_says_why_and_can_be_retried() {
        let (svc, storage, _rx) = setup().await;
        let run = svc.begin(AuthAccount::Bot);
        svc.finish(
            AuthAccount::Bot,
            &run,
            Err("access_denied".into()),
            &storage,
        )
        .await;
        let e = svc.state().bot;
        assert_eq!(
            (e.status, e.detail.as_deref()),
            (SignInStatus::Failed, Some("access_denied"))
        );
        let run = svc.begin(AuthAccount::Bot);
        assert_eq!(svc.state().bot.status, SignInStatus::SigningIn);
        svc.finish(AuthAccount::Bot, &run, Ok("Bot".into()), &storage)
            .await;
        assert_eq!(svc.state().bot.status, SignInStatus::SignedIn);
    }

    #[tokio::test]
    async fn starting_again_cancels_the_earlier_attempt_and_its_late_result_is_ignored() {
        let (svc, storage, _rx) = setup().await;
        let first = svc.begin(AuthAccount::Streamer);
        let second = svc.begin(AuthAccount::Streamer);
        assert!(first.is_cancelled() && !second.is_cancelled());
        svc.finish(AuthAccount::Streamer, &first, Ok("Stale".into()), &storage)
            .await;
        assert_eq!(
            svc.state().streamer.status,
            SignInStatus::SigningIn,
            "the superseded attempt changes nothing"
        );
        svc.finish(AuthAccount::Streamer, &second, Ok("Fresh".into()), &storage)
            .await;
        assert_eq!(svc.state().streamer.channel.as_deref(), Some("Fresh"));
    }

    #[tokio::test]
    async fn signing_out_resets_the_account_and_forgets_the_channel() {
        let (svc, storage, _rx) = setup().await;
        let run = svc.begin(AuthAccount::Streamer);
        svc.finish(AuthAccount::Streamer, &run, Ok("Me".into()), &storage)
            .await;
        svc.forget(AuthAccount::Streamer, &storage).await;
        assert_eq!(svc.state().streamer, AuthEntry::default());
        assert_eq!(
            storage.account_channel("account_streamer").await.unwrap(),
            None
        );
    }

    #[tokio::test]
    async fn startup_reads_who_is_signed_in_from_the_secret_store() {
        let (svc, storage, _rx) = setup().await;
        let store = MemoryStore::default();
        store.set(Account::Streamer.refresh_key(), "token").unwrap();
        storage
            .set_account_channel("account_streamer", Some("Me"))
            .await
            .unwrap();
        svc.load(&store, &storage).await;
        let s = svc.state();
        assert_eq!(
            (s.streamer.status, s.streamer.channel.as_deref()),
            (SignInStatus::SignedIn, Some("Me"))
        );
        assert_eq!(s.bot.status, SignInStatus::SignedOut);
    }

    #[test]
    fn secrets_report_presence_but_never_the_value() {
        let store = MemoryStore::default();
        assert_eq!(secrets_state(&store), SecretsState::default());
        store.set(SECRET_OBS, "hunter2").unwrap();
        let s = secrets_state(&store);
        assert_eq!((s.obs_password, s.google_client_secret), (true, false));
        assert!(
            !format!("{:?}", Secret::new("hunter2")).contains("hunter2"),
            "a secret never prints itself"
        );
    }
}
