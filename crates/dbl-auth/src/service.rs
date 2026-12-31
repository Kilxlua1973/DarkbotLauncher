//! Account management: sign in, several accounts, switching, the central session function.
//!
//! - [`AccountService::session`] is THE way to get a Minecraft token. Every other module
//!   (launch, skins, …) goes through it.
//! - One lock per account: if several parts of the app need a token at once, exactly one
//!   refresh runs and the others wait for its result.
//! - Account file changes run under a short file lock. Keychain and file access run on a
//!   blocking thread (the keychain can wait for an unlock dialog).
//! - A temporary outage never signs anybody out; only `invalid_grant` sets `needs_login`,
//!   and even then the account and its instance assignments are kept.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use dbl_core::account::{Account, AccountStatus, TokenKind};
use tokio::sync::Mutex;

use crate::accounts::AccountsFile;
use crate::cancel::CancelToken;
use crate::flow::{AuthClient, LoginResult, Step};
use crate::loopback::LoopbackServer;
use crate::microsoft::DeviceCode;
use crate::minecraft::xuid_from_token;
use crate::session::{may_play_offline, AccountSummary, Session};
use crate::store::TokenStore;
use crate::{AuthError, AuthResult, Secret};

/// Longest wait for the browser login.
pub const BROWSER_LOGIN_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// A Minecraft token is used only if it is valid for at least this long.
pub const MIN_TOKEN_VALIDITY_SECS: i64 = 5 * 60;

/// Current Unix time in seconds.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Is a token with this expiry still good enough? Always compared with the real clock,
/// so sleep/wake of the computer cannot fool a timer.
pub fn token_usable(expires_at: Option<i64>, now: i64) -> bool {
    expires_at.is_some_and(|t| t - MIN_TOKEN_VALIDITY_SECS > now)
}

/// What a running login reports to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginEvent {
    Step(Step),
    /// The sign-in URL (for "Open browser again" / "Copy link"). Contains no secret.
    AuthorizeUrl(String),
    /// The browser could not be opened; the login keeps waiting (copy the link instead).
    BrowserOpenFailed,
}

/// Datei- und Schlüsselbundzugriffe neben den asynchronen Threads (der Schlüsselbund kann auf
/// eine Freigabe warten).
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> AuthResult<T> + Send + 'static) -> AuthResult<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| AuthError::Storage(e.to_string()))?
}

/// Deletes both tokens of an account. Entries that do not exist are fine.
fn forget(store: &impl TokenStore, id: &str) -> AuthResult<()> {
    store.delete(id, TokenKind::MinecraftAccess)?;
    store.delete(id, TokenKind::MicrosoftRefresh)
}

/// Uhr in Unix-Sekunden, in Tests stellbar.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

pub struct AccountService<S: TokenStore> {
    pub(crate) client: AuthClient,
    pub(crate) store: Arc<S>,
    pub(crate) path: PathBuf,
    clock: Clock,
    file_lock: Mutex<()>,
    account_locks: std::sync::Mutex<HashMap<String, Arc<Mutex<()>>>>,
    /// Until when Minecraft tokens are valid that are only in memory. In the file this would
    /// vouch for an older token from the keychain after the next start.
    memory_expiry: std::sync::Mutex<HashMap<String, i64>>,
}

impl<S: TokenStore> AccountService<S> {
    pub fn new(client: AuthClient, store: S, accounts_path: PathBuf) -> Self {
        Self::with_clock(client, store, accounts_path, Arc::new(unix_now))
    }

