//! Tauri commands for what is in a profile: mods, resource packs, shaders and data packs, from the
//! disk and from Modrinth, and modpacks. The work itself is in `dbl-content`.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dbl_content::known::{Known, Origin};
use dbl_content::modrinth::{loader_names, Modrinth, Page, ProjectInfo, Query, Version};
use dbl_content::mods::{self, Item, Kind, Missing};
use dbl_content::plan::{self, Fit, Planned, Wanted};
use dbl_content::{pack, take, worlds, ContentError};
use dbl_core::instance::{Instance, Loader, PackSource};
use dbl_core::paths::DataDirs;
use dbl_download::hash::sha512_file;
use dbl_download::{Cancel, Downloader, Task};
use dbl_instances::KEEP_FREE;
use dbl_loaders::{LoaderKind, LoaderVersion};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::downloads::{download_options, forward_progress, noted, CommandError, DownloadsState};
use crate::game::{blocking_err, err, loader_name, now, Copying, GameState, InstanceView, INSTANCES_EVENT};

pub struct ContentState {
    modrinth: Result<Arc<Modrinth>, String>,
    files: Result<Arc<Downloader>, String>,
}

impl ContentState {
    pub fn new() -> Self {
        Self {
            modrinth: Modrinth::new().map(Arc::new).map_err(|e| e.to_string()),
            files: Downloader::client_for_hosts(pack::REDIRECTS)
                .map(|c| Arc::new(Downloader::new(c)))
                .map_err(|e| e.to_string()),
        }
    }

    fn modrinth(&self) -> Result<Arc<Modrinth>, CommandError> {
        self.modrinth.clone().map_err(|m| err("error", m))
    }

    /// Loads files, all of them or none that counts: whoever calls puts them in place afterwards.
    async fn fetch(&self, app: &AppHandle, tasks: Vec<Task>, cancel: Cancel) -> Result<(), CommandError> {
        let files = self.files.clone().map_err(|m| err("error", m))?;
        let (tx, forward) = forward_progress(app, "mods");
        let result = files.run(tasks, download_options(app), tx, cancel).await;
        let _ = forward.await;
        result?;
        Ok(())
    }
}

impl From<ContentError> for CommandError {
    fn from(e: ContentError) -> Self {
        err(e.code(), e.to_string())
    }
}

pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tokio::task::spawn_blocking(f).await.map_err(blocking_err)?
}

/// Where one kind of content of a profile is, and what belongs to it.
#[derive(Clone)]
pub struct Place {
    pub inst: Instance,
    pub game_dir: PathBuf,
    dir: PathBuf,
    kind: Kind,
    trash: PathBuf,
    /// Results of reading the files.
    cache: PathBuf,
    /// Whose files they are ([`Known`]).
    known: PathBuf,
}

/// Removed files of a profile wait here, `what` = `mods`, `saves`, …
pub fn trash_dir(dirs: &DataDirs, id: &Uuid, what: &str) -> PathBuf {
    dirs.backups().join("removed").join(id.to_string()).join(what)
}

pub async fn game_dir(state: &GameState, id: &str) -> Result<(Instance, PathBuf), CommandError> {
    let inst = state.load(id).await?;
    let store = state.store().clone();
    let i = inst.clone();
    let dir = blocking(move || Ok(store.open_game_dir(&i)?)).await?;
    Ok((inst, dir))
}

async fn place(state: &GameState, id: &str, kind: Kind, world: Option<&str>) -> Result<Place, CommandError> {
    let (inst, game_dir) = game_dir(state, id).await?;
    let dirs = state.dirs();
    let root = match (kind, world) {
        (Kind::DataPack, Some(world)) => worlds::folder(&game_dir, world)?,
        (Kind::DataPack, None) => return Err(ContentError::NotFound.into()),
        _ => game_dir.clone(),
    };
    let cache = dirs.cache().join("content");
    let name = format!("{}-{}.json", inst.id, kind.folder());
    Ok(Place {
        dir: root.join(kind.folder()),
        trash: trash_dir(dirs, &inst.id, kind.folder()),
        cache: cache.join(name),
        known: cache.join(format!("{}.json", inst.id)),
        kind,
        game_dir,
        inst,
    })
}

impl Place {
    fn items(&self) -> Vec<Item> {
        // Data packs are in several worlds: a shared cache would be written new every time.
        let cache = (self.kind != Kind::DataPack).then_some(self.cache.as_path());
        mods::list(&self.dir, self.kind, loader_name(&self.inst.game.loader), cache)
    }

    /// The loaders as Modrinth names them; empty: any.
    fn loaders(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::Mod => loader_names(loader_name(&self.inst.game.loader), &self.inst.game.minecraft),
            Kind::ResourcePack => &["minecraft"],
            Kind::Shader => &["iris", "optifine"],
            Kind::DataPack => &["datapack"],
        }
    }

    /// Mods need a mod loader. Without one Modrinth would offer those for any.
    fn has_no_loader(&self) -> bool {
        self.kind == Kind::Mod && self.loaders().is_empty()
    }

    fn fit(&self) -> Fit<'_> {
        Fit { loaders: self.loaders(), minecraft: &self.inst.game.minecraft }
    }
}

