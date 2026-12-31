//! Tauri commands and events for accounts. Only wiring; the tested logic lives in `dbl-auth`.
//!
//! Commands answer immediately; a running login reports through events that carry its
//! `attemptId`, so the UI can ignore events of an older attempt:
//!
//! - `auth-progress`  { attemptId, step }
//! - `auth-url`       { attemptId, url }            (for "Open browser again" / "Copy link")
//! - `auth-browser-failed` { attemptId }
//! - `auth-finished`  { attemptId, account }        (AccountSummary, no tokens)
//! - `auth-failed`    { attemptId, code, retryable, detail }
//! - `accounts-changed`

use std::path::PathBuf;
use std::sync::Arc;

use dbl_auth::service::unix_now;
use dbl_auth::store::AnyStore;
use dbl_auth::{AccountService, AccountSummary, AuthClient, AuthError, CancelToken, LoginEvent, Step};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::OnceCell;

use crate::keychain::Keychain;
use crate::shell::show_main;

type Service = AccountService<Arc<AnyStore>>;

/// The running login (at most one).
struct Attempt {
    id: String,
    cancel: CancelToken,
    /// What "Open browser again" opens (sign-in URL or the device code page).
    url: Option<String>,
}

pub struct AccountsState {
    accounts_path: PathBuf,
    keychain: Arc<Keychain>,
    service: OnceCell<Result<Arc<Service>, CommandError>>,
    attempt: std::sync::Mutex<Option<Attempt>>,
}

impl AccountsState {
    pub fn new(accounts_path: PathBuf, keychain: Arc<Keychain>) -> Self {
        Self { accounts_path, keychain, service: OnceCell::new(), attempt: std::sync::Mutex::new(None) }
    }

    /// Session for a game start: the instance's fixed account or the active one, with the
    /// offline fallback for accounts verified before. The token stays in Rust.
    pub(crate) async fn launch_session(
        &self,
        app: &AppHandle,
        instance_account: Option<&str>,
    ) -> Result<dbl_auth::session::Session, CommandError> {
        let (service, _) = self.service().await?;
        let account = service.resolve_launch_account(instance_account).await?;
        let session = service.launch_session(&account.id, true).await;
        emit_accounts_changed(app);
        Ok(session?)
    }

    /// The accounts without tokens, for the menu in the game.
    pub(crate) async fn summaries(&self) -> Result<Vec<AccountSummary>, CommandError> {
        Ok(self.service().await?.0.summaries().await?)
    }

    /// Session for switching to this account while the game runs. Without an answer from
    /// Microsoft there is none: with an old token every server would turn the player away.
    pub(crate) async fn switch_session(
        &self,
        app: &AppHandle,
        account_id: &str,
    ) -> Result<dbl_auth::session::Session, CommandError> {
        let (service, _) = self.service().await?;
        let session = service.launch_session(account_id, false).await;
        emit_accounts_changed(app);
        Ok(session?)
    }

    /// Skin and capes of an account, after `change` if there is one.
    pub(crate) async fn wardrobe(
        &self,
        app: &AppHandle,
        account_id: &str,
        change: Option<dbl_auth::wardrobe::Change>,
    ) -> Result<dbl_auth::wardrobe::Wardrobe, CommandError> {
        let (service, _) = self.service().await?;
        let found = service.wardrobe(account_id, change).await;
        emit_accounts_changed(app);
        Ok(found?)
    }

    /// The service, created on first use, and whether logins are kept: the keychain can come back.
    async fn service(&self) -> Result<(Arc<Service>, bool), CommandError> {
        let store = self.keychain.store().await.map_err(CommandError::from)?;
        let persistent = store.persistent();
        let build = || async {
            let client = AuthClient::official().map_err(CommandError::from)?;
            Ok(Arc::new(AccountService::new(client, store, self.accounts_path.clone())))
        };
        Ok((self.service.get_or_init(build).await.clone()?, persistent))
    }

    /// Replaces a running login with a new one (cancelling the old one cleanly).
    fn begin_attempt(&self, url: Option<String>) -> (String, CancelToken) {
        let id = uuid_like();
        let cancel = CancelToken::new();
        if let Ok(mut slot) = self.attempt.lock() {
            if let Some(old) = slot.take() {
                old.cancel.cancel();
            }
            *slot = Some(Attempt { id: id.clone(), cancel: cancel.clone(), url });
        }
        (id, cancel)
    }

    fn set_attempt_url(&self, id: &str, url: String) {
        if let Ok(mut slot) = self.attempt.lock() {
            if let Some(a) = slot.as_mut().filter(|a| a.id == id) {
                a.url = Some(url);
            }
        }
    }

    fn end_attempt(&self, id: &str) {
        if let Ok(mut slot) = self.attempt.lock() {
            if slot.as_ref().is_some_and(|a| a.id == id) {
                *slot = None;
            }
        }
    }
}

