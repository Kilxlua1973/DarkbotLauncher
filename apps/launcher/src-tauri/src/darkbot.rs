//! Befehle und Ereignisse des DarkBot-Kontos. Hier steht nur Verdrahtung, die geprüfte Arbeit macht
//! `dbl-darkbot`. Tokens und Vorgänge verlassen Rust nie.
//!
//! Jeder Befehl der Anmeldung antwortet mit dem nächsten Schritt. Auf die Bestätigung im Browser oder
//! auf einem bekannten Gerät wartet der Launcher im Hintergrund und meldet sich dann selbst:
//!
//! - `darkbot-login`         { attemptId, step }     nächster Schritt
//! - `darkbot-login-failed`  { attemptId, code, … }  dieser Versuch ist vorbei (nicht bei Abbruch)
//! - `darkbot-changed`                               Konto hat sich geändert: `darkbot_state` neu lesen

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use dbl_auth::store::AnyStore;
use dbl_auth::Secret;
use dbl_darkbot::view::{Device, MessagePage};
use dbl_darkbot::{
    config, AccountState, DarkbotClient, DarkbotError, DarkbotResult, DarkbotService, DeviceEnded, LoggedOut,
    LoginStep, LoginUpdate, Overview, Problem,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::OnceCell;

use crate::accounts::emit_accounts_changed;
use crate::keychain::Keychain;
use crate::shell::show_main;

type Service = DarkbotService<Arc<AnyStore>>;

pub struct DarkbotState {
    path: PathBuf,
    keychain: Arc<Keychain>,
    service: OnceCell<Arc<Service>>,
}

impl DarkbotState {
    pub fn new(path: PathBuf, keychain: Arc<Keychain>) -> Self {
        Self { path, keychain, service: OnceCell::new() }
    }

    /// Der Dienst, beim ersten Gebrauch angelegt.
    async fn service(&self, app: &AppHandle) -> DarkbotResult<Arc<Service>> {
        let build = || async {
            let app = app.clone();
            let changed = Arc::new(move || {
                let _ = app.emit("darkbot-changed", ());
            });
            let store = self.keychain.store().await?;
            Ok(Arc::new(DarkbotService::new(DarkbotClient::official()?, store, self.path.clone(), changed)))
        };
        self.service.get_or_try_init(build).await.cloned()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LoginFailed<'a> {
    attempt_id: &'a str,
    #[serde(flatten)]
    problem: Problem,
}

fn open_url(app: &AppHandle, url: &str) -> Result<(), String> {
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Begleitet den Versuch im Hintergrund weiter: Der nächste Schritt kann außerhalb des Launchers
/// passieren, und irgendwann ist die Zeit um.
fn follow(app: AppHandle, service: Arc<Service>, update: LoginUpdate) -> LoginUpdate {
    if update.step.waits() {
        let id = update.attempt_id.clone();
        tauri::async_runtime::spawn(async move {
            let on_step = |update: LoginUpdate| {
                if !matches!(update.step, LoginStep::Browser { .. }) {
                    // Im Browser ist alles getan, hier geht es weiter. Das Fenster kann im Tray liegen.
                    show_main(&app);
                }
                let _ = app.emit("darkbot-login", update);
            };
            match service.login_wait(&id, &on_step).await {
                Ok(()) | Err(DarkbotError::Cancelled) => {}
                Err(e) => {
                    log::info!("DarkBot-Anmeldung beendet: {}", e.code());
                    let _ = app.emit("darkbot-login-failed", LoginFailed { attempt_id: &id, problem: e.into() });
                }
            }
        });
    }
    update
}

/// Was der Launcher ohne Rückfrage weiß: Konto, zuletzt bestätigte Angaben, laufende Anmeldung.
#[tauri::command]
pub async fn darkbot_state(app: AppHandle, state: State<'_, DarkbotState>) -> Result<AccountState, Problem> {
    Ok(state.service(&app).await?.state().await?)
}

/// Anmelden, Weg A: im Browser bestätigen. Ein laufender Versuch wird ersetzt.
#[tauri::command]
pub async fn darkbot_login_browser(app: AppHandle, state: State<'_, DarkbotState>) -> Result<LoginUpdate, Problem> {
    let service = state.service(&app).await?;
    let update = service.login_browser(|url| open_url(&app, url)).await?;
    Ok(follow(app, service, update))
}

/// Anmelden, Weg B: Code aus dem Bot-Befehl `\login`. Ohne `consent` wird nichts gesendet.
#[tauri::command]
pub async fn darkbot_login_code(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    code: String,
    consent: bool,
) -> Result<LoginUpdate, Problem> {
    let service = state.service(&app).await?;
    let update = service.login_code(&code, consent).await?;
    Ok(follow(app, service, update))
}

/// Zweiter Schritt: Passwort oder Code.
#[tauri::command]
pub async fn darkbot_login_second(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    attempt_id: String,
    input: String,
) -> Result<LoginUpdate, Problem> {
    let service = state.service(&app).await?;
    let update = service.login_second(&attempt_id, &Secret::new(input)).await?;
    Ok(follow(app, service, update))
}

/// „Ja, das bin ich“: erst jetzt wird gespeichert.
#[tauri::command]
pub async fn darkbot_login_confirm(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    attempt_id: String,
) -> Result<(), Problem> {
    Ok(state.service(&app).await?.login_confirm(&attempt_id).await?)
}

/// „Abbrechen“ und „Nein, das bin ich nicht“. Ohne ID: was gerade läuft.
#[tauri::command]
pub async fn darkbot_login_cancel(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    attempt_id: Option<String>,
) -> Result<LoggedOut, Problem> {
    Ok(state.service(&app).await?.login_cancel(attempt_id.as_deref()).await)
}

/// „Browser noch einmal öffnen“.
#[tauri::command]
pub async fn darkbot_login_open_browser(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    attempt_id: String,
) -> Result<(), Problem> {
    let login = state.service(&app).await?.state().await?.login;
    match login.filter(|l| l.attempt_id == attempt_id).map(|l| l.step) {
        Some(LoginStep::Browser { url, .. }) => {
            open_url(&app, &url).map_err(|e| DarkbotError::BrowserOpenFailed(e).into())
        }
        _ => Err(DarkbotError::Cancelled.into()),
    }
}

/// Öffnet eine von wenigen festen DarkBot-Seiten, nie eine Adresse aus der Oberfläche.
#[tauri::command]
pub async fn darkbot_open_page(app: AppHandle, page: String) -> Result<(), Problem> {
    let url = config::page(&page).ok_or(DarkbotError::NotFound)?;
    open_url(&app, url).map_err(|e| DarkbotError::BrowserOpenFailed(e).into())
}

/// Meldet den Launcher vom DarkBot-Konto ab. `anyway`: auch, wenn der Schlüsselbund fehlt.
#[tauri::command]
pub async fn darkbot_logout(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    anyway: bool,
) -> Result<LoggedOut, Problem> {
    let done = state.service(&app).await?.logout(anyway).await;
    // Dabei kann der Schlüsselbund zurückgekommen sein, in dem auch die Minecraft-Konten liegen.
    emit_accounts_changed(&app);
    Ok(done?)
}

/// „Erneut versuchen“, wenn der Schlüsselbund fehlt: noch einmal nachsehen.
#[tauri::command]
pub async fn darkbot_keychain_retry(app: AppHandle, state: State<'_, DarkbotState>) -> Result<(), Problem> {
    state.service(&app).await?.retry_keychain().await?;
    // Die Minecraft-Konten liegen im selben Schlüsselbund.
    emit_accounts_changed(&app);
    Ok(())
}

/// Status, Konto, Plattformen und Bots, frisch von DarkBot. Was gerade fehlt, trägt seinen Grund selbst.
#[tauri::command]
pub async fn darkbot_overview(app: AppHandle, state: State<'_, DarkbotState>) -> Result<Overview, Problem> {
    Ok(state.service(&app).await?.overview().await)
}

/// Eine Seite Meldungen; `before` ist die ID der ältesten schon gezeigten.
#[tauri::command]
pub async fn darkbot_messages(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    before: Option<i64>,
) -> Result<MessagePage, Problem> {
    Ok(state.service(&app).await?.messages(before).await?)
}

/// Markiert Meldungen als gelesen (ohne `ids`: alle). Antwort: wie viele ungelesen bleiben.
#[tauri::command]
pub async fn darkbot_messages_read(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    ids: Option<Vec<i64>>,
) -> Result<u32, Problem> {
    Ok(state.service(&app).await?.messages_read(ids.as_deref()).await?)
}

/// Geräte, die am DarkBot-Konto angemeldet sind.
#[tauri::command]
pub async fn darkbot_devices(app: AppHandle, state: State<'_, DarkbotState>) -> Result<Vec<Device>, Problem> {
    Ok(state.service(&app).await?.devices().await?)
}

/// Meldet ein Gerät ab. War es dieser Launcher, ist er danach abgemeldet.
#[tauri::command]
pub async fn darkbot_device_end(
    app: AppHandle,
    state: State<'_, DarkbotState>,
    device_id: String,
) -> Result<DeviceEnded, Problem> {
    Ok(state.service(&app).await?.end_device(&device_id).await?)
}

/// Beim Start: Name und Rolle im Hintergrund bestätigen lassen. Ohne Konto geht nichts hinaus.
pub fn refresh_in_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<DarkbotState>();
        let Ok(service) = state.service(&app).await else { return };
        match service.profile().await {
            Ok(_) | Err(DarkbotError::SignedOut) => {}
            Err(e) => log::info!("DarkBot-Konto: {}", e.code()),
        }
    });
}

