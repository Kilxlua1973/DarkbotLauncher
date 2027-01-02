//! Tauri-Befehle für Versionen und Downloads. Logik liegt in `dbl-download`.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use dbl_core::instance::{Instance, Loader};
use dbl_core::paths::DataDirs;
use dbl_download::install::{InstallSummary, Installer};
use dbl_download::manifest::VersionType;
use dbl_download::{Cancel, DownloadError, Downloader, Options, Progress};
use dbl_java::{JavaError, JavaManager, JavaRequirement, JavaRuntime};
use dbl_loaders::{profile_id, LoaderClient, LoaderError, LoaderInstaller, LoaderKind, LoaderVersion};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::watch;

/// Name des Ereignisses, über das die Oberfläche den Fortschritt bekommt.
pub const PROGRESS_EVENT: &str = "download-progress";
/// Sent once when an install run ends (success, error or cancel), so a UI that was reloaded
/// meanwhile knows the run is over.
pub const FINISHED_EVENT: &str = "download-finished";

pub struct DownloadsState {
    dirs: DataDirs,
    installer: Result<Arc<Installer>, String>,
    java: Result<Arc<JavaManager>, String>,
    loaders: Result<Arc<LoaderClient>, String>,
    /// Nur ein Installationslauf gleichzeitig.
    busy: tokio::sync::Mutex<()>,
    cancel: std::sync::Mutex<Option<Cancel>>,
}

impl DownloadsState {
    pub fn new(dirs: DataDirs) -> Self {
        let installer = Downloader::default_client(true)
            .map(|c| Arc::new(Installer::new(c, dirs.clone())))
            .map_err(|e| e.to_string());
        let java = JavaManager::new(dirs.clone()).map(Arc::new).map_err(|e| e.to_string());
        let loaders = LoaderClient::new().map(Arc::new).map_err(|e| e.to_string());
        Self { dirs, installer, java, loaders, busy: tokio::sync::Mutex::new(()), cancel: std::sync::Mutex::new(None) }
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

    /// Runs `job` as the only download. The button "Cancel" in the window reaches it.
    pub async fn alone<T, F: Future<Output = Result<T, CommandError>>>(
        &self,
        app: &AppHandle,
        job: impl FnOnce(Cancel) -> F,
    ) -> Result<T, CommandError> {
        let busy = |_| CommandError { code: "busy", message: "Es läuft schon ein Download.".into() };
        let guard = self.busy.try_lock().map_err(busy)?;
        let cancel = Cancel::default();
        if let Ok(mut slot) = self.cancel.lock() {
            *slot = Some(cancel.clone());
        }
        let result = job(cancel).await;
        if let Ok(mut slot) = self.cancel.lock() {
            *slot = None;
        }
        drop(guard); // free first, so a click right after the event is not "busy"
        let _ = app.emit(FINISHED_EVENT, ());
        result
    }

    /// The download lock (one install run at a time). A game start waits for it during its
    /// Java phase, so no install writes into the same Java folder at the same time.
    pub async fn busy_wait(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.busy.lock().await
    }

    pub fn java(&self) -> Result<Arc<JavaManager>, CommandError> {
        self.java.clone().map_err(|message| CommandError { code: "error", message })
    }

    pub fn loaders(&self) -> Result<Arc<LoaderClient>, CommandError> {
        self.loaders.clone().map_err(|message| CommandError { code: "error", message })
    }
}

/// What an install run installs: a Minecraft version, or a mod loader on top of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Version(String),
    Loader { kind: LoaderKind, minecraft: String, version: String },
}

impl Target {
    /// What an instance needs. LiteLoader, OptiFine and the rest are not supported yet.
    pub fn of(inst: &Instance) -> Result<Self, CommandError> {
        let minecraft = inst.game.minecraft.clone();
        let loader =
            |kind, version: &String| Ok(Self::Loader { kind, minecraft: minecraft.clone(), version: version.clone() });
        match &inst.game.loader {
            Loader::Vanilla => Ok(Self::Version(minecraft.clone())),
            Loader::Fabric { version } => loader(LoaderKind::Fabric, version),
            Loader::Quilt { version } => loader(LoaderKind::Quilt, version),
            Loader::Forge { version } => loader(LoaderKind::Forge, version),
            Loader::NeoForge { version } => loader(LoaderKind::NeoForge, version),
            _ => Err(CommandError {
                code: "LOADER_UNSUPPORTED",
                message: "Dieser Modloader kommt später. Die Instanz kann noch nicht starten.".into(),
            }),
        }
    }