fn uuid_like() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Error for the UI: stable code (translated there), retry flag, safe detail.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub(crate) code: &'static str,
    pub(crate) message: String,
    retryable: bool,
    detail: Option<String>,
}

impl CommandError {
    fn other(message: String) -> Self {
        Self { code: "UNKNOWN_ERROR", message, retryable: true, detail: None }
    }
}

impl From<AuthError> for CommandError {
    fn from(e: AuthError) -> Self {
        Self { code: e.code(), message: e.to_string(), retryable: e.retryable(), detail: e.detail() }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent<'a> {
    attempt_id: &'a str,
    step: Step,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UrlEvent<'a> {
    attempt_id: &'a str,
    url: &'a str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AttemptEvent<'a> {
    attempt_id: &'a str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FinishedEvent<'a> {
    attempt_id: &'a str,
    account: AccountSummary,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FailedEvent<'a> {
    attempt_id: &'a str,
    #[serde(flatten)]
    error: CommandError,
}

pub(crate) fn emit_accounts_changed(app: &AppHandle) {
    let _ = app.emit("accounts-changed", ());
}

/// Reports the end of a login attempt to the UI.
fn finish(app: &AppHandle, attempt_id: &str, result: Result<dbl_core::account::Account, AuthError>) {
    match result {
        Ok(account) => {
            log::info!("Anmeldung mit Microsoft: fertig");
            let summary = AccountSummary::from_account(&account, Some(account.id.as_str()));
            let _ = app.emit("auth-finished", FinishedEvent { attempt_id, account: summary });
            emit_accounts_changed(app);
        }
        Err(e) => {
            let error = CommandError::from(e);
            log::info!("Anmeldung mit Microsoft: {} ({})", error.code, error.detail.as_deref().unwrap_or("-"));
            let _ = app.emit("auth-failed", FailedEvent { attempt_id, error });
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountsView {
    /// Are logins kept across restarts (keychain available)?
    persistent: bool,
    accounts: Vec<AccountSummary>,
}

#[tauri::command]
pub async fn accounts_list(state: State<'_, AccountsState>) -> Result<AccountsView, CommandError> {
    let (service, persistent) = state.service().await?;
    Ok(AccountsView { persistent, accounts: service.summaries().await? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserLoginStarted {
    attempt_id: String,
}

/// Starts the browser login and returns at once. A second call replaces the running one.
#[tauri::command]
pub async fn account_login_browser(
    app: AppHandle,
    state: State<'_, AccountsState>,
) -> Result<BrowserLoginStarted, CommandError> {
    let (service, _) = state.service().await?;
    let (attempt_id, cancel) = state.begin_attempt(None);
    let id = attempt_id.clone();
    tauri::async_runtime::spawn(async move {
        let a = app.clone();
        let id2 = id.clone();
        let on_event = move |e: LoginEvent| match e {
            LoginEvent::Step(step) => {
                if step == Step::XboxLive {
                    // The browser step is over: show the launcher again.
                    show_main(&a);
                }
                let _ = a.emit("auth-progress", ProgressEvent { attempt_id: &id2, step });
            }
            LoginEvent::AuthorizeUrl(url) => {
                a.state::<AccountsState>().set_attempt_url(&id2, url.clone());
                let _ = a.emit("auth-url", UrlEvent { attempt_id: &id2, url: &url });
            }
            LoginEvent::BrowserOpenFailed => {
                let _ = a.emit("auth-browser-failed", AttemptEvent { attempt_id: &id2 });
            }
        };
        let opener = app.clone();
        let result = service
            .login_browser(&cancel, &on_event, move |url| {
                opener.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
            })
            .await;
        app.state::<AccountsState>().end_attempt(&id);
        finish(&app, &id, result);
    });
    Ok(BrowserLoginStarted { attempt_id })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLoginStarted {
    attempt_id: String,
    user_code: String,
    verification_uri: String,
    /// Unix seconds.
    expires_at: i64,
}

/// Starts the device code login ("Sign in with a code").
#[tauri::command]
pub async fn account_login_device(
    app: AppHandle,
    state: State<'_, AccountsState>,
) -> Result<DeviceLoginStarted, CommandError> {
    let (service, _) = state.service().await?;
    let (attempt_id, cancel) = state.begin_attempt(None);
    let device = match service.login_device_start(&cancel).await {
        Ok(d) => d,
        Err(e) => {
            state.end_attempt(&attempt_id);
            return Err(e.into());
        }
    };
    state.set_attempt_url(&attempt_id, device.verification_uri.clone());
    let started = DeviceLoginStarted {
        attempt_id: attempt_id.clone(),
        user_code: device.user_code.clone(),
        verification_uri: device.verification_uri.clone(),
        expires_at: unix_now().saturating_add(i64::try_from(device.expires_in).unwrap_or(900)),
    };
    let id = attempt_id;
    tauri::async_runtime::spawn(async move {
        let a = app.clone();
        let id2 = id.clone();
        let on_event = move |e: LoginEvent| {
            if let LoginEvent::Step(step) = e {
                let _ = a.emit("auth-progress", ProgressEvent { attempt_id: &id2, step });
            }
        };
        let result = service.login_device_finish(&device, &cancel, &on_event).await;
        app.state::<AccountsState>().end_attempt(&id);
        if result.is_ok() {
            show_main(&app);
        }
        finish(&app, &id, result);
    });
    Ok(started)
}

/// Cancels a running login. Unknown or finished attempts are ignored.
#[tauri::command]
pub async fn account_login_cancel(state: State<'_, AccountsState>, attempt_id: String) -> Result<(), CommandError> {
    if let Ok(slot) = state.attempt.lock() {
        if let Some(a) = slot.as_ref().filter(|a| a.id == attempt_id) {
            a.cancel.cancel();
        }
    }
    Ok(())
}

/// "Open browser again": opens the sign-in page (or the device code page) once more.
#[tauri::command]
pub async fn account_login_open_browser(
    app: AppHandle,
    state: State<'_, AccountsState>,
    attempt_id: String,
) -> Result<(), CommandError> {
    let url = state
        .attempt
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().filter(|a| a.id == attempt_id).and_then(|a| a.url.clone()));
    let Some(url) = url else { return Err(AuthError::LoginCancelled.into()) };
    app.opener().open_url(url, None::<&str>).map_err(|e| AuthError::BrowserOpenFailed(e.to_string()).into())
}

/// Opens one of a few fixed official help pages (never an address from the UI).
#[tauri::command]
pub async fn account_open_help(app: AppHandle, page: String) -> Result<(), CommandError> {
    let url = match page.as_str() {
        // Create an Xbox profile / complete age verification
        "xbox_profile" => "https://www.xbox.com/live",
        // Add a child account to a Microsoft family
        "family" => "https://account.microsoft.com/family",
        // Official Minecraft launcher download (to choose a player name)
        "minecraft_launcher" => "https://www.minecraft.net/download",
        _ => return Err(CommandError::other("unbekannte Seite".into())),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| AuthError::BrowserOpenFailed(e.to_string()).into())
}

/// Makes sure the account has a valid session (refreshes if needed). Returns only the
/// safe summary; the token never leaves Rust.
#[tauri::command]
pub async fn account_refresh(
    app: AppHandle,
    state: State<'_, AccountsState>,
    account_id: String,
) -> Result<AccountSummary, CommandError> {
    let (service, _) = state.service().await?;
    let result = service.session(&account_id).await;
    emit_accounts_changed(&app);
    let session = result?;
    let active = service.list().await?.active;
    Ok(AccountSummary::from_account(&session.account, active.as_deref()))
}

#[tauri::command]
pub async fn account_set_active(
    app: AppHandle,
    state: State<'_, AccountsState>,
    account_id: String,
) -> Result<(), CommandError> {
    let (service, _) = state.service().await?;
    service.set_active(&account_id).await?;
    emit_accounts_changed(&app);
    Ok(())
}

/// Removes an account from this launcher (keychain entries and local data). The Microsoft
/// account itself is not affected.
#[tauri::command]
pub async fn account_remove(
    app: AppHandle,
    state: State<'_, AccountsState>,
    account_id: String,
) -> Result<(), CommandError> {
    let (service, _) = state.service().await?;
    service.remove(&account_id).await?;
    emit_accounts_changed(&app);
    Ok(())
}

/// App start: show saved accounts immediately (UI), refresh them in the background.
pub fn refresh_in_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AccountsState>();
        if let Ok((service, _)) = state.service().await {
            service.refresh_all().await;
            emit_accounts_changed(&app);
        }
    });
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use dbl_auth::store::{MemoryStore, TokenStore};

    use super::*;

    #[tokio::test]
    async fn a_keychain_that_comes_back_is_noticed_without_a_restart() {
        let open = Arc::new(AtomicBool::new(false));
        let unlocked = open.clone();
        let locked = || AuthError::KeychainUnavailable("locked".into());
        let probe = move || unlocked.load(Ordering::SeqCst).then_some(()).ok_or_else(locked);
        let keychain = Arc::new(Keychain::default());
        let store = keychain.open(MemoryStore::default(), probe).await.unwrap();
        let state = AccountsState::new(PathBuf::from("accounts.json"), keychain);
        assert!(!state.service().await.unwrap().1);
        open.store(true, Ordering::SeqCst);
        store.recheck().unwrap();
        assert!(state.service().await.unwrap().1);
    }

    /// There is no real window in a test, so this looks at the source: in the tray the window is hidden,
    /// and focusing it alone does not bring it back.
    #[test]
    fn a_finished_sign_in_brings_the_window_back_from_the_tray() {
        let flows = include_str!("accounts.rs").split("mod tests").next().unwrap();
        assert_eq!(flows.matches("show_main(&").count(), 2);
        assert!(!flows.contains("set_focus"));
    }
}
