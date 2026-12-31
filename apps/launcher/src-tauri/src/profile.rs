//! Tauri commands for the page of one profile: worlds, screenshots, logs, files, its picture; and the
//! trash of deleted profiles.

use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use dbl_content::mods::{move_to, put_back, to_trash};
use dbl_content::shots::{self, Shot};
use dbl_content::worlds::{self, World};
use dbl_content::{names, ContentError};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::content::{blocking, game_dir, trash_dir};
use crate::downloads::{noted, CommandError};
use crate::game::{err, loader_name, now, parse_id, GameState, InstanceView, INSTANCES_EVENT};

/// A picture the player picks may be a photo; the window makes a small one of it.
const MAX_PICKED: u64 = 20 * 1024 * 1024;
/// So much of a log is shown; the whole file is one click away.
const MAX_LOG: u64 = 2 * 1024 * 1024;

#[tauri::command]
pub async fn worlds_list(state: State<'_, GameState>, id: String) -> Result<Vec<World>, CommandError> {
    let (_, dir) = game_dir(&state, &id).await?;
    blocking(move || Ok(worlds::list(&dir))).await
}

/// Zip of a world in `backups/worlds/<profile>/`. Returns where it is.
#[tauri::command]
pub async fn world_backup(state: State<'_, GameState>, id: String, folder: String) -> Result<String, CommandError> {
    let (inst, dir) = game_dir(&state, &id).await?;
    let _busy = state.begin_copy(inst.id)?;
    let to = state.dirs().backups().join("worlds").join(inst.id.to_string());
    let done = blocking(move || {
        let dest = to.join(format!("{folder}-{}.zip", now()));
        worlds::backup(&dir, &folder, &dest)?;
        Ok(crate::import::display(&dest))
    });
    noted("Welt sichern", done.await)
}

/// Moves a world into the trash of the profile. Returns the key for [`world_restore`].
#[tauri::command]
pub async fn world_delete(state: State<'_, GameState>, id: String, folder: String) -> Result<String, CommandError> {
    let (inst, dir) = game_dir(&state, &id).await?;
    let _busy = state.begin_copy(inst.id)?;
    let trash = trash_dir(state.dirs(), &inst.id, "saves");
    let done = blocking(move || Ok(to_trash(&worlds::folder(&dir, &folder)?, &trash, now())?));
    noted("Welt löschen", done.await)
}

#[tauri::command]
pub async fn world_restore(state: State<'_, GameState>, id: String, key: String) -> Result<String, CommandError> {
    let (inst, dir) = game_dir(&state, &id).await?;
    let trash = trash_dir(state.dirs(), &inst.id, "saves");
    blocking(move || Ok(put_back(&dir.join("saves"), &trash, &key)?)).await
}

