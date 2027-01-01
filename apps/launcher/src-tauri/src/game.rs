//! Tauri commands for instances and the game start. Logic lives in `dbl-instances` and
//! `dbl-launch`; here is only wiring: state, events, no token ever leaves Rust.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dbl_core::instance::{Instance, JavaChoice, Loader, Memory, PackSource, QuickPlayTarget};
use dbl_core::paths::DataDirs;
use dbl_download::version::VersionJson;
use dbl_download::{Cancel, Options, Os, Progress};
use dbl_instances::{InstanceError, InstanceStore};
use dbl_java::{probe, JavaRequirement};
use dbl_launch::link::{self, Link};
use dbl_launch::mclogs::McLogs;
use dbl_launch::{args, natives, prepare, process, Finding, LaunchError, LaunchInput, LogLine};
use dbl_loaders::LoaderKind;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::watch;
use uuid::Uuid;

use crate::accounts::{self, AccountsState};
use crate::downloads::{noted, CommandError, DownloadsState, Target};
use crate::link::GameLine;
use crate::settings::SettingsState;
use dbl_core::settings::LaunchBehavior;
use tauri::Manager;

pub const LOG_EVENT: &str = "game-log";
pub const STATUS_EVENT: &str = "game-status";
pub const EXITED_EVENT: &str = "game-exited";
pub const INSTANCES_EVENT: &str = "instances-changed";
/// There is something for [`game_failed_start`].
pub const START_FAILED_EVENT: &str = "game-start-failed";

pub struct GameState {
    dirs: DataDirs,
    store: InstanceStore,
    /// Running (or starting) games.
    running: Mutex<HashMap<Uuid, Run>>,
    /// Instances that are being duplicated, exported, imported or deleted. Whoever needs both locks
    /// `running` first.
    copying: Mutex<HashSet<Uuid>>,
    /// The last start from the tray or a shortcut that failed, until the window has asked for it.
    failed_start: Mutex<Option<FailedStart>>,
    mclogs: Result<Arc<McLogs>, String>,
}

struct Run {
    stop: Cancel,
    /// When the game itself started; none: it is still being prepared.
    since: Option<i64>,
}

/// As long as this lives, the launcher works with the instance's files: the game would change them
/// meanwhile.
pub struct Copying<'a> {
    state: &'a GameState,
    id: Uuid,
}

impl Drop for Copying<'_> {
    fn drop(&mut self) {
        if let Ok(mut c) = self.state.copying.lock() {
            c.remove(&self.id);
        }
    }
}

impl GameState {
    pub fn new(dirs: DataDirs) -> Self {
        Self {
            store: InstanceStore::new(dirs.clone()),
            dirs,
            running: Mutex::new(HashMap::new()),
            copying: Mutex::new(HashSet::new()),
            failed_start: Mutex::new(None),
            mclogs: McLogs::new().map(Arc::new).map_err(|e| e.to_string()),
        }
    }

    /// The data folder (`.darkbot-launcher`).
    pub fn data_root(&self) -> PathBuf {
        self.dirs.root.clone()
    }

    pub fn dirs(&self) -> &DataDirs {
        &self.dirs
    }

    pub fn store(&self) -> &InstanceStore {
        &self.store
    }

    pub fn view(&self, inst: &Instance) -> InstanceView {
        let since = self.running.lock().ok().and_then(|r| r.get(&inst.id).map(|run| run.since));
        InstanceView::new(inst, since)
    }

    /// One instance from its id (as the UI sends it).
    pub async fn load(&self, id: &str) -> Result<Instance, CommandError> {
        let id = parse_id(id)?;
        let store = self.store.clone();
        Ok(tokio::task::spawn_blocking(move || store.load(&id))
            .await
            .map_err(|e| err("INSTANCE_IO", e.to_string()))??)
    }

    pub fn any_running(&self) -> bool {
        self.running.lock().map(|r| !r.is_empty()).unwrap_or(false)
    }

    /// Is this instance running, or another one that uses the same folder?
    pub fn is_running(&self, id: &Uuid) -> bool {
        self.running.lock().is_ok_and(|r| self.uses_folder_of(id, r.keys()))
    }