/// Vor dem Ende: Was dann weg ist, auch bei DarkBot abmelden, aber niemanden lange warten lassen.
pub async fn shut_down(app: &AppHandle) {
    let service = app.try_state::<DarkbotState>().and_then(|state| state.service.get().cloned());
    if let Some(service) = service {
        let _ = tokio::time::timeout(Duration::from_secs(3), service.shut_down()).await;
    }
}

pub fn on_run_event(app: &AppHandle, event: &RunEvent) {
    if let RunEvent::Exit = event {
        tauri::async_runtime::block_on(shut_down(app));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_attempt_tells_which_one_and_why() {
        let problem = DarkbotError::RateLimited { retry_after: Some(30) }.into();
        let v = serde_json::to_value(LoginFailed { attempt_id: "a", problem }).unwrap();
        assert_eq!((&v["attemptId"], &v["code"]), (&"a".into(), &"RATE_LIMITED".into()));
        assert_eq!((&v["retryAfter"], &v["retryable"]), (&30.into(), &true.into()));
    }

    /// Ein echtes Fenster und ein echtes Beenden gibt es im Test nicht, deshalb am Quelltext geprüft.
    fn body(source: &str, start: &str) -> String {
        source.lines().skip_while(|l| !l.starts_with(start)).take_while(|l| *l != "}").collect()
    }

    /// Im Tray ist das Fenster versteckt, und den Fokus zu setzen ändert daran nichts.
    #[test]
    fn the_next_step_brings_the_window_back_from_the_tray() {
        assert!(body(include_str!("darkbot.rs"), "fn follow(").contains("show_main(&app)"));
        assert!(body(include_str!("shell.rs"), "pub fn show_main(").contains(".show()"));
    }

    #[test]
    fn closing_the_launcher_ends_what_is_only_in_memory() {
        let end = body(include_str!("darkbot.rs"), "pub async fn shut_down(");
        assert!(end.contains("timeout(Duration::from_secs(3), service.shut_down())"));
        assert!(body(include_str!("darkbot.rs"), "pub fn on_run_event(").contains("block_on(shut_down(app))"));
        assert!(include_str!("lib.rs").contains("darkbot::on_run_event(handle, &event)"));
    }

    /// Unter Windows beendet das Update den Launcher sofort, `RunEvent::Exit` kommt dann nicht.
    #[test]
    fn an_update_on_windows_ends_it_too() {
        let install = body(include_str!("updater.rs"), "pub async fn update_install(");
        let (before, _) = install.split_once("    install(&app, true)").unwrap();
        assert!(before.contains("cfg!(windows)") && before.contains("darkbot::shut_down(&app).await"));
    }
}
