//! Launcher updates: check at start and every N minutes (settings), download in the
//! background, install when no game runs: at "Update" or when the launcher is closed.
//! Never restarts on its own.
//!
//! Only active in release builds that were given a public key and an update address
//! (`DBL_UPDATER_PUBKEY`, `DBL_UPDATE_URL`, set by the release workflow). Every update is
//! checked against that key (and its signed version) before it is installed.

use std::sync::Mutex;
use std::time::Duration;

use dbl_core::settings::{UpdateChannel, UpdateMode};
use serde::{Deserialize, Serialize};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::downloads::CommandError;
use crate::game::GameState;
use crate::settings::SettingsState;

pub const EVENT: &str = "update-status";
const PUBKEY: Option<&str> = option_env!("DBL_UPDATER_PUBKEY");
const URL: Option<&str> = option_env!("DBL_UPDATE_URL");
const URL_BETA: Option<&str> = option_env!("DBL_UPDATE_URL_BETA");
const NOTES_FILE: &str = "update-notes.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    /// Development build without key/address: no updates.
    Disabled,
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        notes: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Downloading {
        version: String,
        received: u64,
        total: Option<u64>,
    },
    /// Downloaded and checked; installs at "Update" or when the launcher closes.
    Ready {
        version: String,
        notes: Option<String>,
    },
    Error {
        message: String,
    },
}

pub struct UpdateState {
    status: Mutex<Status>,
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    /// One check at a time.
    busy: tokio::sync::Mutex<()>,
}

pub fn enabled() -> bool {
    PUBKEY.is_some_and(|k| !k.trim().is_empty()) && URL.is_some_and(|u| url::Url::parse(u).is_ok())
}

impl UpdateState {
    pub fn new() -> Self {
        let status = if enabled() { Status::Idle } else { Status::Disabled };
        Self { status: Mutex::new(status), ready: Mutex::new(None), busy: tokio::sync::Mutex::new(()) }
    }

    fn get(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or(Status::Idle)
    }
}

fn set(app: &AppHandle, status: Status) {
    match &status {
        Status::Ready { version, .. } => log::info!("Update {version} bereit"),
        Status::Error { message } => log::warn!("Update-Prüfung: {message}"),
        _ => {}
    }
    if let Some(state) = app.try_state::<UpdateState>() {
        if let Ok(mut s) = state.status.lock() {
            *s = status.clone();
        }
    }
    let _ = app.emit(EVENT, status);
}

/// The plugin, only when updates are configured for this build.
pub fn plugin() -> Option<TauriPlugin<Wry, tauri_plugin_updater::Config>> {
    let key = PUBKEY.filter(|_| enabled())?;
    Some(tauri_plugin_updater::Builder::new().pubkey(key.trim()).build())
}

fn endpoint(channel: UpdateChannel) -> Option<url::Url> {
    let raw = match channel {
        UpdateChannel::Beta => URL_BETA.or(URL),
        UpdateChannel::Stable => URL,
    }?;
    url::Url::parse(raw).ok().filter(|u| u.scheme() == "https")
}

fn game_running(app: &AppHandle) -> bool {
    app.try_state::<GameState>().is_some_and(|g| g.any_running())
}

/// Checks once; with `download`, loads an available update right away.
async fn check_once(app: &AppHandle, download: bool) -> Result<(), String> {
    let Some(state) = app.try_state::<UpdateState>() else { return Ok(()) };
    let Ok(_guard) = state.busy.try_lock() else { return Ok(()) };
    if matches!(state.get(), Status::Ready { .. } | Status::Disabled) {
        return Ok(());
    }
    let channel = app.try_state::<SettingsState>().map(|s| s.get().updates.channel).unwrap_or_default();
    let url = endpoint(channel).ok_or("keine Update-Adresse")?;
    set(app, Status::Checking);
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .timeout(Duration::from_secs(60))
        // A download may take as long as it needs, but not stand still: then it can be tried again.
        .configure_client(|client| client.read_timeout(Duration::from_secs(30)))
        .build()
        .map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        set(app, Status::UpToDate);
        return Ok(());
    };
    let (version, notes) = (update.version.clone(), update.body.clone());
    if !download {
        set(app, Status::Available { version, notes });
        return Ok(());
    }
    let mut received: u64 = 0;
    let mut last_emit = std::time::Instant::now();
    let a = app.clone();
    let v = version.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                received += chunk as u64;
                if last_emit.elapsed() > Duration::from_millis(500) {
                    last_emit = std::time::Instant::now();
                    set(&a, Status::Downloading { version: v.clone(), received, total });
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    // Checked against the key now, so a broken download is never offered.
    update.verify(&bytes).map_err(|e| e.to_string())?;
    if let Ok(mut r) = state.ready.lock() {
        *r = Some((update, bytes));
    }
    set(app, Status::Ready { version, notes });
    Ok(())
}

/// Background loop: first check right after the start, then every N minutes (settings).
pub fn start_background(app: AppHandle) {
    if !enabled() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            let updates = app.try_state::<SettingsState>().map(|s| s.get().updates).unwrap_or_default();
            if updates.mode != UpdateMode::Off {
                if let Err(message) = check_once(&app, updates.mode == UpdateMode::AutoInstall).await {
                    set(&app, Status::Error { message });
                }
            }
            tokio::time::sleep(Duration::from_secs(u64::from(updates.check_interval_min.clamp(5, 1440)) * 60)).await;
        }
    });
}