/// Mods may only change while the game does not run (Windows would refuse, other systems would mix
/// old and new). Packs can be exchanged in the running game.
fn hold<'a>(state: &'a GameState, id: Uuid, kind: Kind) -> Result<Option<Copying<'a>>, CommandError> {
    if kind != Kind::Mod && state.is_running(&id) {
        return Ok(None);
    }
    state.begin_copy(id).map(Some)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    #[serde(flatten)]
    item: Item,
    origin: Option<Origin>,
    /// Made for another Minecraft version, as Modrinth says.
    wrong_version: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentView {
    items: Vec<ItemView>,
    missing: Vec<Missing>,
    /// Files nobody has asked Modrinth about yet ([`content_identify`]).
    unknown: usize,
    /// Shader packs do nothing without a mod that can show them.
    shader_mod_missing: bool,
    loader_too_old: Option<LoaderTooOld>,
}

/// Mods in this profile need a newer Fabric Loader: the game would not start.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderTooOld {
    has: String,
    /// The highest version one of them asks for.
    needs: String,
    needed_by: Vec<String>,
}

fn loader_too_old(loader: &Loader, items: &[Item]) -> Option<LoaderTooOld> {
    use dbl_loaders::compare_versions;
    let Loader::Fabric { version: has } = loader else { return None };
    let too_new = |i: &&Item| i.meta.min_loader.as_ref().is_some_and(|min| compare_versions(min, has).is_gt());
    let needy: Vec<&Item> = items.iter().filter(|i| i.enabled).filter(too_new).collect();
    let needs = needy.iter().filter_map(|i| i.meta.min_loader.as_ref()).max_by(|a, b| compare_versions(a, b))?.clone();
    let needed_by = needy.iter().map(|i| i.meta.name.clone().unwrap_or_else(|| i.file.clone())).collect();
    Some(LoaderTooOld { has: has.clone(), needs, needed_by })
}

/// The newest finished Fabric Loader, if these mods need a newer one than `loader` and it is enough for them.
fn better_loader(loader: &Loader, items: &[Item], versions: &[LoaderVersion]) -> Option<Loader> {
    let needs = loader_too_old(loader, items)?.needs;
    let newest = versions.iter().find(|v| v.stable)?.version.clone();
    (!dbl_loaders::compare_versions(&newest, &needs).is_lt()).then_some(Loader::Fabric { version: newest })
}

fn view(place: &Place) -> ContentView {
    let items = place.items();
    let known = Known::load(&place.known);
    let missing = if place.kind == Kind::Mod { mods::missing(&items) } else { Vec::new() };
    let loader_too_old = if place.kind == Kind::Mod { loader_too_old(&place.inst.game.loader, &items) } else { None };
    let unknown = items.iter().filter(|i| known.is_new(place.kind, i)).count();
    let shader_mod_missing = place.kind == Kind::Shader && !items.is_empty() && !has_shader_mod(place);
    let items = items.into_iter().map(|item| {
        let origin = known.origin(place.kind, &item).cloned();
        let wrong_version = origin.as_ref().is_some_and(|o| !o.fits(&place.inst.game.minecraft));
        ItemView { item, origin, wrong_version }
    });
    ContentView { items: items.collect(), missing, unknown, shader_mod_missing, loader_too_old }
}

fn has_shader_mod(place: &Place) -> bool {
    let dir = place.game_dir.join(Kind::Mod.folder());
    let there = mods::list(&dir, Kind::Mod, loader_name(&place.inst.game.loader), None);
    let one = |i: &Item| ["iris", "oculus", "optifine", "optifabric"].iter().any(|m| i.meta.provides.contains(*m));
    there.iter().any(|i| i.enabled && (one(i) || i.file.to_ascii_lowercase().contains("optifine")))
}

#[tauri::command]
pub async fn content_list(
    state: State<'_, GameState>,
    id: String,
    kind: Kind,
    world: Option<String>,
) -> Result<ContentView, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    blocking(move || Ok(view(&place))).await
}

/// Asks Modrinth whose the files are nobody knows yet. Only their checksums are sent. Afterwards
/// they have a title, a picture, and updates can be found.
#[tauri::command]
pub async fn content_identify(
    state: State<'_, GameState>,
    content: State<'_, ContentState>,
    id: String,
    kind: Kind,
    world: Option<String>,
) -> Result<ContentView, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    identify(&content, &place).await?;
    blocking(move || Ok(view(&place))).await
}

async fn identify(content: &ContentState, place: &Place) -> Result<(), CommandError> {
    let kind = place.kind;
    let p = place.clone();
    let mut known = blocking(move || {
        let mut known = Known::load(&p.known);
        for item in p.items().iter().filter(|i| known.is_new(kind, i)).cloned().collect::<Vec<_>>() {
            // Gone again meanwhile: nothing to know.
            if let Ok(hash) = sha512_file(&p.dir.join(&item.file)) {
                known.set_hash(kind, &item, hash);
            }
        }
        known.save(&p.known);
        Ok(known)
    })
    .await?;
    let p = place.clone();
    let items = blocking(move || Ok(p.items())).await?;
    let new = items.iter().filter(|i| known.is_new(kind, i)).filter_map(|i| known.hash(kind, i).cloned());
    let hashes: Vec<String> = new.collect::<BTreeSet<_>>().into_iter().collect();
    if hashes.is_empty() {
        return Ok(());
    }
    let api = content.modrinth()?;
    let versions = api.by_hash(&hashes).await?;
    let origins = origins(&api, versions.values()).await?;
    for hash in hashes {
        let origin = versions.get(&hash).and_then(|v| origins.get(&v.id)).cloned();
        known.set_origin(hash, origin);
    }
    let file = place.known.clone();
    blocking(move || {
        known.save(&file);
        Ok(())
    })
    .await
}

/// A profile something from Modrinth could go into.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    id: Uuid,
    /// It has it already.
    there: bool,
    /// There is a version for its Minecraft version and its loader.
    fits: bool,
}

