//! Storage overview in the settings, "clear cache" and "empty trash".

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::downloads::CommandError;
use crate::game::GameState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageItem {
    /// `versions`, `libraries`, `assets`, `java`, `instances`, `backups`, `cache`, `logs`, `trash`
    key: &'static str,
    bytes: u64,
}

/// Size of a folder (links are not followed; files with several hard links count once each).
pub fn dir_size(dir: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                total += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    total
}

/// Deleted profiles, and what was deleted inside of profiles.
fn trash(root: &Path) -> Vec<PathBuf> {
    ["deleted", "removed"].map(|d| root.join("backups").join(d)).into()
}

fn folders(root: &Path) -> [(&'static str, Vec<PathBuf>); 9] {
    [
        ("versions", vec![root.join("versions")]),
        ("libraries", vec![root.join("libraries")]),
        ("assets", vec![root.join("assets")]),
        ("java", vec![root.join("java")]),
        ("instances", vec![root.join("instances")]),
        // Worlds saved by hand, and profiles as they were before they got another version.
        ("backups", ["profiles", "worlds"].map(|d| root.join("backups").join(d)).into()),
        ("cache", vec![root.join("cache")]),
        ("logs", vec![root.join("logs")]),
        ("trash", trash(root)),
    ]
}

fn blocking_err(e: tokio::task::JoinError) -> CommandError {
    CommandError { code: "LAUNCH_IO", message: e.to_string() }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageView {
    items: Vec<StorageItem>,
    /// The whole data folder (also files not listed, e.g. settings and themes).
    total: u64,
}

#[tauri::command]
pub async fn storage_usage(state: State<'_, GameState>) -> Result<StorageView, CommandError> {
    let root = state.data_root();
    tokio::task::spawn_blocking(move || StorageView {
        items: folders(&root)
            .into_iter()
            .map(|(key, all)| StorageItem { key, bytes: all.iter().map(|p| dir_size(p)).sum() })
            .collect(),
        total: dir_size(&root),
    })
    .await
    .map_err(blocking_err)
}

/// Opens the launcher's data folder in the file manager.
#[tauri::command]
pub async fn storage_open_folder(app: AppHandle, state: State<'_, GameState>) -> Result<(), CommandError> {
    let failed = |e: &dyn std::fmt::Display| CommandError { code: "FOLDER_OPEN_FAILED", message: e.to_string() };
    let root = state.data_root();
    // Before the first download there may be no folder yet.
    std::fs::create_dir_all(&root).map_err(|e| failed(&e))?;
    app.opener().open_path(root.display().to_string(), None::<&str>).map_err(|e| failed(&e))
}

/// Empties a folder but keeps the folder itself.
pub fn empty_dir(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    std::fs::create_dir_all(dir)
}

/// The download cache (version list, Java lists, manifests): everything there is loaded again
/// when needed. Not while something is downloading or a game starts.
#[tauri::command]
pub async fn storage_clear_cache(
    state: State<'_, GameState>,
    downloads: State<'_, crate::downloads::DownloadsState>,
) -> Result<(), CommandError> {
    // Held until the cache is empty, so no download can start in between.
    let busy = downloads.try_busy();
    if busy.is_none() || state.any_running() {
        return Err(CommandError {
            code: "DOWNLOAD_RUNNING",
            message: "Gerade läuft ein Download oder ein Spiel.".into(),
        });
    }
    let dir = state.data_root().join("cache");
    let result = tokio::task::spawn_blocking(move || empty_dir(&dir))
        .await
        .map_err(blocking_err)?
        .map_err(|e| CommandError { code: "DELETE_FAILED", message: e.to_string() });
    drop(busy);
    result
}

/// Deleted profiles, worlds, mods, pictures and skins for good.
#[tauri::command]
pub async fn storage_empty_trash(state: State<'_, GameState>) -> Result<(), CommandError> {
    let all = trash(&state.data_root());
    tokio::task::spawn_blocking(move || all.iter().try_for_each(|dir| empty_dir(dir)))
        .await
        .map_err(blocking_err)?
        .map_err(|e| CommandError { code: "DELETE_FAILED", message: e.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_emptying() {
        let d = std::env::temp_dir().join(format!("dbl-storage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("a/x"), vec![0u8; 100]).unwrap();
        std::fs::write(d.join("a/b/y"), vec![0u8; 50]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/usr", d.join("a/link")).unwrap();
        assert_eq!(dir_size(&d), 150, "links are not followed");
        empty_dir(&d.join("a")).unwrap();
        assert!(d.join("a").is_dir());
        assert_eq!(dir_size(&d), 0);
        #[cfg(unix)]
        assert!(std::path::Path::new("/usr").exists(), "a link's target is never touched");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
