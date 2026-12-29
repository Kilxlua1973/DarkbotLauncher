//! Tauri-Befehle für Versionen und Downloads. Logik liegt in `dbl-download`.

use std::sync::Arc;
use std::time::Duration;

use dbl_core::paths::DataDirs;
use dbl_download::install::Installer;
use dbl_download::manifest::VersionType;
use dbl_download::{Cancel, DownloadError, Downloader, Options, Progress};
use dbl_java::{JavaError, JavaManager, JavaRequirement, JavaRuntime};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::watch;

/// Name des Ereignisses, über das die Oberfläche den Fortschritt bekommt.
pub const PROGRESS_EVENT: &str = "download-progress";
/// Sent once when an install run ends (success, error or cancel), so a UI that was reloaded
/// meanwhile knows the run is over.
pub const FINISHED_EVENT: &str = "download-finished";

pub struct DownloadsState {
    installer: Result<Arc<Installer>, String>,
    java: Result<Arc<JavaManager>, String>,
    /// Nur ein Installationslauf gleichzeitig.
    busy: tokio::sync::Mutex<()>,
    cancel: std::sync::Mutex<Option<Cancel>>,
}

impl DownloadsState {
    pub fn new(dirs: DataDirs) -> Self {
        let installer = Downloader::default_client(true)
            .map(|c| Arc::new(Installer::new(c, dirs.clone())))
            .map_err(|e| e.to_string());
        let java = JavaManager::new(dirs).map(Arc::new).map_err(|e| e.to_string());
        Self { installer, java, busy: tokio::sync::Mutex::new(()), cancel: std::sync::Mutex::new(None) }
    }

    fn installer(&self) -> Result<Arc<Installer>, CommandError> {
        self.installer.clone().map_err(|message| CommandError { code: "error", message })
    }

    pub fn is_busy(&self) -> bool {
        self.busy.try_lock().is_err()
    }