/// All profiles, with the answer whether they have this project and whether there is a version for
/// them. One that cannot be opened (its folder is gone) is missing.
#[tauri::command]
pub async fn content_targets(
    state: State<'_, GameState>,
    content: State<'_, ContentState>,
    project: String,
    kind: Kind,
) -> Result<Vec<Target>, CommandError> {
    let store = state.store().clone();
    let (all, _) = blocking(move || Ok(store.list())).await?;
    let mut places = Vec::new();
    for inst in &all {
        places.extend(place(&state, &inst.id.to_string(), kind, None).await.ok());
    }
    let loaders: BTreeSet<&str> = places.iter().flat_map(|p| p.loaders().iter().copied()).collect();
    let minecraft: BTreeSet<&str> = places.iter().map(|p| p.inst.game.minecraft.as_str()).collect();
    let versions = if loaders.is_empty() {
        Vec::new()
    } else {
        let (loaders, minecraft): (Vec<_>, Vec<_>) = (loaders.into_iter().collect(), minecraft.into_iter().collect());
        let list = async { Ok(content.modrinth()?.versions(&project, &loaders, &minecraft).await?) }.await;
        noted("Versionen bei Modrinth", list)?
    };
    let mut targets = Vec::new();
    for place in places {
        // What Modrinth does not tell now, it may tell the next time.
        let _ = identify(&content, &place).await;
        let fits = !place.loaders().is_empty() && versions.iter().any(|v| place.fit().takes(v));
        let (id, project) = (place.inst.id, project.clone());
        let there = blocking(move || {
            let known = Known::load(&place.known);
            let same = |i: &Item| known.origin(place.kind, i).is_some_and(|o| o.project_id == project);
            Ok(place.items().iter().any(same))
        });
        targets.push(Target { id, there: there.await?, fits });
    }
    Ok(targets)
}

/// Versions with the title and picture of their projects, by version id.
async fn origins(
    api: &Modrinth,
    versions: impl Iterator<Item = &Version>,
) -> Result<HashMap<String, Origin>, CommandError> {
    let versions: Vec<&Version> = versions.collect();
    let ids: Vec<String> = versions.iter().map(|v| v.project_id.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let projects = if ids.is_empty() { Vec::new() } else { api.projects(&ids).await? };
    let project = |id: &str| projects.iter().find(|p| p.project_id == id);
    Ok(versions.into_iter().map(|v| (v.id.clone(), Origin::new(v, project(&v.project_id)))).collect())
}

#[tauri::command]
pub async fn content_set_enabled(
    state: State<'_, GameState>,
    id: String,
    kind: Kind,
    world: Option<String>,
    file: String,
    on: bool,
) -> Result<String, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    let _busy = hold(&state, place.inst.id, kind)?;
    blocking(move || Ok(mods::set_enabled(&place.dir, kind, &file, on)?)).await
}

/// Into the trash of the profile. Returns the key for [`content_restore`].
#[tauri::command]
pub async fn content_remove(
    state: State<'_, GameState>,
    id: String,
    kind: Kind,
    world: Option<String>,
    file: String,
) -> Result<String, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    let _busy = hold(&state, place.inst.id, kind)?;
    blocking(move || Ok(mods::remove(&place.dir, kind, &file, &place.trash, now())?)).await
}

#[tauri::command]
pub async fn content_restore(
    state: State<'_, GameState>,
    id: String,
    kind: Kind,
    world: Option<String>,
    key: String,
) -> Result<String, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    let _busy = hold(&state, place.inst.id, kind)?;
    blocking(move || Ok(mods::put_back(&place.dir, &place.trash, &key)?)).await
}

#[derive(Serialize)]
pub struct Added {
    files: Vec<String>,
    /// What did not work, with the reason.
    failed: Vec<Failed>,
}

#[derive(Serialize)]
pub struct Failed {
    file: String,
    error: CommandError,
}

/// Copies files the player picked or dragged into the window.
#[tauri::command]
pub async fn content_add_files(
    state: State<'_, GameState>,
    id: String,
    kind: Kind,
    world: Option<String>,
    paths: Vec<String>,
) -> Result<Added, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    let _busy = hold(&state, place.inst.id, kind)?;
    blocking(move || {
        let mut added = Added { files: Vec::new(), failed: Vec::new() };
        for path in paths.iter().map(Path::new) {
            match mods::add(&place.dir, kind, path) {
                Ok(name) => added.files.push(name),
                Err(e) => {
                    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    added.failed.push(Failed { file, error: e.into() });
                }
            }
        }
        Ok(added)
    })
    .await
}

#[tauri::command]
pub async fn mods_search(content: State<'_, ContentState>, query: Query) -> Result<Page, CommandError> {
    let page = async { Ok(content.modrinth()?.search(&query).await?) }.await;
    noted("Suche bei Modrinth", page)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    id: String,
    number: String,
    name: String,
    kind: String,
    loaders: Vec<String>,
    minecraft: Vec<String>,
    published: String,
    size: u64,
}

/// The versions of a project, newest first; `loaders` and `minecraft` empty: all of them.
#[tauri::command]
pub async fn mods_versions(
    content: State<'_, ContentState>,
    project: String,
    loaders: Vec<String>,
    minecraft: Vec<String>,
) -> Result<Vec<VersionView>, CommandError> {
    let strs = |v: &[String]| v.iter().map(String::clone).collect::<Vec<_>>();
    let (loaders, minecraft) = (strs(&loaders), strs(&minecraft));
    let loaders: Vec<&str> = loaders.iter().map(String::as_str).collect();
    let minecraft: Vec<&str> = minecraft.iter().map(String::as_str).collect();
    let list = async { Ok(content.modrinth()?.versions(&project, &loaders, &minecraft).await?) }.await;
    let view = |v: Version| VersionView {
        size: v.file().map_or(0, |f| f.size),
        id: v.id,
        number: v.version_number,
        name: v.name,
        kind: v.version_type,
        loaders: v.loaders,
        minecraft: v.game_versions,
        published: v.date_published,
    };
    Ok(noted("Versionen bei Modrinth", list)?.into_iter().take(200).map(view).collect())
}