    /// Is one of `others` this instance, or linked to the same game folder?
    fn uses_folder_of<'a>(&self, id: &Uuid, mut others: impl Iterator<Item = &'a Uuid>) -> bool {
        let folder = |id: &Uuid| {
            let dir = self.store.game_dir(&self.store.load(id).ok()?);
            Some(std::fs::canonicalize(&dir).unwrap_or(dir))
        };
        let mut own = None;
        others.any(|other| {
            other == id || {
                let own = own.get_or_insert_with(|| folder(id));
                own.is_some() && *own == folder(other)
            }
        })
    }

    pub fn any_copying(&self) -> bool {
        self.copying.lock().map(|c| !c.is_empty()).unwrap_or(false)
    }

    /// Marks the instance as played, unless it is busy already.
    fn begin(&self, id: Uuid, cancel: Cancel) -> Result<(), CommandError> {
        let mut running = self.running.lock().map_err(|_| err("UNKNOWN_ERROR", "intern"))?;
        if running.contains_key(&id) {
            return Err(err("GAME_RUNNING", "Diese Instanz läuft schon."));
        }
        // Two games in one folder write over each other's settings and worlds.
        if self.uses_folder_of(&id, running.keys()) {
            return Err(err("FOLDER_RUNNING", "Ein anderes Profil mit demselben Ordner läuft gerade."));
        }
        if self.copying.lock().is_ok_and(|c| self.uses_folder_of(&id, c.iter())) {
            return Err(err("INSTANCE_BUSY", "An den Dateien der Instanz wird gerade gearbeitet."));
        }
        running.insert(id, Run { stop: cancel, since: None });
        Ok(())
    }

    /// The game itself is running now.
    fn started(&self, id: &Uuid, since: i64) {
        if let Some(run) = self.running.lock().ok().as_mut().and_then(|r| r.get_mut(id)) {
            run.since = Some(since);
        }
    }

    /// Marks the instance as being copied until the result is dropped.
    pub fn begin_copy(&self, id: Uuid) -> Result<Copying<'_>, CommandError> {
        let running = self.running.lock().map_err(|_| err("UNKNOWN_ERROR", "intern"))?;
        if self.uses_folder_of(&id, running.keys()) {
            return Err(err("GAME_RUNNING", "Die Instanz läuft gerade."));
        }
        let mut copying = self.copying.lock().map_err(|_| err("UNKNOWN_ERROR", "intern"))?;
        if self.uses_folder_of(&id, copying.iter()) {
            return Err(err("INSTANCE_BUSY", "An den Dateien der Instanz wird gerade gearbeitet."));
        }
        copying.insert(id);
        Ok(Copying { state: self, id })
    }

    fn finish(&self, id: &Uuid) {
        if let Ok(mut r) = self.running.lock() {
            r.remove(id);
        }
    }

    /// Keeps the error for the window. `false`: nothing to tell, the player stopped it or the game
    /// is there already; opening the window is enough.
    fn keep_failed_start(&self, id: Option<Uuid>, error: CommandError) -> bool {
        if matches!(error.code, "cancelled" | "GAME_RUNNING") {
            return false;
        }
        if let Ok(mut slot) = self.failed_start.lock() {
            *slot = Some(FailedStart { instance_id: id.map(|id| id.to_string()), error });
        }
        true
    }

    fn take_failed_start(&self) -> Option<FailedStart> {
        self.failed_start.lock().ok().and_then(|mut slot| slot.take())
    }
}

pub fn err(code: &'static str, message: impl Into<String>) -> CommandError {
    CommandError { code, message: message.into() }
}

impl From<InstanceError> for CommandError {
    fn from(e: InstanceError) -> Self {
        err(e.code(), e.to_string())
    }
}

impl From<LaunchError> for CommandError {
    fn from(e: LaunchError) -> Self {
        err(e.code(), e.to_string())
    }
}

impl From<accounts::CommandError> for CommandError {
    fn from(e: accounts::CommandError) -> Self {
        err(e.code, e.message)
    }
}

pub fn parse_id(id: &str) -> Result<Uuid, CommandError> {
    Uuid::parse_str(id).map_err(|_| err("INSTANCE_NOT_FOUND", "unbekannte Instanz"))
}

pub fn now() -> i64 {
    dbl_auth::service::unix_now()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceView {
    id: String,
    name: String,
    minecraft: String,
    /// `vanilla`, `fabric`, … (vanilla, Fabric, Quilt, Forge and NeoForge can start)
    loader: &'static str,
    loader_version: Option<String>,
    favorite: bool,
    group: Option<String>,
    last_played_at: Option<i64>,
    playtime_secs: u64,
    /// Uses the game folder of another launcher.
    linked: bool,
    running: bool,
    /// When the running game started (none while it is being prepared).
    running_since: Option<i64>,
    created_at: i64,
    /// `builtin:<name>`, or the name of the profile's own picture.
    icon: Option<String>,
    /// It goes directly to this server.
    server: Option<String>,
    /// It was made from a modpack.
    pack: Option<PackSource>,
}

pub fn loader_name(l: &Loader) -> &'static str {
    match l {
        Loader::Vanilla => "vanilla",
        Loader::Fabric { .. } => "fabric",
        Loader::LegacyFabric { .. } => "legacy-fabric",
        Loader::Quilt { .. } => "quilt",
        Loader::Forge { .. } => "forge",
        Loader::NeoForge { .. } => "neo-forge",
        Loader::OptiFine { .. } => "optifine",
        Loader::LiteLoader { .. } => "liteloader",
    }
}