#[tauri::command]
pub async fn shots_list(state: State<'_, GameState>, id: String) -> Result<Vec<Shot>, CommandError> {
    let (_, dir) = game_dir(&state, &id).await?;
    blocking(move || Ok(shots::list(&dir))).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryShot {
    id: String,
    profile: String,
    #[serde(flatten)]
    shot: Shot,
}

/// The newest screenshots of all profiles.
#[tauri::command]
pub async fn shots_all(state: State<'_, GameState>) -> Result<Vec<GalleryShot>, CommandError> {
    let store = state.store().clone();
    blocking(move || {
        let mut all: Vec<GalleryShot> = store
            .list()
            .0
            .iter()
            .flat_map(|i| {
                let shots = store.open_game_dir(i).map(|dir| shots::list(&dir)).unwrap_or_default();
                shots.into_iter().map(|shot| GalleryShot { id: i.id.to_string(), profile: i.name.clone(), shot })
            })
            .collect();
        all.sort_by_key(|s| std::cmp::Reverse(s.shot.taken));
        all.truncate(300);
        Ok(all)
    })
    .await
}

/// Into the trash of the profile. Returns the key for [`shot_restore`].
#[tauri::command]
pub async fn shot_delete(state: State<'_, GameState>, id: String, file: String) -> Result<String, CommandError> {
    let (inst, dir) = game_dir(&state, &id).await?;
    let trash = trash_dir(state.dirs(), &inst.id, "screenshots");
    blocking(move || Ok(to_trash(&shots::file(&dir, &file)?, &trash, now())?)).await
}

#[tauri::command]
pub async fn shot_restore(state: State<'_, GameState>, id: String, key: String) -> Result<String, CommandError> {
    let (inst, dir) = game_dir(&state, &id).await?;
    let trash = trash_dir(state.dirs(), &inst.id, "screenshots");
    blocking(move || Ok(put_back(&dir.join("screenshots"), &trash, &key)?)).await
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    /// `run`: one start of the game, written by the launcher; `crash`: the game's crash report
    kind: &'static str,
    file: String,
    changed: i64,
    bytes: u64,
}

fn log_dir(kind: &str, logs: &Path, id: &str, game: &Path) -> Option<(PathBuf, &'static str, &'static str)> {
    match kind {
        "run" => Some((logs.join("game").join(id), ".log", "run")),
        "crash" => Some((game.join("crash-reports"), ".txt", "crash")),
        _ => None,
    }
}

fn logs_in(logs: &Path, id: &str, game: &Path) -> Vec<LogFile> {
    let mut found = Vec::new();
    for (dir, ending, kind) in ["run", "crash"].iter().filter_map(|k| log_dir(k, logs, id, game)) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(file) = e.file_name().into_string() else { continue };
            let Some(meta) = e.metadata().ok().filter(|m| m.is_file() && file.ends_with(ending)) else { continue };
            let changed = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            let changed = changed.and_then(|d| i64::try_from(d.as_secs()).ok()).unwrap_or(0);
            found.push(LogFile { kind, file, changed, bytes: meta.len() });
        }
    }
    found.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| b.file.cmp(&a.file)));
    found
}

#[tauri::command]
pub async fn logs_list(state: State<'_, GameState>, id: String) -> Result<Vec<LogFile>, CommandError> {
    let (inst, dir) = game_dir(&state, &id).await?;
    let logs = state.dirs().logs();
    blocking(move || Ok(logs_in(&logs, &inst.id.to_string(), &dir))).await
}

/// The text of a log (its end, if it is very long).
#[tauri::command]
pub async fn log_read(
    state: State<'_, GameState>,
    id: String,
    kind: String,
    file: String,
) -> Result<String, CommandError> {
    let (inst, game) = game_dir(&state, &id).await?;
    let logs = state.dirs().logs();
    blocking(move || {
        let gone = || err("LOG_NOT_FOUND", "Dieses Protokoll gibt es nicht mehr.");
        let (dir, ending, _) = log_dir(&kind, &logs, &inst.id.to_string(), &game).ok_or_else(gone)?;
        let path = dir.join(&file);
        if !names::is_plain(&file) || !file.ends_with(ending) || !names::stays_in(&dir, &path) {
            return Err(gone());
        }
        crate::game::read_tail(&path, MAX_LOG).map_err(|_| gone())
    })
    .await
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    name: String,
    folder: bool,
    bytes: u64,
}

/// A folder inside the game folder; `rel` empty: the game folder itself.
fn below(game: &Path, rel: &str) -> Result<PathBuf, CommandError> {
    if rel.is_empty() {
        return Ok(game.to_path_buf());
    }
    let dir = names::inside(rel).map(|r| game.join(r)).filter(|d| d.is_dir() && names::stays_in(game, d));
    dir.ok_or_else(|| ContentError::NotFound.into())
}