/// Opens a project's page in the browser.
#[tauri::command]
pub async fn mods_open_page(app: AppHandle, slug: String) -> Result<(), CommandError> {
    let ok =
        !slug.is_empty() && slug.len() <= 64 && slug.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    if !ok {
        return Err(ContentError::Unknown.into());
    }
    app.opener()
        .open_url(format!("https://modrinth.com/project/{slug}"), None::<&str>)
        .map_err(|e| err("BROWSER_OPEN_FAILED", e.to_string()))
}

#[derive(Deserialize)]
pub struct Wish {
    project: String,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Default, Serialize)]
pub struct Installed {
    /// Titles of what came in.
    added: Vec<String>,
    /// Needed or wanted, but there is no version for this profile.
    missing: Vec<String>,
    /// These two do not get along.
    conflicts: Vec<(String, String)>,
}

/// A folder for files on their way, gone when this is dropped.
struct Staging(PathBuf);

impl Staging {
    fn new(dirs: &DataDirs) -> Self {
        Self(dirs.cache().join("new").join(Uuid::new_v4().to_string()))
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Installs projects with everything they need. `optional`: what has no fitting version is only left
/// out (for the recommended ones).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn content_install(
    app: AppHandle,
    state: State<'_, GameState>,
    downloads: State<'_, DownloadsState>,
    content: State<'_, ContentState>,
    id: String,
    kind: Kind,
    world: Option<String>,
    wanted: Vec<Wish>,
    optional: bool,
) -> Result<Installed, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    let wanted = wanted.into_iter().map(|w| Wanted { project: w.project, version: w.version, optional }).collect();
    let _busy = hold(&state, place.inst.id, kind)?;
    let done = downloads.alone(&app, |cancel| install(&app, &state, &content, &place, wanted, cancel)).await;
    let done = noted("Mods laden", done)?;
    log::info!("Profil {}: {} Dateien dazu", place.inst.id, done.added.len());
    Ok(done)
}

async fn install(
    app: &AppHandle,
    state: &GameState,
    content: &ContentState,
    place: &Place,
    wanted: Vec<Wanted>,
    cancel: Cancel,
) -> Result<Installed, CommandError> {
    if place.has_no_loader() {
        let what = wanted.into_iter().next().map_or_else(String::new, |w| w.project);
        return Err(ContentError::NoVersion(what).into());
    }
    let api = content.modrinth()?;
    let kind = place.kind;
    let p = place.clone();
    let (items, known) = blocking(move || Ok((p.items(), Known::load(&p.known)))).await?;
    let project = |i: &Item| known.origin(kind, i).map(|o| o.project_id.clone());
    let there: BTreeSet<String> = items.iter().filter_map(project).collect();
    let plan = tokio::select! {
        plan = plan::plan(&api, place.fit(), &wanted, &there) => plan?,
        () = cancel.cancelled() => return Err(err("cancelled", "Abgebrochen.")),
    };
    // A shader pack names the mod it needs, a mod sometimes a resource pack: those belong elsewhere.
    let (files, elsewhere): (Vec<Planned>, Vec<Planned>) = plan
        .files
        .into_iter()
        .partition(|f| kind.fits(&f.file.filename) && (kind == Kind::Mod || f.needed_by.is_none()));
    if let Some(wrong) = elsewhere.iter().find(|f| f.needed_by.is_none()) {
        return Err(ContentError::BadFile(wrong.file.filename.clone()).into());
    }

    let staging = Staging::new(state.dirs());
    let tasks = files.iter().map(|f| plan::task(&f.file, staging.0.join(&f.file.filename))).collect();
    content.fetch(app, tasks, cancel.clone()).await?;
    if cancel.is_cancelled() {
        return Err(err("cancelled", "Abgebrochen."));
    }

    // Who they are, for the list; without an answer it is asked again later.
    let ids: Vec<String> = files
        .iter()
        .map(|f| f.project.clone())
        .chain(plan.impossible.iter().cloned())
        .chain(plan.conflicts.iter().flat_map(|(a, b)| [a.clone(), b.clone()]))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let infos = api.projects(&ids).await.unwrap_or_default();
    let title =
        |id: &String| infos.iter().find(|p| p.project_id == *id).map_or_else(|| id.clone(), |p| p.title.clone());
    let added = files.iter().map(|f| title(&f.project)).collect();

    let p = place.clone();
    let from = staging.0.clone();
    let projects = infos.clone();
    blocking(move || {
        put_in_place(&p, &known, &items, &files, &from)?;
        remember(&p, &files, &projects);
        Ok(())
    })
    .await?;
    Ok(Installed {
        added,
        missing: plan.impossible.iter().map(title).collect(),
        conflicts: plan.conflicts.iter().map(|(a, b)| (title(a), title(b))).collect(),
    })
}