    /// The version id the game starts with (`versions/<id>/<id>.json`).
    pub fn version_id(&self) -> String {
        match self {
            Self::Version(v) => v.clone(),
            Self::Loader { kind, minecraft, version } => profile_id(*kind, minecraft, version),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

/// Writes into the launcher log what did not work, so the reason can still be found afterwards.
pub fn noted<T>(what: &str, result: Result<T, CommandError>) -> Result<T, CommandError> {
    result.inspect_err(|e| match e.code {
        "cancelled" => log::info!("{what}: abgebrochen"),
        code => log::warn!("{what}: {code} ({})", e.message),
    })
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

impl From<LoaderError> for CommandError {
    fn from(e: LoaderError) -> Self {
        Self { code: e.code(), message: e.to_string() }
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
    let manifest = noted("Versionsliste", async { Ok(state.installer()?.manifest().await?) }.await)?;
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
    install_locked(&app, &state, Target::Version(version)).await
}

/// Installs (or repairs) everything an instance needs: its version, its mod loader, Java.
#[tauri::command]
pub async fn instance_install(
    app: AppHandle,
    state: State<'_, DownloadsState>,
    game: State<'_, crate::game::GameState>,
    id: String,
) -> Result<InstallView, CommandError> {
    let inst = game.load(&id).await?;
    install_locked(&app, &state, Target::of(&inst)?).await
}

/// Loader versions for a Minecraft version, newest first (from the loader's official server).
#[tauri::command]
pub async fn loader_versions(
    state: State<'_, DownloadsState>,
    kind: LoaderKind,
    minecraft: String,
) -> Result<Vec<LoaderVersion>, CommandError> {
    let list = async { Ok(state.loaders()?.versions(kind, &minecraft, &Cancel::default()).await?) }.await;
    noted("Modloader-Versionen", list)
}

async fn install_locked(app: &AppHandle, state: &DownloadsState, target: Target) -> Result<InstallView, CommandError> {
    let what = format!("Dateien für {}", target.version_id());
    log::info!("{what} werden geladen");
    let done = noted(&what, install_alone(app, state, target).await)?;
    log::info!("{what} sind da: {} geladen, {} waren schon da", done.downloaded, done.skipped);
    Ok(done)
}

async fn install_alone(app: &AppHandle, state: &DownloadsState, target: Target) -> Result<InstallView, CommandError> {
    let installer = state.installer()?;
    let java = state.java()?;
    state.alone(app, |cancel| run_install(app, state, &installer, &java, &target, cancel)).await
}

async fn run_install(
    app: &AppHandle,
    state: &DownloadsState,
    installer: &Installer,
    java: &JavaManager,
    target: &Target,
    cancel: Cancel,
) -> Result<InstallView, CommandError> {
    let opts = download_options(app);
    // Forge and NeoForge: an installer that has to run. It needs Minecraft and Java.
    let mut pending: Option<LoaderInstaller> = None;
    let (tx, forward) = forward_progress(app, "game");
    let result: Result<InstallSummary, CommandError> = async {
        let (kind, minecraft, version) = match target {
            Target::Version(v) => return Ok(installer.install(v, opts.clone(), tx, cancel.clone()).await?),
            Target::Loader { kind, minecraft, version } => (*kind, minecraft, version),
        };
        // First what the loader says about itself (small), then base version + loader libraries.
        let loaders = state.loaders()?;
        if kind.has_installer() {
            pending = loaders.prepare(&state.dirs, kind, minecraft, version, &cancel).await?;
        } else {
            loaders.install_profile(&state.dirs, kind, minecraft, version, &cancel).await?;
        }
        let base = installer.install(minecraft, opts.clone(), tx.clone(), cancel.clone()).await?;
        if pending.is_some() {
            return Ok(base);
        }
        let id = target.version_id();
        let result = installer.install_profile_libraries(&id, base, opts.clone(), tx, cancel.clone()).await;
        // A loader file arrived with another checksum than the saved profile says: fetch
        // the profile again next time (the saved checksum may be the wrong one). Errors
        // of the base version above never touch the profile.
        if let Err(e) = &result {
            if matches!(e.root(), DownloadError::HashMismatch { .. } | DownloadError::SizeMismatch { .. }) {
                LoaderClient::forget_profile(&state.dirs, kind, minecraft, version);
            }
        }
        Ok(result?)
    }
    .await;
    let _ = forward.await;
    let mut s = result?;

    // Then the matching Java (already installed → only checked, no download).
    let req = JavaRequirement::from_version_json(s.java.as_ref());
    let (tx, forward) = forward_progress(app, "java");
    let runtime = java.ensure(&req, opts.clone(), tx, cancel.clone(), true).await;
    let _ = forward.await;
    let runtime = runtime?;

    if let Some(loader) = pending {
        let (tx, forward) = forward_progress(app, "loader");
        let done = state.loaders()?.run_installer(&state.dirs, &loader, &runtime.java, opts, tx, &cancel).await;
        let _ = forward.await;
        let done = done?;
        s.version = target.version_id();
        s.downloaded += done.downloaded;
        s.skipped += done.skipped;
        s.bytes += done.bytes;
    }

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
    /// `game`, `java`, `mods` or `loader` (the installer of Forge and NeoForge: first its files,
    /// then its steps, with `totalBytes` 0)
    phase: &'static str,
    #[serde(flatten)]
    progress: Progress,
}

/// Sends the progress as event [`PROGRESS_EVENT`], at most about every 150 ms.
pub fn forward_progress(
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;

    #[test]
    fn what_an_instance_installs_and_starts() {
        let mut inst = Instance::new("A", "1.21.4", 0);
        assert_eq!(Target::of(&inst).unwrap().version_id(), "1.21.4");
        inst.game.loader = Loader::Fabric { version: "0.17.2".into() };
        assert_eq!(Target::of(&inst).unwrap().version_id(), "fabric-loader-0.17.2-1.21.4");
        inst.game.loader = Loader::Quilt { version: "0.29.0-beta.3".into() };
        assert_eq!(Target::of(&inst).unwrap().version_id(), "quilt-loader-0.29.0-beta.3-1.21.4");
        inst.game.loader = Loader::Forge { version: "54.1.22".into() };
        assert_eq!(Target::of(&inst).unwrap().version_id(), "1.21.4-forge-54.1.22");
        inst.game.loader = Loader::NeoForge { version: "21.4.157".into() };
        assert_eq!(Target::of(&inst).unwrap().version_id(), "neoforge-21.4.157");
        inst.game.loader = Loader::LiteLoader { version: "1.12.2".into() };
        assert_eq!(Target::of(&inst).unwrap_err().code, "LOADER_UNSUPPORTED");
    }
}