fn files_in(game: &Path, rel: &str) -> Result<Vec<FileEntry>, CommandError> {
    let mut found: Vec<FileEntry> = std::fs::read_dir(below(game, rel)?)
        .map_err(ContentError::from)?
        .flatten()
        .filter_map(|e| {
            let meta = std::fs::metadata(e.path()).ok()?;
            let folder = meta.is_dir();
            Some(FileEntry {
                name: e.file_name().into_string().ok()?,
                folder,
                bytes: if folder { 0 } else { meta.len() },
            })
        })
        .collect();
    found.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    found.truncate(2000);
    Ok(found)
}

#[tauri::command]
pub async fn files_list(state: State<'_, GameState>, id: String, path: String) -> Result<Vec<FileEntry>, CommandError> {
    let (_, dir) = game_dir(&state, &id).await?;
    blocking(move || files_in(&dir, &path)).await
}

/// Opens a folder of the profile in the file manager. Only folders: a file in there could be a
/// program somebody put into a modpack.
#[tauri::command]
pub async fn files_open(
    app: AppHandle,
    state: State<'_, GameState>,
    id: String,
    path: String,
) -> Result<(), CommandError> {
    let (_, game) = game_dir(&state, &id).await?;
    // The usual ones do not exist before the first start.
    if ["mods", "resourcepacks", "shaderpacks", "saves", "screenshots"].contains(&path.as_str()) {
        let _ = std::fs::create_dir_all(game.join(&path));
    }
    let dir = below(&game, &path)?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| err("FOLDER_OPEN_FAILED", e.to_string()))
}