/// Moves loaded files into the profile. Older versions of the same project go into the trash. If one
/// file does not work, everything is as before.
fn put_in_place(
    place: &Place,
    known: &Known,
    items: &[Item],
    files: &[Planned],
    from: &Path,
) -> Result<(), CommandError> {
    std::fs::create_dir_all(&place.dir).map_err(ContentError::from)?;
    let mut old: Vec<String> = Vec::new();
    let mut new: Vec<PathBuf> = Vec::new();
    let result = files.iter().try_for_each(|f| -> Result<(), ContentError> {
        let same = |i: &&Item| known.origin(place.kind, i).is_some_and(|o| o.project_id == f.project);
        let mut enabled = f.needed_by.is_some() || !items.iter().any(|i| same(&i));
        for item in items.iter().filter(same) {
            enabled |= item.enabled;
            old.push(mods::remove(&place.dir, place.kind, &item.file, &place.trash, now())?);
        }
        let name = &f.file.filename;
        let off = format!("{name}.disabled");
        // A file of this name that is not known to be the same project: exactly the same file may
        // be replaced, another one stays.
        for there in [name, &off] {
            let path = place.dir.join(there);
            if path.exists() {
                if !sha512_file(&path)?.eq_ignore_ascii_case(&f.file.hashes.sha512) {
                    return Err(ContentError::Exists(there.clone()));
                }
                old.push(mods::remove(&place.dir, place.kind, there, &place.trash, now())?);
            }
        }
        let to = place.dir.join(if enabled { name } else { &off });
        mods::move_to(&from.join(name), &to)?;
        new.push(to);
        Ok(())
    });
    if let Err(e) = result {
        for path in new {
            let _ = std::fs::remove_file(path);
        }
        for key in old {
            let _ = mods::put_back(&place.dir, &place.trash, &key);
        }
        return Err(e.into());
    }
    Ok(())
}

/// Where the new files come from is known already, nobody has to ask for it again. A project without an
/// answer is asked for later.
fn remember(place: &Place, files: &[Planned], infos: &[ProjectInfo]) {
    let items = place.items();
    let mut known = Known::load(&place.known);
    for f in files {
        let Some(info) = infos.iter().find(|p| p.project_id == f.project) else { continue };
        let name = |i: &&Item| i.file.strip_suffix(".disabled").unwrap_or(&i.file) == f.file.filename;
        let Some(item) = items.iter().find(name) else { continue };
        let (title, slug, icon_url) = (info.title.clone(), info.slug.clone(), info.icon_url.clone());
        let sha512 = f.file.hashes.sha512.to_ascii_lowercase();
        known.set_hash(place.kind, item, sha512.clone());
        known.set_origin(sha512, Some(Origin { title, slug, icon_url, ..f.origin.clone() }));
    }
    known.save(&place.known);
}

/// Loads what the switched-on mods need and do not find.
#[tauri::command]
pub async fn content_add_missing(
    app: AppHandle,
    state: State<'_, GameState>,
    downloads: State<'_, DownloadsState>,
    content: State<'_, ContentState>,
    id: String,
) -> Result<Installed, CommandError> {
    let place = place(&state, &id, Kind::Mod, None).await?;
    let p = place.clone();
    let (wanted, guesses) = blocking(move || {
        let (items, known) = (p.items(), Known::load(&p.known));
        let there: BTreeSet<&str> =
            items.iter().filter_map(|i| known.origin(Kind::Mod, i)).map(|o| o.project_id.as_str()).collect();
        let missing: Vec<Missing> = mods::missing(&items).into_iter().filter(|m| m.disabled.is_none()).collect();
        let needy = items.iter().filter(|i| i.enabled && missing.iter().any(|m| i.meta.needs.contains(&m.id)));
        let named: BTreeSet<String> = needy
            .filter_map(|i| known.origin(Kind::Mod, i))
            .flat_map(|o| o.needs.iter())
            .filter(|p| !there.contains(p.as_str()))
            .cloned()
            .collect();
        // Nothing named by Modrinth: most projects are called like their mod there.
        let guesses: Vec<String> = if named.is_empty() { missing.into_iter().map(|m| m.id).collect() } else { vec![] };
        Ok((named, guesses))
    })
    .await?;
    let slug = |id: &String| if id == "fabric" { "fabric-api".to_string() } else { id.replace('_', "-") };
    let all = wanted.into_iter().chain(guesses.iter().map(slug));
    let wanted: Vec<Wanted> = all.map(|project| Wanted { project, version: None, optional: true }).collect();
    if wanted.is_empty() {
        return Ok(Installed::default());
    }
    let _busy = hold(&state, place.inst.id, Kind::Mod)?;
    let done = downloads.alone(&app, |cancel| install(&app, &state, &content, &place, wanted, cancel)).await;
    noted("Fehlende Mods laden", done)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    file: String,
    project_id: String,
    version_id: String,
    number: String,
}

async fn updates(content: &ContentState, place: &Place) -> Result<Vec<Update>, CommandError> {
    if place.has_no_loader() {
        return Ok(Vec::new());
    }
    let p = place.clone();
    let files: Vec<(String, String, Origin)> = blocking(move || {
        let known = Known::load(&p.known);
        let one = |i: Item| Some((known.hash(p.kind, &i)?.clone(), known.origin(p.kind, &i)?.clone(), i.file));
        Ok(p.items().into_iter().filter_map(one).map(|(hash, origin, file)| (hash, file, origin)).collect())
    })
    .await?;
    let api = content.modrinth()?;
    let mut found: HashMap<String, Version> = HashMap::new();
    // Whoever has a finished version does not want a test version.
    for finished in [true, false] {
        let hashes = files.iter().filter(|(_, _, o)| (o.kind == "release") == finished);
        let hashes: Vec<String> = hashes.map(|(h, _, _)| h.clone()).collect();
        if !hashes.is_empty() {
            found.extend(api.updates(&hashes, place.loaders(), &place.inst.game.minecraft, finished).await?);
        }
    }
    let one = |(hash, file, origin): (String, String, Origin)| {
        let v = found.get(&hash).filter(|v| origin.is_older_than(v, &place.inst.game.minecraft))?;
        let (project_id, version_id) = (v.project_id.clone(), v.id.clone());
        Some(Update { file, project_id, version_id, number: v.version_number.clone() })
    };
    Ok(files.into_iter().filter_map(one).collect())
}