#[derive(Serialize, Deserialize)]
struct Notes {
    version: String,
    notes: Option<String>,
}

fn restart_marker(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.try_state::<GameState>().map(|g| g.data_root().join("restart-after-update"))
}

/// At start: was this a restart after an update? (Then `--launch` is ignored once.)
pub fn take_restart_marker(data_root: &std::path::Path) -> bool {
    let p = data_root.join("restart-after-update");
    let fresh = std::fs::metadata(&p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(600));
    let _ = std::fs::remove_file(&p);
    fresh
}

fn notes_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.try_state::<GameState>().map(|g| g.data_root().join(NOTES_FILE))
}

fn error(code: &'static str, message: impl Into<String>) -> CommandError {
    CommandError { code, message: message.into() }
}

fn has_ready(app: &AppHandle) -> bool {
    app.try_state::<UpdateState>().is_some_and(|s| s.ready.lock().is_ok_and(|r| r.is_some()))
}

/// Why no update can be installed right now.
fn check_install(app: &AppHandle, restart: bool) -> Result<(), CommandError> {
    if game_running(app) {
        return Err(error("UPDATE_GAME_RUNNING", "Erst das Spiel beenden."));
    }
    if restart && crate::import::is_running(app) {
        return Err(crate::import::busy_error());
    }
    if !has_ready(app) {
        return Err(error("UPDATE_FAILED", "Kein Update bereit."));
    }
    Ok(())
}

/// Installs a downloaded update. Windows starts the installer and the launcher ends; on
/// macOS/Linux the new version is in place and the launcher restarts (only when asked).
fn install(app: &AppHandle, restart: bool) -> Result<(), CommandError> {
    check_install(app, restart)?;
    let state = app.try_state::<UpdateState>().ok_or_else(|| error("UPDATE_FAILED", "kein Updater"))?;
    let taken = state.ready.lock().ok().and_then(|mut r| r.take());
    let Some((update, bytes)) = taken else { return Err(error("UPDATE_FAILED", "Kein Update bereit.")) };
    // Windows: the installer starts the launcher again only after "Update", never
    // after a normal close.
    let update = update.restart_after_install(restart);
    // What's new is shown once after the next start.
    if let Some(p) = notes_path(app) {
        let n = Notes { version: update.version.clone(), notes: update.body.clone() };
        if let Ok(json) = serde_json::to_string(&n) {
            let _ = std::fs::write(p, json);
        }
    }
    if restart {
        // The restarted launcher must not repeat a `--launch` from its first start.
        if let Some(p) = restart_marker(app) {
            let _ = std::fs::write(p, "1");
        }
    }
    if let Err(e) = update.install(&bytes) {
        // Not lost: stays ready for the next try (e.g. the admin prompt was cancelled).
        if let Ok(mut r) = state.ready.lock() {
            *r = Some((update, bytes));
        }
        if let Some(p) = restart_marker(app) {
            let _ = std::fs::remove_file(p);
        }
        log::warn!("Update-Installation: {e}");
        if restart && cfg!(windows) {
            // Just before the installer should have started, window and tray icon went away, and
            // DarkBot was signed out if that was only in memory.
            crate::shell::come_back(app);
            let _ = app.emit("darkbot-changed", ());
        }
        return Err(error("UPDATE_FAILED", e.to_string()));
    }
    if restart {
        app.restart();
    }
    Ok(())
}

/// When the launcher closes and an update is ready (no game running): install it now.
pub fn on_run_event(app: &AppHandle, event: &RunEvent) {
    if let RunEvent::Exit = event {
        if has_ready(app) {
            let _ = install(app, false);
        }
    }
}

#[tauri::command]
pub async fn update_status(state: tauri::State<'_, UpdateState>) -> Result<Status, CommandError> {
    Ok(state.get())
}

/// "Check now" and "Update". Without `download` a new version is only shown: the settings
/// promise that nothing is loaded before the player wants it, unless updates are automatic.
#[tauri::command]
pub async fn update_check(app: AppHandle, download: bool) -> Result<(), CommandError> {
    if !enabled() {
        return Err(CommandError {
            code: "UPDATE_DISABLED",
            message: "Updates gibt es nur in veröffentlichten Versionen.".into(),
        });
    }
    if let Err(message) = check_once(&app, download).await {
        set(&app, Status::Error { message: message.clone() });
        return Err(CommandError { code: "UPDATE_FAILED", message });
    }
    Ok(())
}

/// "Update", once everything is loaded.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), CommandError> {
    check_install(&app, true)?;
    if cfg!(windows) {
        // The launcher ends right after starting the installer, without `RunEvent::Exit`.
        crate::darkbot::shut_down(&app).await;
    }
    install(&app, true)
}

/// What's new after an update (once; then forgotten).
#[tauri::command]
pub async fn update_whats_new(app: AppHandle) -> Result<Option<String>, CommandError> {
    let Some(p) = notes_path(&app) else { return Ok(None) };
    let Ok(text) = std::fs::read_to_string(&p) else { return Ok(None) };
    let _ = std::fs::remove_file(&p);
    let Ok(n) = serde_json::from_str::<Notes>(&text) else { return Ok(None) };
    // Only if this version really is the one that was installed.
    Ok((n.version == app.package_info().version.to_string()).then(|| n.notes.unwrap_or_default()))
}
