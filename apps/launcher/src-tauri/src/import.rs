//! Import from other launchers. Finding instances is the job of `dbl-import`, copying or linking
//! them the job of `dbl-instances`; here is the run over all chosen ones: count, check the free
//! space, copy, report.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dbl_core::instance::{Instance, Loader, Memory};
use dbl_import::{Found, Hint, Launcher, Places, Why};
use dbl_instances::{InstanceError, InstanceStore, KEEP_FREE};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

use crate::downloads::CommandError;
use crate::game::{self, GameState};

pub const PROGRESS_EVENT: &str = "import-progress";
/// The result of a run. An event, so that a window that was reloaded meanwhile gets it as well.
pub const FINISHED_EVENT: &str = "import-finished";

#[derive(Default)]
pub struct ImportState {
    /// Everything found since the start. The window only names an id, never a folder to copy.
    found: Mutex<HashMap<Uuid, Found>>,
    /// One run at a time.
    busy: tokio::sync::Mutex<()>,
    cancel: Arc<AtomicBool>,
}

impl ImportState {
    pub fn is_busy(&self) -> bool {
        self.busy.try_lock().is_err()
    }
}

/// Is an import or another copy running? (Then no update is installed and the launcher does not
/// quit by itself.)
pub fn is_running(app: &AppHandle) -> bool {
    app.try_state::<ImportState>().is_some_and(|s| s.is_busy())
        || app.try_state::<GameState>().is_some_and(|g| g.any_copying())
}