/// Newer versions of the files Modrinth knows, for the profile's Minecraft version and loader.
#[tauri::command]
pub async fn content_updates(
    state: State<'_, GameState>,
    content: State<'_, ContentState>,
    id: String,
    kind: Kind,
    world: Option<String>,
) -> Result<Vec<Update>, CommandError> {
    let place = place(&state, &id, kind, world.as_deref()).await?;
    noted("Nach neuen Mod-Versionen sehen", updates(&content, &place).await)
}

/// A modpack as a new profile, from a file on this computer.
#[tauri::command]
pub async fn pack_import(
    app: AppHandle,
    state: State<'_, GameState>,
    downloads: State<'_, DownloadsState>,
    content: State<'_, ContentState>,
    path: String,
) -> Result<InstanceView, CommandError> {
    let path = PathBuf::from(path);
    let _busy = state.begin_copy(Uuid::new_v4())?;
    let done = downloads.alone(&app, |cancel| build_pack(&app, &state, &downloads, &content, path, None, cancel)).await;
    finish_pack(&app, noted("Modpack importieren", done)?)
}

/// A modpack from Modrinth as a new profile. `version`: none = the newest finished one.
#[tauri::command]
pub async fn pack_install(
    app: AppHandle,
    state: State<'_, GameState>,
    downloads: State<'_, DownloadsState>,
    content: State<'_, ContentState>,
    project: String,
    version: Option<String>,
) -> Result<InstanceView, CommandError> {
    let _busy = state.begin_copy(Uuid::new_v4())?;
    let job = |cancel: Cancel| async {
        let api = content.modrinth()?;
        let version = match version {
            Some(v) => api.version(&v).await?,
            None => {
                let all = api.versions(&project, &[], &[]).await?;
                plan::best(&all).cloned().ok_or_else(|| ContentError::NoVersion(project.clone()))?
            }
        };
        let file = version.files.iter().filter(|f| f.filename.to_ascii_lowercase().ends_with(".mrpack"));
        let file = file.max_by_key(|f| f.primary).ok_or_else(|| ContentError::NoVersion(version.name.clone()))?;
        let staging = Staging::new(state.dirs());
        let path = staging.0.join("paket.mrpack");
        content.fetch(&app, vec![plan::task(plan::checked(file)?, path.clone())], cancel.clone()).await?;
        build_pack(&app, &state, &downloads, &content, path, Some(version.clone()), cancel).await
    };
    let done = downloads.alone(&app, job).await;
    finish_pack(&app, noted("Modpack laden", done)?)
}

fn finish_pack(app: &AppHandle, inst: Instance) -> Result<InstanceView, CommandError> {
    log::info!("Profil {} aus einem Modpack angelegt ({})", inst.id, inst.game.minecraft);
    let _ = app.emit(INSTANCES_EVENT, ());
    crate::shell::refresh_tray(app);
    Ok(InstanceView::new(&inst, None))
}

async fn build_pack(
    app: &AppHandle,
    state: &GameState,
    downloads: &DownloadsState,
    content: &ContentState,
    path: PathBuf,
    version: Option<Version>,
    cancel: Cancel,
) -> Result<Instance, CommandError> {
    let p = path.clone();
    let (pack, hash) = blocking(move || Ok((pack::read(&p)?, sha512_file(&p).map_err(ContentError::from)?))).await?;
    let store = state.store().clone();
    let needed = pack.bytes.saturating_add(KEEP_FREE);
    let space = blocking(move || Ok(store.free_space())).await?;
    if space.is_some_and(|free| free < needed) {
        return Err(dbl_instances::InstanceError::NoSpace.into());
    }
    // From a file: perhaps Modrinth knows it (offline it stays a file).
    let api = content.modrinth()?;
    let version = match version {
        Some(v) => Some(v),
        None => api.by_hash(std::slice::from_ref(&hash)).await.ok().and_then(|mut found| found.remove(&hash)),
    };
    let mut inst = Instance::new(pack.name.clone(), pack.minecraft.clone(), now());
    inst.game.loader = pack.loader.clone();
    inst.source = Some(match &version {
        Some(v) => {
            PackSource { platform: "modrinth".into(), project_id: v.project_id.clone(), version_id: v.id.clone() }
        }
        None => PackSource { platform: "file".into(), project_id: String::new(), version_id: pack.version.clone() },
    });

    let (store, i) = (state.store().clone(), inst.clone());
    let (building, dir) = blocking(move || {
        let building = store.begin(&i)?;
        let dir = building.open_game_dir()?;
        Ok((building, dir))
    })
    .await?;
    content.fetch(app, pack.tasks(&dir), cancel.clone()).await?;
    let mods_dir = dir.join(Kind::Mod.folder());
    let (p, d) = (path, dir);
    blocking(move || Ok(pack::unpack(&p, &d)?)).await?;
    if cancel.is_cancelled() {
        return Err(err("cancelled", "Abgebrochen."));
    }
    // Some packs name a Fabric Loader that is too old for their own mods: the game would not start. If the list
    // cannot be loaded now, the pack's own stays and the list of mods tells it.
    let loader = inst.game.loader.clone();
    let items = blocking(move || Ok(mods::list(&mods_dir, Kind::Mod, loader_name(&loader), None))).await?;
    if loader_too_old(&inst.game.loader, &items).is_some() {
        let found = match downloads.loaders() {
            Ok(client) => client.versions(LoaderKind::Fabric, &pack.minecraft, &cancel).await.ok(),
            Err(_) => None,
        };
        if let Some(better) = found.and_then(|list| better_loader(&inst.game.loader, &items, &list)) {
            log::info!("Modpack: {:?} reicht den Mods nicht, genommen wird {better:?}", inst.game.loader);
            inst.game.loader = better;
        }
    }
    if cancel.is_cancelled() {
        return Err(err("cancelled", "Abgebrochen."));
    }
    let (i, store) = (inst.clone(), state.store().clone());
    blocking(move || Ok(building.finish(&i)?)).await?;
    // The pack's own picture. Without it the profile gets one of ours.
    if let Some(bytes) = pack_picture(app, state, content, &api, version.as_ref()).await {
        let id = inst.id;
        if let Ok(with_picture) = blocking(move || Ok(store.set_picture(&id, &bytes, now())?)).await {
            inst = with_picture;
        }
    }
    Ok(inst)
}

