//! Before the start: read the version file, check that every file is there, find the asset
//! folder old versions expect.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use dbl_core::paths::DataDirs;
use dbl_download::assets::AssetIndex;
use dbl_download::install::read_merged;
use dbl_download::plan::{safe_id, safe_relative};
use dbl_download::version::VersionJson;
use dbl_download::Os;

use crate::args::{classpath, native_jars};
use crate::{LaunchError, LaunchResult};

fn unsafe_id(e: dbl_download::DownloadError) -> LaunchError {
    LaunchError::Unsafe(e.to_string())
}

/// The installed version file `versions/<id>/<id>.json`; a mod loader version comes back
/// merged with its base version (see `dbl_download::install::read_merged`).
pub fn read_version(dirs: &DataDirs, id: &str) -> LaunchResult<VersionJson> {
    use dbl_download::DownloadError as E;
    read_merged(dirs, id).map_err(|e| match e {
        E::UnknownVersion(v) => LaunchError::NotInstalled { missing: 1, first: format!("{v}.json") },
        E::Parse { detail, .. } => LaunchError::Parse(detail),
        E::Io { detail, .. } => LaunchError::Io(detail),
        other => LaunchError::Unsafe(other.to_string()),
    })
}

fn asset_index_path(v: &VersionJson, dirs: &DataDirs) -> LaunchResult<PathBuf> {
    let id = safe_id(&v.asset_index.id).map_err(unsafe_id)?;
    Ok(dirs.assets().join("indexes").join(format!("{id}.json")))
}

fn asset_index(v: &VersionJson, dirs: &DataDirs) -> LaunchResult<AssetIndex> {
    let text = std::fs::read_to_string(asset_index_path(v, dirs)?).map_err(|e| LaunchError::io(&e))?;
    AssetIndex::parse(&text).map_err(|e| LaunchError::Parse(e.to_string()))
}

/// Sounds, languages and pictures that are missing. They are loaded last, so after a cancelled
/// download the game would start without them. Lists the at most 256 folders once instead of
/// asking for each of the several thousand files.
fn missing_assets(v: &VersionJson, dirs: &DataDirs) -> LaunchResult<Vec<PathBuf>> {
    let index = asset_index(v, dirs)?;
    let objects = dirs.assets().join("objects");
    let mut folders: HashMap<&str, HashSet<std::ffi::OsString>> = HashMap::new();
    let mut missing = Vec::new();
    for hash in index.objects.values().map(|o| o.hash.as_str()) {
        let start = hash.get(..2).unwrap_or_default();
        let there = folders.entry(start).or_insert_with(|| {
            std::fs::read_dir(objects.join(start))
                .map(|d| d.flatten().map(|e| e.file_name()).collect())
                .unwrap_or_default()
        });
        if !there.contains(std::ffi::OsStr::new(hash)) {
            missing.push(objects.join(start).join(hash));
        }
    }
    Ok(missing)
}

/// Files the start needs that are missing (classpath, natives, files of the mod loader, asset
/// index).
pub fn missing_files(v: &VersionJson, dirs: &DataDirs, os: &Os) -> LaunchResult<Vec<PathBuf>> {
    let mut need = classpath(v, dirs, os)?;
    need.extend(native_jars(v, dirs, os)?);
    for f in &v.loader_files {
        need.push(dirs.libraries().join(safe_relative(&f.path).map_err(unsafe_id)?));
    }
    need.push(asset_index_path(v, dirs)?);
    Ok(need.into_iter().filter(|p| !p.is_file()).collect())
}

/// Error if something is missing; names the first file so the user sees what is wrong.
pub fn check_installed(v: &VersionJson, dirs: &DataDirs, os: &Os) -> LaunchResult<()> {
    let mut missing = missing_files(v, dirs, os)?;
    if missing.is_empty() {
        missing = missing_assets(v, dirs)?;
    }
    match missing.first() {
        None => Ok(()),
        Some(first) => Err(LaunchError::NotInstalled {
            missing: missing.len(),
            first: first.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        }),
    }
}

/// `${game_assets}`: old versions (index `legacy`) read assets by name from
/// `assets/virtual/<index>`; very old ones (`pre-1.6`) from `<game>/resources`, which is filled
/// with copies (the game may change files there, the shared objects must stay untouched).
pub fn game_assets(v: &VersionJson, dirs: &DataDirs, game_dir: &Path) -> LaunchResult<PathBuf> {
    let index = asset_index(v, dirs)?;
    let id = safe_id(&v.asset_index.id).map_err(unsafe_id)?;
    let virtual_dir = dirs.assets().join("virtual").join(id);
    if index.map_to_resources {
        let target = game_dir.join("resources");
        copy_missing(&virtual_dir, &target)?;
        Ok(target)
    } else if index.is_virtual {
        Ok(virtual_dir)
    } else {
        Ok(dirs.assets())
    }
}

/// Copies files that are not there yet (links are not followed).
fn copy_missing(from: &Path, to: &Path) -> LaunchResult<()> {
    if !from.is_dir() {
        return Err(LaunchError::NotInstalled { missing: 1, first: "assets/virtual".into() });
    }
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        std::fs::create_dir_all(to.join(&rel)).map_err(|e| LaunchError::io(&e))?;
        for e in std::fs::read_dir(from.join(&rel)).map_err(|e| LaunchError::io(&e))?.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let r = rel.join(e.file_name());
            if ft.is_dir() {
                stack.push(r);
            } else if ft.is_file() && !to.join(&r).exists() {
                std::fs::copy(e.path(), to.join(&r)).map_err(|e| LaunchError::io(&e))?;
            }
        }
    }
    Ok(())
}