    /// With a controllable clock (tests).
    pub fn with_clock(client: AuthClient, store: S, accounts_path: PathBuf, clock: Clock) -> Self {
        Self {
            client,
            store: Arc::new(store),
            path: accounts_path,
            clock,
            file_lock: Mutex::new(()),
            account_locks: std::sync::Mutex::default(),
            memory_expiry: std::sync::Mutex::default(),
        }
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    fn account_lock(&self, id: &str) -> Arc<Mutex<()>> {
        match self.account_locks.lock() {
            Ok(mut m) => m.entry(id.to_string()).or_default().clone(),
            // A poisoned map only happens after a panic elsewhere; a fresh lock is still safe.
            Err(_) => Arc::new(Mutex::new(())),
        }
    }

    /// Remembers the expiry of a token that was just saved, if the file does not have it.
    fn remember_expiry(&self, account: &Account, expires_at: i64) {
        if account.token_expires_at.is_none() {
            if let Ok(mut m) = self.memory_expiry.lock() {
                m.insert(account.id.clone(), expires_at);
            }
        }
    }

    fn expiry(&self, account: &Account) -> Option<i64> {
        account.token_expires_at.or_else(|| self.memory_expiry.lock().ok()?.get(&account.id).copied())
    }

    pub async fn list(&self) -> AuthResult<AccountsFile> {
        let (path, now) = (self.path.clone(), self.now());
        blocking(move || AccountsFile::load_or_recover(&path, now)).await
    }

    pub async fn summaries(&self) -> AuthResult<Vec<AccountSummary>> {
        let f = self.list().await?;
        let active = f.active.as_deref();
        Ok(f.accounts.iter().map(|a| AccountSummary::from_account(a, active)).collect())
    }

    /// Changes the account file under the file lock. Before that, tokens of removed accounts are
    /// deleted if the keychain was unavailable then and works now.
    pub(crate) async fn edit<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut AccountsFile, &S) -> AuthResult<T> + Send + 'static,
    ) -> AuthResult<T> {
        let _guard = self.file_lock.lock().await;
        let (path, store, now) = (self.path.clone(), self.store.clone(), self.now());
        blocking(move || {
            let mut file = AccountsFile::load_or_recover(&path, now)?;
            if !store.volatile_fallback() {
                file.removed.retain(|id| forget(&*store, id).is_err());
            }
            let out = f(&mut file, &store)?;
            file.save(&path)?;
            Ok(out)
        })
        .await
    }

    /// Saves a successful login: tokens into the keychain, metadata into the file. Signing
    /// in again with a known UUID updates that account. The account becomes active.
    async fn complete_login(&self, r: LoginResult) -> AuthResult<Account> {
        // A refresh of the same account running in parallel must not overwrite the fresh
        // tokens of this login afterwards: take that account's lock.
        let existing = self.list().await?.by_uuid(&r.profile.id).map(|a| a.id.clone());
        let lock = existing.as_deref().map(|id| self.account_lock(id));
        let _guard = match &lock {
            Some(l) => Some(l.lock().await),
            None => None,
        };
        let (now, expires_at) = (self.now(), r.mc_expires_at);
        let account = self
            .edit(move |file, store| {
                let id = file.by_uuid(&r.profile.id).map_or_else(|| uuid::Uuid::new_v4().to_string(), |a| a.id.clone());
                if let Some(refresh) = &r.ms_refresh_token {
                    store.save(&id, TokenKind::MicrosoftRefresh, refresh)?;
                }
                store.save(&id, TokenKind::MinecraftAccess, &r.mc_access_token)?;
                let account = Account {
                    id: id.clone(),
                    mc_uuid: r.profile.id.clone(),
                    name: r.profile.name.clone(),
                    skin_url: r.profile.skin_url.clone(),
                    skin_model: r.profile.skin_model,
                    cape_url: r.profile.cape_url.clone(),
                    added_at: now,
                    last_used_at: Some(now),
                    last_verified_at: Some(now),
                    token_expires_at: (!store.volatile_fallback()).then_some(r.mc_expires_at),
                    status: AccountStatus::Ready,
                };
                let id = file.upsert(account);
                file.active = Some(id.clone());
                file.get(&id).cloned().ok_or(AuthError::AccountNotFound)
            })
            .await?;
        self.remember_expiry(&account, expires_at);
        Ok(account)
    }

    /// Full browser login. The listener starts BEFORE the browser opens and is always
    /// closed afterwards (success, cancel, error, timeout).
    pub async fn login_browser(
        &self,
        cancel: &CancelToken,
        on_event: &(dyn Fn(LoginEvent) + Send + Sync),
        open_url: impl FnOnce(&str) -> Result<(), String>,
    ) -> AuthResult<Account> {
        let server = LoopbackServer::bind().await?;
        let login = self.client.begin_browser_login(&server.redirect_uri())?;
        on_event(LoginEvent::AuthorizeUrl(login.url.to_string()));
        on_event(LoginEvent::Step(Step::WaitingForBrowser));
        if open_url(login.url.as_str()).is_err() {
            on_event(LoginEvent::BrowserOpenFailed);
        }
        let code = server.wait_for_code(login.state(), BROWSER_LOGIN_TIMEOUT, cancel).await?;
        let step = |s| on_event(LoginEvent::Step(s));
        let clock = self.clock.clone();
        let result = self.client.finish_browser_login(&login, &code, cancel, move || clock(), &step).await?;
        cancel.check()?;
        self.complete_login(result).await
    }

    /// Starts a device code login (show `user_code`, then call [`Self::login_device_finish`]).
    pub async fn login_device_start(&self, cancel: &CancelToken) -> AuthResult<DeviceCode> {
        self.client.device_start(cancel).await
    }

    pub async fn login_device_finish(
        &self,
        device: &DeviceCode,
        cancel: &CancelToken,
        on_event: &(dyn Fn(LoginEvent) + Send + Sync),
    ) -> AuthResult<Account> {
        on_event(LoginEvent::Step(Step::WaitingForCode));
        let step = |s| on_event(LoginEvent::Step(s));
        let clock = self.clock.clone();
        let result = self.client.device_finish(device, cancel, move || clock(), &step).await?;
        cancel.check()?;
        self.complete_login(result).await
    }

    async fn set_status(&self, id: &str, status: AccountStatus) -> AuthResult<()> {
        let id = id.to_string();
        self.edit(move |file, _| {
            if let Some(a) = file.get_mut(&id) {
                a.status = status;
            }
            Ok(())
        })
        .await
    }

    /// THE central session function: a Minecraft token valid for at least 5 more minutes,
    /// refreshed if needed. Concurrent calls for one account cause exactly one refresh.
    pub async fn session(&self, account_id: &str) -> AuthResult<Session> {
        let lock = self.account_lock(account_id);
        let _guard = lock.lock().await;

        // Asked before loading: a keychain that comes back in between must not look like a sign-out.
        let unavailable = self.store.volatile_fallback();
        let (path, store, id, now) = (self.path.clone(), self.store.clone(), account_id.to_string(), self.now());
        let (account, cached, refresh) = blocking(move || {
            let file = AccountsFile::load_or_recover(&path, now)?;
            let account = file.get(&id).cloned().ok_or(AuthError::AccountNotFound)?;
            Ok((account, store.load(&id, TokenKind::MinecraftAccess)?, store.load(&id, TokenKind::MicrosoftRefresh)?))
        })
        .await?;

        if let Some(token) = cached {
            if account.status == AccountStatus::Ready && token_usable(self.expiry(&account), now) {
                return Ok(Session { xuid: xuid_from_token(&token), account, access_token: token, offline: false });
            }
        }
        let Some(refresh) = refresh else {
            if unavailable {
                // The keychain is unavailable right now: the token may well be there.
                // Never mark the account as signed out for that.
                return Err(AuthError::KeychainUnavailable("Schlüsselbund nicht erreichbar".into()));
            }
            self.set_status(account_id, AccountStatus::NeedsLogin).await?;
            return Err(AuthError::SessionExpired);
        };

        let cancel = CancelToken::new(); // refreshes are not cancelled by the UI
        let ms = match self.client.refresh_microsoft(&refresh, &cancel).await {
            Ok(ms) => ms,
            Err(AuthError::SessionExpired) => {
                self.set_status(account_id, AccountStatus::NeedsLogin).await?;
                return Err(AuthError::SessionExpired);
            }
            // Network, 429, 5xx …: tokens and status stay untouched.
            Err(e) => return Err(e),
        };
        // Save a new refresh token immediately: if a later step fails, the old one may
        // already be spent.
        if let Some(new_refresh) = ms.refresh_token.clone() {
            let (store, id) = (self.store.clone(), account_id.to_string());
            blocking(move || store.save(&id, TokenKind::MicrosoftRefresh, &new_refresh)).await?;
        }
        let clock = self.clock.clone();
        let result = match self.client.chain_from_ms(ms, &cancel, move || clock(), &|_| {}).await {
            Ok(r) => r,
            Err(e @ (AuthError::GameNotOwned | AuthError::ProfileMissing)) => {
                // Not (any more) allowed to play: no offline start from now on.
                let id = account_id.to_string();
                self.edit(move |file, _| {
                    if let Some(a) = file.get_mut(&id) {
                        a.last_verified_at = None;
                    }
                    Ok(())
                })
                .await?;
                return Err(e);
            }
            Err(e) => return Err(e),
        };
        if result.profile.id != account.mc_uuid {
            // The refresh token belongs to another Minecraft account: never mix them up.
            self.set_status(account_id, AccountStatus::NeedsLogin).await?;
            return Err(AuthError::SessionExpired);
        }

        let (id, now) = (account_id.to_string(), self.now());
        let r = result.clone();
        let account = self
            .edit(move |file, store| {
                store.save(&id, TokenKind::MinecraftAccess, &r.mc_access_token)?;
                let a = file.get_mut(&id).ok_or(AuthError::AccountNotFound)?;
                a.name = r.profile.name.clone();
                a.skin_url = r.profile.skin_url.clone();
                a.skin_model = r.profile.skin_model;
                a.cape_url = r.profile.cape_url.clone();
                a.token_expires_at = (!store.volatile_fallback()).then_some(r.mc_expires_at);
                a.last_verified_at = Some(now);
                a.status = AccountStatus::Ready;
                Ok(a.clone())
            })
            .await?;
        self.remember_expiry(&account, result.mc_expires_at);
        Ok(Session { xuid: result.xuid, account, access_token: result.mc_access_token, offline: false })
    }

    /// Session for the game start. With `allow_offline`, a temporary outage falls back to
    /// an offline session, but only for an account verified online before (never after
    /// `GAME_NOT_OWNED` or `SESSION_EXPIRED`). The saved name and UUID are used.
    pub async fn launch_session(&self, account_id: &str, allow_offline: bool) -> AuthResult<Session> {
        match self.session(account_id).await {
            Ok(s) => {
                self.mark_used(account_id).await;
                Ok(s)
            }
            Err(e) if allow_offline && e.is_transient() => {
                let (path, store, id, now) =
                    (self.path.clone(), self.store.clone(), account_id.to_string(), self.now());
                let (account, cached) = blocking(move || {
                    let file = AccountsFile::load_or_recover(&path, now)?;
                    let a = file.get(&id).cloned().ok_or(AuthError::AccountNotFound)?;
                    Ok((a, store.load(&id, TokenKind::MinecraftAccess)?))
                })
                .await?;
                if !may_play_offline(&account) {
                    return Err(e);
                }
                // The game needs some token argument; online services will reject it anyway.
                let token = cached.unwrap_or_else(|| Secret::new("offline"));
                Ok(Session { xuid: None, account, access_token: token, offline: true })
            }
            Err(e) => Err(e),
        }
    }

    async fn mark_used(&self, id: &str) {
        let (id, now) = (id.to_string(), self.now());
        let _ = self
            .edit(move |file, _| {
                if let Some(a) = file.get_mut(&id) {
                    a.last_used_at = Some(now);
                }
                Ok(())
            })
            .await;
    }

    /// Which account starts an instance: the instance's fixed account, otherwise the active
    /// one. A removed fixed account is reported (the UI asks), never silently replaced.
    pub async fn resolve_launch_account(&self, instance_account: Option<&str>) -> AuthResult<Account> {
        let file = self.list().await?;
        match instance_account {
            Some(id) => file.get(id).cloned().ok_or(AuthError::InstanceAccountMissing),
            None => file.active_account().cloned().ok_or(AuthError::NoAccount),
        }
    }

    pub async fn set_active(&self, id: &str) -> AuthResult<()> {
        let id = id.to_string();
        self.edit(move |file, _| file.set_active(&id)).await
    }

    /// Removes an account: keychain entries and local data. Signs out of this launcher only.
    /// What the keychain does not let go of right now is deleted later (see [`Self::edit`]).
    pub async fn remove(&self, id: &str) -> AuthResult<()> {
        let lock = self.account_lock(id);
        let _guard = lock.lock().await;
        let id = id.to_string();
        self.edit(move |file, store| {
            if !file.remove(&id) {
                return Err(AuthError::AccountNotFound);
            }
            if forget(store, &id).is_err() || store.volatile_fallback() {
                file.removed.push(id);
            }
            Ok(())
        })
        .await
    }

    /// Refreshes every account in the background (app start). Errors only change statuses.
    pub async fn refresh_all(&self) -> usize {
        let Ok(file) = self.list().await else { return 0 };
        if !file.removed.is_empty() {
            let _ = self.edit(|_, _| Ok(())).await;
        }
        let mut ok = 0;
        for a in file.accounts.iter().filter(|a| a.status == AccountStatus::Ready) {
            if self.session(&a.id).await.is_ok() {
                ok += 1;
            }
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_minute_limit() {
        assert!(!token_usable(None, 0));
        assert!(!token_usable(Some(1000), 1000 - MIN_TOKEN_VALIDITY_SECS));
        assert!(token_usable(Some(1000), 1000 - MIN_TOKEN_VALIDITY_SECS - 1));
        assert!(unix_now() > 1_700_000_000);
    }
}