pub fn busy_error() -> CommandError {
    CommandError { code: "IMPORT_RUNNING", message: "Gerade läuft ein Import oder eine Kopie.".into() }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundView {
    id: Uuid,
    launcher: Launcher,
    name: String,
    group: Option<String>,
    minecraft: String,
    loader: &'static str,
    last_played_at: Option<i64>,
    hints: Vec<Hint>,
    folder: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProblemView {
    launcher: Launcher,
    name: String,
    why: Why,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanView {
    found: Vec<FoundView>,
    problems: Vec<ProblemView>,
}

fn places(app: &AppHandle) -> Result<Places, CommandError> {
    let p = app.path();
    Ok(Places {
        home: p.home_dir().map_err(|e| CommandError { code: "INSTANCE_IO", message: e.to_string() })?,
        data: p.data_dir().ok(),
        local_data: p.local_data_dir().ok(),
        config: p.config_dir().ok(),
        documents: p.document_dir().ok(),
    })
}

/// Looks for instances of other launchers: in their usual folders, or in the one the user picked.
#[tauri::command]
pub async fn import_scan(
    app: AppHandle,
    state: State<'_, ImportState>,
    folder: Option<String>,
) -> Result<ScanView, CommandError> {
    let places = places(&app)?;
    let scan = tokio::task::spawn_blocking(move || match folder {
        Some(folder) => dbl_import::scan_folder(Path::new(&folder)),
        None => dbl_import::scan_known(&places),
    })
    .await
    .map_err(game::blocking_err)?;
    log::info!("Import-Suche: {} Instanzen, {} nicht lesbar", scan.found.len(), scan.problems.len());
    let found: Vec<(Uuid, Found)> = scan.found.into_iter().map(|f| (Uuid::new_v4(), f)).collect();
    let view = ScanView {
        found: found
            .iter()
            .map(|(id, f)| FoundView {
                id: *id,
                launcher: f.launcher,
                name: f.name.clone(),
                group: f.group.clone(),
                minecraft: f.game.minecraft.clone(),
                loader: game::loader_name(&f.game.loader),
                last_played_at: f.last_played_at,
                hints: f.hints.clone(),
                folder: f.game_dir.display().to_string(),
            })
            .collect(),
        problems: scan
            .problems
            .into_iter()
            .map(|p| ProblemView { launcher: p.launcher, name: p.name, why: p.why })
            .collect(),
    };
    if let Ok(mut known) = state.found.lock() {
        known.extend(found);
    }
    Ok(view)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    phase: Phase,
    /// The instance it is at, from 1.
    index: usize,
    count: usize,
    name: String,
    done_bytes: u64,
    total_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    Counting,
    Copying,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    imported: Vec<Imported>,
    failed: Vec<Failed>,
    cancelled: bool,
    /// Too little space: nothing was copied.
    no_space: Option<Space>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Imported {
    id: Uuid,
    name: String,
    loader: &'static str,
    /// Links in the game folder that were not followed.
    links: Vec<String>,
}

impl Imported {
    fn new(inst: Instance, links: &[PathBuf]) -> Self {
        let loader = game::loader_name(&inst.game.loader);
        Self { id: inst.id, name: inst.name, loader, links: links.iter().map(|l| display(l)).collect() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Failed {
    name: String,
    code: &'static str,
    /// The file it happened at.
    path: Option<String>,
}

impl Failed {
    fn new(found: &Found, e: &InstanceError) -> Self {
        log::warn!("Import: {} ({})", e.code(), e);
        Self { name: found.name.clone(), code: e.code(), path: e.path().map(display) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Space {
    needed: u64,
    free: u64,
}

/// Takes over the chosen instances (ids from [`import_scan`]) one after the other: copied, or with
/// `link` used where they are. The result comes as event [`FINISHED_EVENT`].
#[tauri::command]
pub async fn import_run(
    app: AppHandle,
    state: State<'_, ImportState>,
    game: State<'_, GameState>,
    ids: Vec<Uuid>,
    link: bool,
) -> Result<(), CommandError> {
    let busy = state.busy.try_lock().map_err(|_| busy_error())?;
    let chosen: Vec<Found> = state
        .found
        .lock()
        .map(|known| ids.iter().filter_map(|id| known.get(id).cloned()).collect())
        .unwrap_or_default();
    state.cancel.store(false, Ordering::SeqCst);
    let (store, cancel, emitter) = (game.store().clone(), state.cancel.clone(), app.clone());
    let result = tokio::task::spawn_blocking(move || {
        let system_mb = game::total_memory_mb();
        if link {
            return link_all(&store, &chosen, system_mb);
        }
        let report = &mut |p| {
            let _ = emitter.emit(PROGRESS_EVENT, p);
        };
        copy_all(&store, &chosen, store.free_space(), system_mb, &cancel, report)
    })
    .await
    .map_err(game::blocking_err)?;
    drop(busy); // free first, so a click right after the event is not refused
    log::info!("Import: {} fertig, {} fehlgeschlagen", result.imported.len(), result.failed.len());
    if !result.imported.is_empty() {
        let _ = app.emit(game::INSTANCES_EVENT, ());
        crate::shell::refresh_tray(&app);
    }
    let _ = app.emit(FINISHED_EVENT, result);
    Ok(())
}

#[tauri::command]
pub async fn import_cancel(state: State<'_, ImportState>) -> Result<(), CommandError> {
    state.cancel.store(true, Ordering::SeqCst);
    Ok(())
}

/// Takes no time and no space.
fn link_all(store: &InstanceStore, chosen: &[Found], system_mb: u64) -> ImportResult {
    let mut out = ImportResult::default();
    for f in chosen {
        // It would come as plain Minecraft, although something is missing. In a copy that shows; in
        // the original it would remove everything it does not know from the worlds, for good.
        if f.hints.iter().any(|h| matches!(h, Hint::LoaderUnknown | Hint::GameModified)) {
            out.failed.push(Failed { name: f.name.clone(), code: "IMPORT_COPY_ONLY", path: None });
            continue;
        }
        let inst = f.instance(game::now(), recommended(f, system_mb));
        match store.link_in(&inst, &f.game_dir) {
            Ok(()) => out.imported.push(Imported::new(inst, &[])),
            Err(e) => out.failed.push(Failed::new(f, &e)),
        }
    }
    out
}

/// One instance that fails does not stop the others.
fn copy_all(
    store: &InstanceStore,
    chosen: &[Found],
    free: Option<u64>,
    system_mb: u64,
    cancel: &AtomicBool,
    report: &mut dyn FnMut(ImportProgress),
) -> ImportResult {
    let mut out = ImportResult::default();
    let go_on = || !cancel.load(Ordering::SeqCst);

    let mut ready = Vec::new();
    for (i, f) in chosen.iter().enumerate() {
        report(ImportProgress {
            phase: Phase::Counting,
            index: i + 1,
            count: chosen.len(),
            name: f.name.clone(),
            done_bytes: 0,
            total_bytes: 0,
        });
        match store.measure(&f.game_dir, &|rel| f.leaves_out(rel), &mut |_| go_on()) {
            Ok(size) => ready.push((f, size)),
            Err(InstanceError::Cancelled) => return ImportResult { cancelled: true, ..out },
            Err(e) => out.failed.push(Failed::new(f, &e)),
        }
    }
    let total_bytes = ready.iter().map(|(_, s)| s.bytes).sum();
    let needed = ready.iter().map(|(_, s)| s.on_disk()).fold(KEEP_FREE, u64::saturating_add);
    if let Some(free) = free.filter(|free| *free < needed) {
        out.no_space = Some(Space { needed, free });
        return out;
    }

    let mut before: u64 = 0;
    let mut last = None::<Instant>;
    for (i, (f, size)) in ready.iter().enumerate() {
        let progress = |done_bytes| ImportProgress {
            phase: Phase::Copying,
            index: i + 1,
            count: ready.len(),
            name: f.name.clone(),
            done_bytes,
            total_bytes,
        };
        report(progress(before));
        let mut done = before;
        let inst = f.instance(game::now(), recommended(f, system_mb));
        let copied = store.take_in(&inst, &f.game_dir, &|rel| f.leaves_out(rel), &mut |bytes| {
            done += bytes;
            if last.is_none_or(|t| t.elapsed() > Duration::from_millis(150)) {
                last = Some(Instant::now());
                report(progress(done));
            }
            go_on()
        });
        match copied {
            Ok(c) => out.imported.push(Imported::new(inst, &c.links)),
            Err(InstanceError::Cancelled) => {
                out.cancelled = true;
                break;
            }
            Err(e) => out.failed.push(Failed::new(f, &e)),
        }
        before += size.bytes;
    }
    out
}

pub(crate) fn display(p: &Path) -> String {
    p.display().to_string()
}

fn recommended(f: &Found, system_mb: u64) -> Memory {
    // 0: the system did not tell.
    if system_mb == 0 {
        return Memory::default();
    }
    Memory::recommended(system_mb, if f.game.loader == Loader::Vanilla { 0 } else { f.mod_count() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbl_core::paths::DataDirs;

    /// Three instances of Prism, the last one with a mod loader.
    fn setup(name: &str) -> (InstanceStore, Vec<Found>, PathBuf) {
        let home = std::env::temp_dir().join(format!("dbl-app-import-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for (i, (name, bytes)) in [("Eins", 10), ("Zwei", 20), ("Drei", 30)].into_iter().enumerate() {
            let d = home.join("prism/instances").join(name);
            std::fs::create_dir_all(d.join("minecraft/mods")).unwrap();
            std::fs::write(d.join("instance.cfg"), format!("name={name}\nlastLaunchTime={}\n", 9_000_000 - i * 1000))
                .unwrap();
            let loader = if i == 2 { r#",{"uid":"net.fabricmc.fabric-loader","version":"0.16.9"}"# } else { "" };
            let pack = format!(r#"{{"components":[{{"uid":"net.minecraft","version":"1.21"}}{loader}]}}"#);
            std::fs::write(d.join("mmc-pack.json"), pack).unwrap();
            std::fs::write(d.join("minecraft/mods/a.jar"), vec![0u8; bytes]).unwrap();
        }
        let found = dbl_import::scan_folder(&home.join("prism")).found;
        assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Eins", "Zwei", "Drei"]);
        (InstanceStore::new(DataDirs::in_home(&home)), found, home)
    }

    fn names(store: &InstanceStore) -> Vec<String> {
        store.list().0.into_iter().map(|i| i.name).collect()
    }

    #[test]
    fn counts_then_copies_and_reports() {
        let (store, found, home) = setup("ok");
        let mut steps = Vec::new();
        let r = copy_all(&store, &found, Some(u64::MAX), 16 * 1024, &AtomicBool::new(false), &mut |p| steps.push(p));
        let got: Vec<_> = r.imported.iter().map(|i| (i.name.as_str(), i.loader)).collect();
        assert_eq!(got, [("Eins", "vanilla"), ("Zwei", "vanilla"), ("Drei", "fabric")]);
        assert!(r.imported.iter().all(|i| store.load(&i.id).unwrap().name == i.name));
        assert!(r.failed.is_empty() && !r.cancelled && r.no_space.is_none());
        assert_eq!(names(&store), ["Eins", "Zwei", "Drei"], "last played first");
        let seen: Vec<_> = steps.iter().map(|p| (p.phase, p.index, p.done_bytes, p.total_bytes)).collect();
        assert_eq!(seen[..3], [1, 2, 3].map(|i| (Phase::Counting, i, 0, 0)));
        assert_eq!(seen[3], (Phase::Copying, 1, 0, 60));
        assert!(seen.contains(&(Phase::Copying, 2, 10, 60)) && seen.contains(&(Phase::Copying, 3, 30, 60)));

        // Memory: vanilla ignores the mods folder, with a loader the mods count.
        let memory = |name: &str| store.list().0.into_iter().find(|i| i.name == name).unwrap().memory;
        assert_eq!(memory("Eins"), Memory::recommended(16 * 1024, 0));
        assert_eq!(memory("Drei"), Memory::recommended(16 * 1024, 1));
        assert_eq!(recommended(&found[0], 0), Memory::default());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn too_little_space_copies_nothing() {
        let (store, found, home) = setup("space");
        let r = copy_all(&store, &found, Some(1000), 0, &AtomicBool::new(false), &mut |_| {});
        assert_eq!(r.no_space, Some(Space { needed: KEEP_FREE + 60 + 3 * 4096, free: 1000 }));
        assert!(r.imported.is_empty() && names(&store).is_empty());
        // The system does not tell how much is free: try it.
        assert_eq!(copy_all(&store, &found[..1], None, 0, &AtomicBool::new(false), &mut |_| {}).imported.len(), 1);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_missing_one_does_not_stop_the_others() {
        let (store, found, home) = setup("missing");
        std::fs::remove_dir_all(&found[1].game_dir).unwrap();
        let r = copy_all(&store, &found, None, 0, &AtomicBool::new(false), &mut |_| {});
        let failed = [Failed { name: "Zwei".into(), code: "INSTANCE_SOURCE_MISSING", path: None }];
        assert_eq!(r.failed, failed);
        assert_eq!(names(&store), ["Eins", "Drei"]);

        // Linked: the same, but the game folders stay where they are.
        let r = link_all(&store, &found, 16 * 1024);
        assert_eq!(r.failed, failed);
        assert_eq!(r.imported.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Eins", "Drei"]);
        let last = store.load(&r.imported[1].id).unwrap();
        assert_eq!(
            (store.game_dir(&last), last.memory),
            (found[2].game_dir.clone(), Memory::recommended(16 * 1024, 1))
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn what_comes_incomplete_is_only_copied() {
        let (store, mut found, home) = setup("copyonly");
        found[0].hints = vec![Hint::SharedFolder];
        found[1].hints = vec![Hint::LoaderUnknown];
        found[2].hints = vec![Hint::GameModified];
        let r = link_all(&store, &found, 0);
        let failed: Vec<_> = r.failed.iter().map(|f| (f.name.as_str(), f.code)).collect();
        assert_eq!(failed, [("Zwei", "IMPORT_COPY_ONLY"), ("Drei", "IMPORT_COPY_ONLY")]);
        assert_eq!(names(&store), ["Eins"]);
        let r = copy_all(&store, &found, None, 0, &AtomicBool::new(false), &mut |_| {});
        assert!(r.failed.is_empty() && r.imported.len() == 3);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn cancel_keeps_what_is_finished() {
        let (store, found, home) = setup("cancel");
        let cancel = AtomicBool::new(false);
        let r = copy_all(&store, &found, None, 0, &cancel, &mut |p| {
            if p.phase == Phase::Copying && p.index == 2 {
                cancel.store(true, Ordering::SeqCst);
            }
        });
        assert!(r.cancelled && r.failed.is_empty() && r.imported.len() == 1);
        assert_eq!(names(&store), ["Eins"]);
        assert_eq!(std::fs::read_dir(home.join(".darkbot-launcher/instances")).unwrap().count(), 1);
        // Already while counting.
        let r = copy_all(&store, &found, None, 0, &cancel, &mut |_| {});
        assert!(r.cancelled && r.imported.is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