    /// The download lock, if free right now (held while e.g. the cache is emptied).
    pub fn try_busy(&self) -> Option<tokio::sync::MutexGuard<'_, ()>> {
        self.busy.try_lock().ok()
    }

    /// The download lock (one install run at a time). A game start waits for it during its
    /// Java phase, so no install writes into the same Java folder at the same time.
    pub async fn busy_wait(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.busy.lock().await
    }

    pub fn java(&self) -> Result<Arc<JavaManager>, CommandError> {
        self.java.clone().map_err(|message| CommandError { code: "error", message })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl From<JavaError> for CommandError {
    fn from(e: JavaError) -> Self {
        let code = match e.code() {
            "CANCELLED" => "cancelled",
            "NETWORK_OFFLINE" => "network",
            "JAVA_UNAVAILABLE" => "java_unavailable",
            "JAVA_UNSAFE" => "java_unsafe",
            "JAVA_NOT_FOUND" => "java_not_found",
            "JAVA_BROKEN" => "java_broken",
            "JAVA_IO" => "java_io",
            _ => "java_download_failed",
        };
        Self { code, message: e.to_string() }
    }
}

impl From<DownloadError> for CommandError {
    fn from(e: DownloadError) -> Self {
        // Bei Sammelfehlern zählt die erste eigentliche Ursache (z. B. „network“).
        let code = match e.root() {
            DownloadError::Network { .. } => "network",
            DownloadError::Cancelled => "cancelled",
            DownloadError::UnknownVersion(_) => "unknown_version",
            _ => "error",
        };
        Self { code, message: e.to_string() }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    id: String,
    kind: &'static str,
    release_time: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionsView {
    latest_release: String,
    versions: Vec<VersionView>,
}

fn kind_name(k: VersionType) -> &'static str {
    match k {
        VersionType::Release => "release",
        VersionType::Snapshot => "snapshot",
        VersionType::OldBeta => "old_beta",
        VersionType::OldAlpha => "old_alpha",
        VersionType::Other => "other",
    }
}

#[tauri::command]
pub async fn versions_list(
    state: State<'_, DownloadsState>,
    snapshots: bool,
    old: bool,
) -> Result<VersionsView, CommandError> {
    let manifest = state.installer()?.manifest().await?;
    let versions = manifest
        .filtered(snapshots, old)
        .into_iter()
        .map(|v| VersionView { id: v.id.clone(), kind: kind_name(v.kind), release_time: v.release_time.clone() })
        .collect();
    Ok(VersionsView { latest_release: manifest.latest.release, versions })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallView {
    version: String,
    java_major: Option<u32>,
    /// The Java that is ready for this version.
    java: Option<JavaView>,
    downloaded: usize,
    skipped: usize,
    bytes: u64,
}

/// Installiert (oder repariert) eine Version. Fortschritt kommt als Ereignis
/// [`PROGRESS_EVENT`], höchstens etwa alle 150 ms, damit die Oberfläche flüssig bleibt.
#[tauri::command]
pub async fn version_install(
    app: AppHandle,
    state: State<'_, DownloadsState>,
    version: String,
) -> Result<InstallView, CommandError> {
    let installer = state.installer()?;
    let java = state.java()?;
    let guard = state
        .busy
        .try_lock()
        .map_err(|_| CommandError { code: "busy", message: "Es läuft schon ein Download.".into() })?;
    let cancel = Cancel::default();
    if let Ok(mut slot) = state.cancel.lock() {
        *slot = Some(cancel.clone());
    }

    let result = run_install(&app, &installer, &java, &version, cancel).await;
    if let Ok(mut slot) = state.cancel.lock() {
        *slot = None;
    }
    drop(guard); // free first, so a click right after the event is not "busy"
    let _ = app.emit(FINISHED_EVENT, ());
    result
}

async fn run_install(
    app: &AppHandle,
    installer: &Installer,
    java: &JavaManager,
    version: &str,
    cancel: Cancel,
) -> Result<InstallView, CommandError> {
    let opts = download_options(app);
    let (tx, forward) = forward_progress(app, "game");
    let result = installer.install(version, opts.clone(), tx, cancel.clone()).await;
    let _ = forward.await;
    let s = result?;

    // Then the matching Java (already installed → only checked, no download).
    let req = JavaRequirement::from_version_json(s.java.as_ref());
    let (tx, forward) = forward_progress(app, "java");
    let runtime = java.ensure(&req, opts, tx, cancel, true).await;
    let _ = forward.await;
    let runtime = runtime?;

    Ok(InstallView {
        version: s.version,
        java_major: s.java.map(|j| j.major_version),
        java: Some(JavaView::from(&runtime)),
        downloaded: s.downloaded,
        skipped: s.skipped,
        bytes: s.bytes,
    })
}

/// Parallel downloads and speed limit from the settings.
pub fn download_options(app: &AppHandle) -> Options {
    let mut o = Options::default();
    if let Some(s) = tauri::Manager::try_state::<crate::settings::SettingsState>(app) {
        let d = s.get().downloads;
        o.parallel = usize::from(d.parallel).clamp(1, 32);
        o.speed_limit = d.speed_limit_kbps.filter(|k| *k > 0).map(|k| u64::from(k) * 1024);
    }
    o
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PhaseProgress {
    /// `game` or `java`
    phase: &'static str,
    #[serde(flatten)]
    progress: Progress,
}

/// Sends the progress as event [`PROGRESS_EVENT`], at most about every 150 ms.
fn forward_progress(
    app: &AppHandle,
    phase: &'static str,
) -> (watch::Sender<Progress>, tauri::async_runtime::JoinHandle<()>) {
    let (tx, mut rx) = watch::channel(Progress::default());
    let emitter = app.clone();
    let handle = tauri::async_runtime::spawn(async move {
        let _ = emitter.emit(PROGRESS_EVENT, PhaseProgress { phase, progress: Progress::default() });
        while rx.changed().await.is_ok() {
            let progress = rx.borrow_and_update().clone();
            let _ = emitter.emit(PROGRESS_EVENT, PhaseProgress { phase, progress });
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        // Letzten Stand immer schicken (100 %).
        let progress = rx.borrow().clone();
        let _ = emitter.emit(PROGRESS_EVENT, PhaseProgress { phase, progress });
    });
    (tx, handle)
}

/// A Java runtime as the UI sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaView {
    pub major: u32,
    pub version: String,
    /// `mojang`, `adoptium`, `system` or `custom`
    pub source: &'static str,
    pub path: String,
}

impl From<&JavaRuntime> for JavaView {
    fn from(r: &JavaRuntime) -> Self {
        let source = match r.source {
            dbl_java::RuntimeSource::Mojang { .. } => "mojang",
            dbl_java::RuntimeSource::Adoptium => "adoptium",
            dbl_java::RuntimeSource::System => "system",
            dbl_java::RuntimeSource::Custom => "custom",
        };
        Self { major: r.major, version: r.version.clone(), source, path: r.java.display().to_string() }
    }
}

#[tauri::command]
pub async fn version_install_cancel(state: State<'_, DownloadsState>) -> Result<(), CommandError> {
    if let Some(c) = state.cancel.lock().ok().and_then(|slot| slot.clone()) {
        c.cancel();
    }
    Ok(())
}