impl InstanceView {
    /// `running`: none = it is not running, `Some(None)` = it is being prepared.
    pub fn new(i: &Instance, running: Option<Option<i64>>) -> Self {
        let server = match &i.quick_play {
            Some(QuickPlayTarget::Server { address }) => Some(address.clone()),
            _ => None,
        };
        Self {
            id: i.id.to_string(),
            name: i.name.clone(),
            minecraft: i.game.minecraft.clone(),
            loader: loader_name(&i.game.loader),
            loader_version: i.game.loader.version().map(str::to_string),
            favorite: i.favorite,
            group: i.group.clone(),
            last_played_at: i.last_played_at,
            playtime_secs: i.playtime_secs,
            linked: i.linked_game_dir.is_some(),
            running: running.is_some(),
            running_since: running.flatten(),
            created_at: i.created_at,
            icon: i.icon.clone(),
            server,
            pack: i.source.clone(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancesView {
    instances: Vec<InstanceView>,
    /// Folders whose `instance.json` could not be read (reason only, for a hint).
    broken: usize,
}

#[tauri::command]
pub async fn instances_list(state: State<'_, GameState>) -> Result<InstancesView, CommandError> {
    let store = state.store.clone();
    let (list, broken) =
        tokio::task::spawn_blocking(move || store.list()).await.map_err(|e| err("INSTANCE_IO", e.to_string()))?;
    Ok(InstancesView { instances: list.iter().map(|i| state.view(i)).collect(), broken: broken.len() })
}

/// Mod loader for a new instance (the version as `loader_versions` lists it).
#[derive(Debug, Deserialize)]
pub struct NewLoader {
    kind: LoaderKind,
    version: String,
}

/// What a new profile can have from the start.
#[derive(Debug, Default, Deserialize)]
pub struct NewExtras {
    /// `builtin:<name>`; an own picture comes afterwards.
    icon: Option<String>,
    group: Option<String>,
    /// Go directly to this server.
    server: Option<String>,
}

#[tauri::command]
pub async fn instance_create(
    app: AppHandle,
    state: State<'_, GameState>,
    name: String,
    version: String,
    loader: Option<NewLoader>,
    extras: Option<NewExtras>,
) -> Result<InstanceView, CommandError> {
    let loader = match loader {
        None => Loader::Vanilla,
        Some(NewLoader { kind: LoaderKind::Fabric, version }) => Loader::Fabric { version },
        Some(NewLoader { kind: LoaderKind::Quilt, version }) => Loader::Quilt { version },
        Some(NewLoader { kind: LoaderKind::Forge, version }) => Loader::Forge { version },
        Some(NewLoader { kind: LoaderKind::NeoForge, version }) => Loader::NeoForge { version },
    };
    let extras = extras.unwrap_or_default();
    let mut inst = Instance::new(name.trim(), version.trim(), now());
    inst.game.loader = loader;
    inst.icon = extras.icon;
    inst.group = extras.group.map(|g| g.trim().to_string()).filter(|g| !g.is_empty());
    inst.quick_play = extras.server.map(|address| QuickPlayTarget::Server { address });
    let (store, new) = (state.store.clone(), inst.clone());
    let created = tokio::task::spawn_blocking(move || store.create_from(&new))
        .await
        .map_err(|e| err("INSTANCE_IO", e.to_string()))
        .and_then(|r| Ok(r?));
    noted("Instanz anlegen", created)?;
    log::info!("Instanz {} angelegt ({})", inst.id, inst.game.minecraft);
    let _ = app.emit(INSTANCES_EVENT, ());
    crate::shell::refresh_tray(&app);
    Ok(state.view(&inst))
}

/// Whether files have to be loaded before the instance can start: it is new, or its download was
/// cancelled. What else may be wrong, the start itself tells.
#[tauri::command]
pub async fn instance_needs_files(state: State<'_, GameState>, id: String) -> Result<bool, CommandError> {
    let version_id = Target::of(&state.load(&id).await?)?.version_id();
    let dirs = state.dirs.clone();
    let found = tokio::task::spawn_blocking(move || installed_version(&dirs, &version_id))
        .await
        .map_err(|e| err("LAUNCH_IO", e.to_string()))?;
    // Codes that loading everything again repairs (`REPAIRABLE` in the interface).
    Ok(found.is_err_and(|e| ["LAUNCH_NOT_INSTALLED", "LAUNCH_BAD_VERSION", "LAUNCH_UNSAFE"].contains(&e.code())))
}

/// The version file and the system it starts as, once every file is there.
fn installed_version(dirs: &DataDirs, version_id: &str) -> Result<(VersionJson, Os), LaunchError> {
    let v = prepare::read_version(dirs, version_id)?;
    // Apple Silicon + a version without ARM libraries: everything as Intel (Rosetta).
    let native = Os::current();
    let os = if args::needs_rosetta(&v, &native) { Os { name: "osx", arch: "x86_64" } } else { native };
    prepare::check_installed(&v, dirs, &os)?;
    Ok((v, os))
}

/// Moves the instance into the trash (not while it is running or being copied). Returns its key
/// there, for `trash_restore`.
#[tauri::command]
pub async fn instance_delete(app: AppHandle, state: State<'_, GameState>, id: String) -> Result<String, CommandError> {
    let id = parse_id(&id)?;
    let _busy = state.begin_copy(id)?;
    let store = state.store.clone();
    let deleted = tokio::task::spawn_blocking(move || store.delete(&id, now()))
        .await
        .map_err(|e| err("INSTANCE_IO", e.to_string()))
        .and_then(|r| Ok(r?));
    let key = noted("Instanz löschen", deleted)?;
    let _ = app.emit(INSTANCES_EVENT, ());
    crate::shell::refresh_tray(&app);
    Ok(key)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusEvent {
    instance_id: String,
    /// `preparing`, `java`, `running`
    status: &'static str,
    /// Offline start: online servers and Realms will not work.
    offline: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LogEvent {
    instance_id: String,
    lines: Vec<LogLine>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExitedEvent {
    instance_id: String,
    code: Option<i32>,
    secs: u64,
    stopped_by_user: bool,
    findings: Vec<Finding>,
    error: Option<CommandError>,
    /// File name of THIS run's log (none if the start failed before the game ran).
    log: Option<String>,
}

/// Starts an instance. Returns once the game process is being started; log lines, status and
/// the end arrive as events. `target`: directly into this world or onto this server, only this time.
#[tauri::command]
pub async fn game_launch(app: AppHandle, id: String, target: Option<QuickPlayTarget>) -> Result<(), CommandError> {
    start(app, parse_id(&id)?, target).await
}

/// The start itself, also used by the tray and `--launch`.
pub async fn start(app: AppHandle, id: Uuid, target: Option<QuickPlayTarget>) -> Result<(), CommandError> {
    // try_state: a `--launch` can arrive while the app is still setting up.
    let not_ready = || err("UNKNOWN_ERROR", "Der Launcher startet noch.");
    let state = app.try_state::<GameState>().ok_or_else(not_ready)?;
    let accounts = app.try_state::<AccountsState>().ok_or_else(not_ready)?;
    let downloads = app.try_state::<DownloadsState>().ok_or_else(not_ready)?;
    let cancel = Cancel::default();
    log::info!("Start der Instanz {id}");
    state.begin(id, cancel.clone())?;
    match prepare_launch(&app, &state, &accounts, &downloads, id, target, &cancel).await {
        Ok(run) => {
            state.started(&id, now());
            let _ = app.emit(INSTANCES_EVENT, ());
            crate::shell::on_game_started(&app, run.behavior);
            spawn_game(app.clone(), id, run, cancel, state.store.clone());
            Ok(())
        }
        Err(e) => {
            log::warn!("Start der Instanz {id} nicht möglich: {}", e.code);
            state.finish(&id);
            // Also as event: it comes after the status events, so the window never stays on
            // "preparing" (the command answer and events have no fixed order).
            let stopped = e.code == "cancelled";
            let _ = app.emit(
                EXITED_EVENT,
                ExitedEvent {
                    instance_id: id.to_string(),
                    code: None,
                    secs: 0,
                    stopped_by_user: stopped,
                    findings: Vec::new(),
                    error: (!stopped).then(|| e.clone()),
                    log: None,
                },
            );
            Err(e)
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedStart {
    /// None: there is no such instance (any more).
    instance_id: Option<String>,
    error: CommandError,
}

/// Keeps the error of a start from the tray or a shortcut for the window. With a shortcut the
/// start can fail before the window has even loaded; an event alone would get lost.
pub fn tell_failed_start(app: &AppHandle, id: Option<Uuid>, error: CommandError) {
    if app.try_state::<GameState>().is_some_and(|state| state.keep_failed_start(id, error)) {
        let _ = app.emit(START_FAILED_EVENT, ());
    }
}

/// The start from the tray or a shortcut that failed, given out once. The window asks when it has
/// loaded and at every [`START_FAILED_EVENT`].
#[tauri::command]
pub async fn game_failed_start(state: State<'_, GameState>) -> Result<Option<FailedStart>, CommandError> {
    Ok(state.take_failed_start())
}

fn emit_status(app: &AppHandle, id: &Uuid, status: &'static str, offline: bool) {
    let _ = app.emit(STATUS_EVENT, StatusEvent { instance_id: id.to_string(), status, offline });
}

async fn prepare_launch(
    app: &AppHandle,
    state: &GameState,
    accounts: &AccountsState,
    downloads: &DownloadsState,
    id: Uuid,
    target: Option<QuickPlayTarget>,
    cancel: &Cancel,
) -> Result<Prepared, CommandError> {
    emit_status(app, &id, "preparing", false);
    // No install at the same time (same version or Java folder); held until the game starts.
    let store = state.store.clone();
    let (inst, game_dir) = tokio::task::spawn_blocking(move || -> Result<_, InstanceError> {
        let mut inst = store.load(&id)?;
        if target.is_some() {
            inst.quick_play = target;
            inst.validate()?;
        }
        let dir = store.open_game_dir(&inst)?;
        Ok((inst, dir))
    })
    .await
    .map_err(blocking_err)??;
    // Vanilla: the Minecraft version; the mod loaders: their profile merged with it.
    let version_id = Target::of(&inst)?.version_id();
    let dirs = state.dirs.clone();
    let d = dirs.clone();
    let (version, os) = tokio::task::spawn_blocking(move || installed_version(&d, &version_id))
        .await
        .map_err(|e| err("LAUNCH_IO", e.to_string()))??;

    // Java: the matching one (downloaded if missing) or the instance's own path.
    let req = JavaRequirement::from_version_json(version.java_version.as_ref());
    let java = match &inst.java {
        JavaChoice::Auto => {
            emit_status(app, &id, "java", false);
            // Only during the Java phase: no install (or other start) writes into the same
            // Java folder. Waits for it instead of failing; "Cancel" still works.
            let _busy = tokio::select! {
                guard = downloads.busy_wait() => guard,
                _ = cancel.cancelled() => return Err(err("cancelled", "Abgebrochen.")),
            };
            let (tx, _rx) = watch::channel(Progress::default());
            let java = downloads.java()?.for_os(os.clone());
            let rosetta = os.name == "osx" && os.arch == "x86_64" && Os::current().arch == "arm64";
            let rt = java.ensure(&req, Options::default(), tx, cancel.clone(), false).await.map_err(|e| {
                // An Intel Java that does not start on Apple Silicon: Rosetta is missing.
                if rosetta && e.code() == "JAVA_BROKEN" {
                    err("ROSETTA_MISSING", "Für diese Version braucht der Mac Rosetta 2.")
                } else {
                    CommandError::from(e)
                }
            })?;
            // Installed before, Rosetta removed since: check once, so the hint is clear
            // instead of "Bad CPU type".
            if rosetta && probe::probe(&rt.java).await.is_err() {
                return Err(err("ROSETTA_MISSING", "Für diese Version braucht der Mac Rosetta 2."));
            }
            rt.launch_binary().to_path_buf()
        }
        JavaChoice::Custom { path } => {
            if !probe::is_java_binary(path) {
                return Err(dbl_java::JavaError::NotFound(path.display().to_string()).into());
            }
            let info = probe::probe(path).await?;
            // New versions need at least their Java. Really old ones (before 1.13, no
            // `arguments` in the version file) only run on Java 8.
            let java8_only = req.major <= 8 && version.arguments.is_none();
            if info.major < req.major || (java8_only && info.major > 8) {
                return Err(LaunchError::JavaMismatch { need: req.major, have: info.major }.into());
            }
            // Windows: start without a console window when javaw.exe lies next to java.exe.
            let javaw = path.with_file_name("javaw.exe");
            if os.name == "windows" && javaw.is_file() {
                javaw
            } else {
                path.clone()
            }
        }
    };

    if cancel.is_cancelled() {
        return Err(err("cancelled", "Abgebrochen."));
    }
    let session = accounts.launch_session(app, inst.account.as_deref()).await?;
    let offline = session.offline;
    let client_id = dbl_auth::launch::installation_id(&dirs.root.join("installation_id"))
        .map_err(|e| err("LAUNCH_IO", e.to_string()))?;
    let auth = dbl_auth::launch::LaunchAuth::from_session(&session, &client_id);
    let masker = auth.masker();

    let natives_dir = state.store.natives_dir(&inst.id);
    let (v, d, o, g, n) = (version.clone(), dirs.clone(), os.clone(), game_dir.clone(), natives_dir.clone());
    let game_assets = tokio::task::spawn_blocking(move || -> Result<PathBuf, LaunchError> {
        natives::unpack_all(&args::native_jars(&v, &d, &o)?, &n)?;
        prepare::game_assets(&v, &d, &g)
    })
    .await
    .map_err(|e| err("LAUNCH_IO", e.to_string()))??;

    let mut env: Vec<(String, String)> = inst.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    // Our menu in the game, and the line over which it switches the account. Without either the
    // game starts just the same.
    let (root, i) = (dirs.root.clone(), inst.clone());
    let with_menu = tokio::task::spawn_blocking(move || crate::companion::arguments(&root, &i)).await.ok().flatten();
    let mut link = None;
    if with_menu.is_some() {
        match Link::open().await {
            Ok(line) => {
                masker.learn([line.key()]);
                env.push((link::VARIABLE.to_string(), line.value()));
                link = Some((line, GameLine { app: app.clone(), masker: masker.clone(), client_id }));
            }
            Err(e) => log::warn!("Leitung zum Spiel: {e}"),
        }
    }
    let jvm_args = with_menu.unwrap_or_else(|| inst.jvm_args.clone());
    let quick_play = inst.quick_play.as_ref().map(|q| match q {
        QuickPlayTarget::World { name } => dbl_launch::QuickPlay::Singleplayer(name.clone()),
        QuickPlayTarget::Server { address } => dbl_launch::QuickPlay::Multiplayer(address.clone()),
        QuickPlayTarget::Realm { id } => dbl_launch::QuickPlay::Realms(id.clone()),
    });
    let input = LaunchInput {
        version: &version,
        dirs: &dirs,
        os: &os,
        java: &java,
        game_dir: &game_dir,
        natives_dir: &natives_dir,
        game_assets,
        memory: inst.memory,
        extra_jvm: &jvm_args,
        resolution: inst.resolution,
        quick_play: quick_play.as_ref(),
        env,
    };
    let cmd = args::build(&input, &auth)?;
    let log_file = process::new_log_file(&dirs.logs(), &inst.id, now());
    // Cancelled during the account check or unpacking: do not start Java at all.
    if cancel.is_cancelled() {
        return Err(err("cancelled", "Abgebrochen."));
    }
    emit_status(app, &id, "running", offline);
    // The instance's own choice, otherwise the global one.
    let behavior = inst
        .launch_behavior
        .unwrap_or_else(|| app.try_state::<SettingsState>().map(|s| s.get().launch_behavior).unwrap_or_default());
    Ok(Prepared { cmd, masker, log_file, behavior, link })
}

/// Runs the game in the background. Log lines are sent in batches (about every 150 ms), so
/// a chatty game cannot flood the window.
/// A prepared start.
struct Prepared {
    cmd: args::LaunchCommand,
    masker: dbl_auth::launch::TokenMasker,
    log_file: PathBuf,
    behavior: LaunchBehavior,
    link: Option<(Link, GameLine)>,
}

fn spawn_game(app: AppHandle, id: Uuid, run: Prepared, cancel: Cancel, store: InstanceStore) {
    let Prepared { cmd, masker, log_file, behavior, link } = run;
    const MAX_PENDING: usize = 20_000;
    let pending: Arc<Mutex<VecDeque<LogLine>>> = Arc::new(Mutex::new(VecDeque::new()));
    let done = Arc::new(AtomicBool::new(false));
    let (p, d, a) = (pending.clone(), done.clone(), app.clone());
    let ticker = tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let batch: Vec<LogLine> = p.lock().map(|mut v| v.drain(..).collect()).unwrap_or_default();
            if !batch.is_empty() {
                let _ = a.emit(LOG_EVENT, LogEvent { instance_id: id.to_string(), lines: batch });
            } else if d.load(Ordering::SeqCst) {
                break;
            }
        }
    });
    let link = link.map(|(line, launcher)| {
        let cape = app.state::<crate::capes::Capes>().worn();
        tauri::async_runtime::spawn(line.serve(launcher, cape))
    });
    tauri::async_runtime::spawn(async move {
        let started_at = now();
        let sink = pending.clone();
        let result = process::run(&cmd, &masker, &log_file, cancel, move |line| {
            if let Ok(mut v) = sink.lock() {
                if v.len() >= MAX_PENDING {
                    v.pop_front();
                }
                v.push_back(line);
            }
        })
        .await;
        // The key of this game is worth nothing any more.
        if let Some(link) = link {
            link.abort();
        }
        done.store(true, Ordering::SeqCst);
        let _ = ticker.await;
        let event = match result {
            Ok(exit) => {
                let s = store.clone();
                let secs = exit.secs;
                let _ = tokio::task::spawn_blocking(move || s.record_play(&id, started_at, secs)).await;
                ExitedEvent {
                    instance_id: id.to_string(),
                    code: exit.code,
                    secs: exit.secs,
                    stopped_by_user: exit.stopped_by_user,
                    findings: exit.findings,
                    error: None,
                    log: file_name(&exit.log_file),
                }
            }
            Err(e) => ExitedEvent {
                instance_id: id.to_string(),
                code: None,
                secs: 0,
                stopped_by_user: false,
                findings: Vec::new(),
                error: Some(e.into()),
                log: log_file.is_file().then(|| file_name(&log_file)).flatten(),
            },
        };
        if let Some(state) = tauri::Manager::try_state::<GameState>(&app) {
            state.finish(&id);
        }
        log::info!(
            "Instanz {id} beendet: Code {:?}, {} s, Befunde {:?}",
            event.code,
            event.secs,
            event.findings.iter().map(|f| f.code).collect::<Vec<_>>()
        );
        // A crash or start error: the window comes back to show it.
        let crashed = event.error.is_some() || (!event.stopped_by_user && event.code != Some(0));
        let _ = app.emit(EXITED_EVENT, event);
        let _ = app.emit(INSTANCES_EVENT, ());
        crate::shell::on_game_ended(&app, behavior, crashed);
        crate::shell::refresh_tray(&app);
    });
}

#[tauri::command]
pub async fn game_stop(state: State<'_, GameState>, id: String) -> Result<(), CommandError> {
    let id = parse_id(&id)?;
    if let Some(run) = state.running.lock().ok().as_ref().and_then(|r| r.get(&id)) {
        run.stop.cancel();
    }
    Ok(())
}

/// Instances whose game is running (after a reload of the window).
#[tauri::command]
pub async fn game_running(state: State<'_, GameState>) -> Result<Vec<String>, CommandError> {
    Ok(state.running.lock().map(|r| r.keys().map(Uuid::to_string).collect()).unwrap_or_default())
}

fn file_name(p: &std::path::Path) -> Option<String> {
    p.file_name().map(|n| n.to_string_lossy().into_owned())
}

/// Uploads the log of one run (the file name from `game-exited`) to mclo.gs. The UI asks
/// first: the log becomes public. The saved log is masked already. Returns the page address.
#[tauri::command]
pub async fn game_log_upload(state: State<'_, GameState>, id: String, log: String) -> Result<String, CommandError> {
    let id = parse_id(&id)?;
    if !dbl_core::paths::is_safe_file_name(&log) || !log.ends_with(".log") {
        return Err(err("LOG_NOT_FOUND", "Unbekanntes Log."));
    }
    let path = state.dirs.logs().join("game").join(id.to_string()).join(log);
    let text = tokio::task::spawn_blocking(move || -> Result<String, CommandError> {
        if !path.is_file() {
            return Err(err("LOG_NOT_FOUND", "Dieses Log gibt es nicht mehr."));
        }
        read_tail(&path, 10 * 1000 * 1000).map_err(|e| err("LAUNCH_IO", e.to_string()))
    })
    .await
    .map_err(|e| err("LAUNCH_IO", e.to_string()))??;
    let mclogs = state.mclogs.clone().map_err(|m| err("LOG_UPLOAD_FAILED", m))?;
    Ok(mclogs.upload(&text).await?)
}

/// Opens an uploaded log in the browser (only mclo.gs pages).
#[tauri::command]
pub async fn game_log_open(app: AppHandle, url: String) -> Result<(), CommandError> {
    let ok = url::Url::parse(&url).is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("mclo.gs"));
    if !ok {
        return Err(err("LAUNCH_UNSAFE", "Nur mclo.gs-Seiten werden geöffnet."));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| err("BROWSER_OPEN_FAILED", e.to_string()))
}

/// The end of a (big) log file, starting at a line beginning.
pub fn read_tail(path: &std::path::Path, max: u64) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    let start = len.saturating_sub(max);
    f.seek(std::io::SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    f.take(max).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(match (start > 0, text.find('\n')) {
        (true, Some(i)) => text[i + 1..].to_string(),
        _ => text,
    })
}

pub fn blocking_err(e: tokio::task::JoinError) -> CommandError {
    err("INSTANCE_IO", e.to_string())
}

/// All settings of one instance (no secrets in there).
#[tauri::command]
pub async fn instance_get(state: State<'_, GameState>, id: String) -> Result<Instance, CommandError> {
    let id = parse_id(&id)?;
    let store = state.store.clone();
    Ok(tokio::task::spawn_blocking(move || store.load(&id)).await.map_err(blocking_err)??)
}

/// Fields the running game does not care about.
const ALWAYS: [&str; 4] = ["name", "icon", "group", "favorite"];

/// Changes the given fields (checked in Rust); while the instance runs only [`ALWAYS`].
#[tauri::command]
pub async fn instance_update(
    app: AppHandle,
    state: State<'_, GameState>,
    id: String,
    patch: serde_json::Value,
) -> Result<Instance, CommandError> {
    let id = parse_id(&id)?;
    let harmless = patch.as_object().is_some_and(|p| p.keys().all(|k| ALWAYS.contains(&k.as_str())));
    // Another version makes a backup first, which can take minutes: no start and no new mods until then.
    let _busy = if harmless { None } else { Some(state.begin_copy(id)?) };
    let store = state.store.clone();
    let inst = tokio::task::spawn_blocking(move || store.update(&id, &patch, now())).await.map_err(blocking_err)??;
    let _ = app.emit(INSTANCES_EVENT, ());
    crate::shell::refresh_tray(&app);
    Ok(inst)
}

#[derive(Serialize)]
pub struct Duplicated {
    name: String,
    /// Links that were not copied (paths in the instance's folder).
    links: Vec<String>,
}

#[tauri::command]
pub async fn instance_duplicate(
    app: AppHandle,
    state: State<'_, GameState>,
    id: String,
) -> Result<Duplicated, CommandError> {
    let id = parse_id(&id)?;
    let _copying = state.begin_copy(id)?;
    let store = state.store.clone();
    let (inst, copied) =
        tokio::task::spawn_blocking(move || store.duplicate(&id, now())).await.map_err(blocking_err)??;
    let _ = app.emit(INSTANCES_EVENT, ());
    crate::shell::refresh_tray(&app);
    Ok(Duplicated { name: inst.name, links: copied.links.iter().map(|l| crate::import::display(l)).collect() })
}

/// The dialog does not add `.zip` on every system. With it the file has another name than the one
/// the dialog asked about, so nothing that is there already may be replaced.
fn zip_path(picked: &Path) -> PathBuf {
    if picked.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        return picked.to_path_buf();
    }
    let mut n = 1;
    loop {
        let mut name = picked.file_name().unwrap_or_default().to_os_string();
        name.push(if n == 1 { ".zip".to_string() } else { format!(" ({n}).zip") });
        let path = picked.with_file_name(name);
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

#[derive(Serialize)]
pub struct Exported {
    path: String,
    /// Links in the game folder; what is behind them is not in the zip.
    links: Vec<String>,
}

/// Exports to the path the user picked in the save dialog (always `.zip`).
#[tauri::command]
pub async fn instance_export(state: State<'_, GameState>, id: String, path: String) -> Result<Exported, CommandError> {
    let id = parse_id(&id)?;
    let _copying = state.begin_copy(id)?;
    let store = state.store.clone();
    let (dest, links) = tokio::task::spawn_blocking(move || {
        let dest = zip_path(Path::new(&path));
        store.export(&id, &dest).map(|links| (dest, links))
    })
    .await
    .map_err(blocking_err)??;
    Ok(Exported {
        path: crate::import::display(&dest),
        links: links.iter().map(|l| crate::import::display(l)).collect(),
    })
}

/// Imports a zip the user picked as a new instance.
#[tauri::command]
pub async fn instance_import(
    app: AppHandle,
    state: State<'_, GameState>,
    path: String,
) -> Result<InstanceView, CommandError> {
    // It has no id yet, but the launcher must not end or update itself meanwhile.
    let _copying = state.begin_copy(Uuid::new_v4())?;
    let store = state.store.clone();
    let inst = tokio::task::spawn_blocking(move || store.import(std::path::Path::new(&path), now()))
        .await
        .map_err(blocking_err)??;
    let _ = app.emit(INSTANCES_EVENT, ());
    crate::shell::refresh_tray(&app);
    Ok(state.view(&inst))
}

/// Opens the game folder of the instance in the file manager.
#[tauri::command]
pub async fn instance_open_folder(app: AppHandle, state: State<'_, GameState>, id: String) -> Result<(), CommandError> {
    let id = parse_id(&id)?;
    let inst = state.store.load(&id)?;
    let dir = state.store.open_game_dir(&inst)?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| err("FOLDER_OPEN_FAILED", e.to_string()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMemory {
    total_mb: u64,
    /// "Detect recommended": careful value for vanilla (no mods yet). None if the system
    /// did not tell its memory.
    recommended: Option<Memory>,
}

/// Memory of the computer; 0 if the system does not tell (the slider then uses its own limits).
pub fn total_memory_mb() -> u64 {
    match sysinfo::System::new() {
        Ok(mut sys) => {
            sys.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
            sys.total_memory() / (1024 * 1024)
        }
        Err(_) => 0,
    }
}

#[tauri::command]
pub async fn system_memory() -> Result<SystemMemory, CommandError> {
    let total_mb = tokio::task::spawn_blocking(total_memory_mb).await.map_err(blocking_err)?;
    Ok(SystemMemory { total_mb, recommended: (total_mb > 0).then(|| Memory::recommended(total_mb, 0)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn played_or_copied_but_never_both() {
        let home = std::env::temp_dir().join(format!("dbl-app-game-{}", std::process::id()));
        let state = GameState::new(DataDirs::in_home(&home));
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let code = |r: Result<(), CommandError>| r.err().map(|e| e.code);

        let copy = state.begin_copy(a).unwrap();
        assert_eq!(code(state.begin(a, Cancel::default())), Some("INSTANCE_BUSY"));
        assert_eq!(code(state.begin_copy(a).map(|_| ())), Some("INSTANCE_BUSY"), "one copy at a time");
        assert!(state.any_copying() && !state.any_running());
        // Another instance is not affected.
        assert_eq!(code(state.begin(b, Cancel::default())), None);
        assert_eq!(code(state.begin_copy(b).map(|_| ())), Some("GAME_RUNNING"));
        assert_eq!(code(state.begin(b, Cancel::default())), Some("GAME_RUNNING"));
        // Being prepared first, then with the time it really started.
        let mut inst = Instance::new("B", "1.21.10", 5);
        inst.id = b;
        let since = |i: &Instance| (state.view(i).running, state.view(i).running_since);
        assert_eq!(since(&inst), (true, None));
        state.started(&b, 77);
        assert_eq!(since(&inst), (true, Some(77)));
        assert_eq!(since(&Instance::new("C", "1.21.10", 5)), (false, None));

        drop(copy);
        assert!(!state.any_copying());
        assert_eq!(code(state.begin(a, Cancel::default())), None);
        state.finish(&a);
        assert_eq!(code(state.begin_copy(a).map(|_| ())), None);
    }

    #[test]
    fn two_profiles_with_one_folder_wait_for_each_other() {
        let home = std::env::temp_dir().join(format!("dbl-app-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let other = home.join("anderer/.minecraft");
        std::fs::create_dir_all(&other).unwrap();
        let state = GameState::new(DataDirs::in_home(&home));
        let linked = |name: &str| {
            let mut inst = Instance::new(name, "1.21.10", 5);
            inst.linked_game_dir = Some(other.clone());
            state.store.create_from(&inst).unwrap();
            inst.id
        };
        let (a, b) = (linked("A"), linked("B"));
        let own = state.store.create("C", "1.21.10", 5).unwrap().id;
        let code = |r: Result<(), CommandError>| r.err().map(|e| e.code);

        state.begin(a, Cancel::default()).unwrap();
        assert!(state.is_running(&b) && !state.is_running(&own));
        assert_eq!(code(state.begin(b, Cancel::default())), Some("FOLDER_RUNNING"));
        assert_eq!(code(state.begin(own, Cancel::default())), None);
        state.finish(&own);
        assert_eq!(code(state.begin_copy(b).map(|_| ())), Some("GAME_RUNNING"));
        assert_eq!(code(state.begin_copy(own).map(|_| ())), None);
        state.finish(&a);
        let copy = state.begin_copy(b).unwrap();
        assert_eq!(code(state.begin(a, Cancel::default())), Some("INSTANCE_BUSY"));
        assert_eq!(code(state.begin_copy(a).map(|_| ())), Some("INSTANCE_BUSY"));
        drop(copy);
        assert_eq!(code(state.begin(a, Cancel::default())), None);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_failed_start_is_given_out_once() {
        let state = GameState::new(DataDirs::in_home(&std::env::temp_dir().join("dbl-app-failed")));
        assert!(state.take_failed_start().is_none());
        // Not a failure the player has to be told about.
        for code in ["cancelled", "GAME_RUNNING"] {
            assert!(!state.keep_failed_start(Some(Uuid::nil()), err(code, "")));
            assert!(state.take_failed_start().is_none(), "{code}");
        }
        // The newest one counts.
        assert!(state.keep_failed_start(Some(Uuid::nil()), err("LAUNCH_NOT_INSTALLED", "")));
        assert!(state.keep_failed_start(None, err("INSTANCE_NOT_FOUND", "")));
        let told = state.take_failed_start().unwrap();
        assert_eq!((told.instance_id, told.error.code), (None, "INSTANCE_NOT_FOUND"));
        assert!(state.take_failed_start().is_none());
    }

    #[test]
    fn a_zip_never_replaces_another_one_unasked() {
        let dir = std::env::temp_dir().join(format!("dbl-app-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The dialog asked about exactly this name.
        std::fs::write(dir.join("a.ZIP"), "").unwrap();
        assert_eq!(zip_path(&dir.join("a.ZIP")), dir.join("a.ZIP"));
        // "1.20" is not an ending: "Backup 1.20" and "Backup 1.21" are two files.
        let picked = dir.join("Backup 1.20");
        for want in ["Backup 1.20.zip", "Backup 1.20 (2).zip", "Backup 1.20 (3).zip"] {
            assert_eq!(zip_path(&picked), dir.join(want));
            std::fs::write(dir.join(want), "").unwrap();
        }
        assert_eq!(zip_path(&dir.join("Backup 1.21")), dir.join("Backup 1.21.zip"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