/// A picture the player picked, as `data:` address: the window cuts and shrinks it.
#[tauri::command]
pub async fn picture_read(path: String) -> Result<String, CommandError> {
    blocking(move || {
        let bad = |_| CommandError::from(dbl_instances::InstanceError::BadPicture);
        let (bytes, kind) = shots::read_picture(Path::new(&path), MAX_PICKED).map_err(bad)?;
        Ok(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
    })
    .await
}

/// Sets the profile's own picture (PNG as base64, made by the window).
#[tauri::command]
pub async fn instance_picture_set(
    app: AppHandle,
    state: State<'_, GameState>,
    id: String,
    data: String,
) -> Result<InstanceView, CommandError> {
    let id = parse_id(&id)?;
    let store = state.store().clone();
    let inst = blocking(move || {
        let bytes = STANDARD.decode(data).map_err(|_| dbl_instances::InstanceError::BadPicture)?;
        Ok(store.set_picture(&id, &bytes, now())?)
    })
    .await?;
    let _ = app.emit(INSTANCES_EVENT, ());
    Ok(state.view(&inst))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashView {
    key: String,
    deleted_at: i64,
    name: String,
    minecraft: String,
    loader: &'static str,
}

/// Deleted profiles, newest first.
#[tauri::command]
pub async fn trash_list(state: State<'_, GameState>) -> Result<Vec<TrashView>, CommandError> {
    let store = state.store().clone();
    let all = blocking(move || Ok(store.trash())).await?;
    let view = |d: dbl_instances::Deleted| TrashView {
        key: d.key,
        deleted_at: d.deleted_at,
        loader: loader_name(&d.instance.game.loader),
        name: d.instance.name,
        minecraft: d.instance.game.minecraft,
    };
    Ok(all.into_iter().map(view).collect())
}

/// Undoes a deletion.
#[tauri::command]
pub async fn trash_restore(
    app: AppHandle,
    state: State<'_, GameState>,
    key: String,
) -> Result<InstanceView, CommandError> {
    let store = state.store().clone();
    let inst = noted("Profil zurückholen", blocking(move || Ok(store.restore(&key)?)).await)?;
    let _ = app.emit(INSTANCES_EVENT, ());
    crate::shell::refresh_tray(&app);
    Ok(state.view(&inst))
}

/// Deletes one profile in the trash for good (the window asks before).
#[tauri::command]
pub async fn trash_purge(state: State<'_, GameState>, key: String) -> Result<(), CommandError> {
    let store = state.store().clone();
    noted("Profil endgültig löschen", blocking(move || Ok(store.purge(&key)?)).await)
}

/// Copies what the launcher knows about the profiles, once for every new version of the launcher and
/// before it changes anything: `backups/launcher-<version>/`. Worlds and mods are not touched by an
/// update and not in it.
pub fn backup_before_new_version(root: &Path, version: &str) -> std::io::Result<bool> {
    let instances = root.join("instances");
    let dest = root.join("backups").join(format!("launcher-{version}"));
    if dest.exists() || !instances.is_dir() {
        return Ok(false);
    }
    let tmp = dest.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("instances"))?;
    for file in ["settings.json", "accounts.json"] {
        if root.join(file).is_file() {
            std::fs::copy(root.join(file), tmp.join(file))?;
        }
    }
    for e in std::fs::read_dir(instances)?.flatten() {
        let from = e.path().join("instance.json");
        if from.is_file() {
            let to = tmp.join("instances").join(e.file_name());
            std::fs::create_dir_all(&to)?;
            std::fs::copy(from, to.join("instance.json"))?;
        }
    }
    move_to(&tmp, &dest).map_err(std::io::Error::other)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dbl-app-profile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn logs_of_runs_and_crashes() {
        let h = home("logs");
        write(h.join("logs/game/a/2026.log"), "x");
        write(h.join("logs/game/a/notiz.txt"), "x");
        write(h.join("logs/game/b/fremd.log"), "x");
        write(h.join("spiel/crash-reports/crash-1.txt"), "xy");
        let found = logs_in(&h.join("logs"), "a", &h.join("spiel"));
        let mut short: Vec<_> = found.iter().map(|l| (l.kind, l.file.as_str(), l.bytes)).collect();
        short.sort();
        assert_eq!(short, [("crash", "crash-1.txt", 2), ("run", "2026.log", 1)]);
        std::fs::remove_dir_all(&h).unwrap();
    }

    #[test]
    fn files_only_from_the_game_folder() {
        let h = home("files");
        let game = h.join("spiel");
        write(game.join("config/a.toml"), "abc");
        write(game.join("options.txt"), "x");
        write(h.join("geheim.txt"), "x");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&h, game.join("raus")).unwrap();
        let names: Vec<_> = files_in(&game, "").unwrap().into_iter().map(|f| f.name).collect();
        assert!(names.starts_with(&["config".to_string()]) && names.ends_with(&["options.txt".to_string()]));
        let expected = FileEntry { name: "a.toml".into(), folder: false, bytes: 3 };
        assert_eq!(files_in(&game, "config").unwrap(), [expected]);
        for bad in ["..", "../", "config/../..", "/", "options.txt", "raus", "fehlt"] {
            assert!(files_in(&game, bad).is_err(), "{bad}");
        }
        std::fs::remove_dir_all(&h).unwrap();
    }

    #[test]
    fn one_backup_for_each_new_version() {
        let h = home("version");
        assert!(!backup_before_new_version(&h, "9.9.9").unwrap(), "nothing there yet");
        write(h.join("instances/eins/instance.json"), "alt");
        write(h.join("instances/eins/.minecraft/options.txt"), "gross");
        write(h.join("instances/kaputt/x"), "");
        write(h.join("settings.json"), "{}");
        assert!(backup_before_new_version(&h, "9.9.9").unwrap());
        write(h.join("instances/eins/instance.json"), "neu");
        assert!(!backup_before_new_version(&h, "9.9.9").unwrap());
        let copy = h.join("backups/launcher-9.9.9");
        assert_eq!(std::fs::read_to_string(copy.join("instances/eins/instance.json")).unwrap(), "alt");
        assert!(copy.join("settings.json").is_file() && !copy.join("instances/eins/.minecraft").exists());
        assert!(!copy.join("instances/kaputt").exists() && !h.join("backups/launcher-9.9.tmp").exists());
        std::fs::remove_dir_all(&h).unwrap();
    }
}