async fn pack_picture(
    app: &AppHandle,
    state: &GameState,
    content: &ContentState,
    api: &Modrinth,
    version: Option<&Version>,
) -> Option<Vec<u8>> {
    let project = version?.project_id.clone();
    let url = api.projects(&[project]).await.ok()?.pop()?.icon_url?;
    let staging = Staging::new(state.dirs());
    let path = staging.0.join("bild");
    content.fetch(app, vec![Task::new(url, &path, None, None)], Cancel::default()).await.ok()?;
    let small = std::fs::metadata(&path).ok()?.len() <= dbl_instances::MAX_PICTURE_BYTES;
    small.then(|| std::fs::read(&path).ok()).flatten()
}

/// Is this file a modpack, or a profile that was exported here?
#[tauri::command]
pub async fn pack_check(path: String) -> Result<bool, CommandError> {
    blocking(move || Ok(pack::is_pack(Path::new(&path)))).await
}

/// Copies mods, worlds and so on from another profile. What is there already stays.
#[tauri::command]
pub async fn content_take(
    state: State<'_, GameState>,
    id: String,
    from: String,
    parts: Vec<take::Part>,
) -> Result<take::Taken, CommandError> {
    let (to, to_dir) = game_dir(&state, &id).await?;
    let (from, from_dir) = game_dir(&state, &from).await?;
    // Neither of the two may run: the game changes its worlds all the time.
    let _to = state.begin_copy(to.id)?;
    let _from = state.begin_copy(from.id)?;
    let taken = blocking(move || {
        let needed = take::measure(&from_dir, &parts).bytes.saturating_add(KEEP_FREE);
        // A linked folder can be on another drive than the profiles.
        if dbl_instances::free_space_at(&to_dir).is_some_and(|free| free < needed) {
            return Err(dbl_instances::InstanceError::NoSpace.into());
        }
        Ok(take::take(&from_dir, &to_dir, &parts)?)
    });
    noted("Aus anderem Profil übernehmen", taken.await)
}

/// The picture of a file, for `pictures.rs`.
pub fn icon(place: &Place, file: &str) -> Option<Vec<u8>> {
    mods::picture(&place.dir, place.kind, file).ok()
}

pub async fn icon_place(state: &GameState, id: &str, kind: Kind) -> Option<Place> {
    place(state, id, kind, None).await.ok()
}

/// Projects that fit most profiles, for the bundle of recommended mods: found by name at Modrinth, so
/// the window can show them before anything is loaded.
#[tauri::command]
pub async fn mods_projects(
    content: State<'_, ContentState>,
    slugs: Vec<String>,
) -> Result<Vec<dbl_content::modrinth::ProjectInfo>, CommandError> {
    Ok(content.modrinth()?.projects(&slugs).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(file: &str, enabled: bool) -> Item {
        Item {
            file: file.into(),
            enabled,
            is_folder: false,
            bytes: 1,
            changed: 0,
            wrong_loader: false,
            meta: Default::default(),
        }
    }

    fn planned(project: &str, name: &str, sha512: &str) -> Planned {
        let file = serde_json::json!({ "hashes": { "sha512": sha512 }, "url": "https://cdn.modrinth.com/x", "filename": name, "size": 3 });
        Planned {
            project: project.into(),
            version: "v2".into(),
            number: "2".into(),
            file: serde_json::from_value(file).unwrap(),
            needed_by: None,
            origin: origin(project),
        }
    }

    fn origin(project: &str) -> Origin {
        let v = serde_json::json!({ "id": "v1", "project_id": project, "version_number": "1", "game_versions": ["1.21.10"] });
        Origin::new(&serde_json::from_value(v).unwrap(), None)
    }

    #[test]
    fn a_mod_can_need_a_newer_loader() {
        let needs = |name: &str, min: Option<&str>, on: bool| {
            let mut i = item(name, on);
            i.meta.min_loader = min.map(str::to_string);
            i
        };
        let mods = [
            needs("kotlin.jar", Some("0.19.5"), true),
            needs("lampe.jar", Some("0.19.10"), true),
            needs("alt.jar", Some("0.15.0"), true),
            needs("frei.jar", None, true),
            needs("aus.jar.disabled", Some("9.0.0"), false),
        ];
        let fabric = |v: &str| Loader::Fabric { version: v.into() };
        let found = loader_too_old(&fabric("0.19.2"), &mods).unwrap();
        assert_eq!((found.has.as_str(), found.needs.as_str()), ("0.19.2", "0.19.10"));
        assert_eq!(found.needed_by, ["kotlin.jar", "lampe.jar"]);
        assert_eq!(loader_too_old(&fabric("0.20.1"), &mods), None);
        // A new profile from a modpack takes the newest finished one, if that is enough.
        let list = |all: &[(&str, bool)]| -> Vec<LoaderVersion> {
            let one = |&(v, stable): &(&str, bool)| LoaderVersion { version: v.into(), stable, recommended: false };
            all.iter().map(one).collect()
        };
        let known = list(&[("0.21.0-beta.1", false), ("0.20.1", true), ("0.19.10", true)]);
        assert_eq!(better_loader(&fabric("0.19.2"), &mods, &known), Some(fabric("0.20.1")));
        assert_eq!(better_loader(&fabric("0.19.10"), &mods, &known), None, "what is enough stays");
        assert_eq!(better_loader(&fabric("0.19.2"), &mods, &list(&[("0.19.5", true)])), None, "would not help");
        assert_eq!(better_loader(&fabric("0.19.2"), &mods, &[]), None);
        // Quilt counts differently; it judges itself.
        assert_eq!(loader_too_old(&Loader::Quilt { version: "0.1.0".into() }, &mods), None);
    }

    #[test]
    fn without_a_mod_loader_there_are_no_mods_to_load() {
        let none = |loader: Loader, kind: Kind| {
            let mut inst = Instance::new("A", "1.12.2", 0);
            inst.game.loader = loader;
            let dir = PathBuf::new();
            Place {
                inst,
                game_dir: dir.clone(),
                dir: dir.clone(),
                kind,
                trash: dir.clone(),
                cache: dir.clone(),
                known: dir,
            }
            .has_no_loader()
        };
        let version = || "1".to_string();
        // Mods can lie in there all the same. Modrinth would take "no loader" for "any loader".
        for loader in
            [Loader::Vanilla, Loader::OptiFine { version: version() }, Loader::LiteLoader { version: version() }]
        {
            assert!(none(loader.clone(), Kind::Mod) && !none(loader, Kind::ResourcePack));
        }
        for loader in [Loader::Fabric { version: version() }, Loader::NeoForge { version: version() }] {
            assert!(!none(loader, Kind::Mod));
        }
    }

    #[test]
    fn a_new_version_replaces_the_old_one_or_nothing_changes() {
        let home = std::env::temp_dir().join(format!("dbl-app-content-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let place = Place {
            inst: Instance::new("A", "1.21.10", 0),
            game_dir: home.clone(),
            dir: home.join("mods"),
            kind: Kind::Mod,
            trash: home.join("trash"),
            cache: home.join("cache.json"),
            known: home.join("known.json"),
        };
        let from = home.join("new");
        let names = || {
            let mut n: Vec<String> =
                std::fs::read_dir(&place.dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            n.sort();
            n
        };
        for dir in [&place.dir, &from] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let mut known = Known::default();
        let mut items = Vec::new();
        for (file, enabled) in [("a-1.jar", true), ("b-1.jar.disabled", false)] {
            std::fs::write(place.dir.join(file), "alt").unwrap();
            let i = item(file, enabled);
            known.set_hash(Kind::Mod, &i, file.into());
            known.set_origin(file.into(), Some(origin(&file[..1])));
            items.push(i);
        }
        for file in ["a-2.jar", "b-2.jar", "c.jar"] {
            std::fs::write(from.join(file), "neu").unwrap();
        }
        // The last one is not there: the first two go back.
        std::fs::write(place.dir.join("c.jar"), "von Hand").unwrap();
        let all = [planned("a", "a-2.jar", ""), planned("b", "b-2.jar", ""), planned("c", "c.jar", "anders")];
        let e = put_in_place(&place, &known, &items, &all, &from).unwrap_err();
        assert_eq!(e.code, "CONTENT_EXISTS");
        assert_eq!(names(), ["a-1.jar", "b-1.jar.disabled", "c.jar"]);
        assert_eq!(std::fs::read_to_string(place.dir.join("c.jar")).unwrap(), "von Hand");

        std::fs::write(from.join("a-2.jar"), "neu").unwrap();
        std::fs::write(from.join("b-2.jar"), "neu").unwrap();
        // What was switched off stays switched off. Exactly the same file by hand is no problem.
        let same = sha512_file(&place.dir.join("c.jar")).unwrap();
        let all = [planned("a", "a-2.jar", ""), planned("b", "b-2.jar", ""), planned("c", "c.jar", &same)];
        put_in_place(&place, &known, &items, &all, &from).unwrap();
        assert_eq!(names(), ["a-2.jar", "b-2.jar.disabled", "c.jar"]);
        assert_eq!(std::fs::read_dir(&place.trash).unwrap().count(), 3, "the old ones can be brought back");

        // The list knows at once whose they are, also the switched-off one. No answer about "c": asked later.
        let info =
            |id: &str| ProjectInfo { project_id: id.into(), slug: id.into(), title: id.to_uppercase(), icon_url: None };
        let all = [planned("a", "a-2.jar", "AA"), planned("b", "b-2.jar", "bb"), planned("c", "c.jar", &same)];
        remember(&place, &all, &[info("a"), info("b")]);
        let view = view(&place);
        let titles: Vec<_> =
            view.items.iter().map(|i| (i.item.file.as_str(), i.origin.as_ref().map(|o| o.title.as_str()))).collect();
        assert_eq!(titles, [("a-2.jar", Some("A")), ("b-2.jar.disabled", Some("B")), ("c.jar", None)]);
        assert_eq!(view.unknown, 1);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
