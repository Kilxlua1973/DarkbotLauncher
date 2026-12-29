//! Before the start: read the version file, check that every file is there, find the asset
//! folder old versions expect.

use std::path::{Path, PathBuf};

use dbl_core::paths::DataDirs;
use dbl_download::assets::AssetIndex;
use dbl_download::plan::safe_id;
use dbl_download::version::VersionJson;
use dbl_download::Os;

use crate::args::{classpath, native_jars};
use crate::{LaunchError, LaunchResult};

fn unsafe_id(e: dbl_download::DownloadError) -> LaunchError {
    LaunchError::Unsafe(e.to_string())
}

/// The installed version file `versions/<id>/<id>.json`.
pub fn read_version(dirs: &DataDirs, id: &str) -> LaunchResult<VersionJson> {
    let id = safe_id(id).map_err(unsafe_id)?;
    let path = dirs.versions().join(id).join(format!("{id}.json"));
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(LaunchError::NotInstalled { missing: 1, first: format!("{id}.json") });
        }
        Err(e) => return Err(LaunchError::io(&e)),
    };
    let v = VersionJson::parse(&text).map_err(|e| LaunchError::Parse(e.to_string()))?;
    if v.id != id {
        return Err(LaunchError::Unsafe("Versionsdatei gehört zu einer anderen Version".into()));
    }
    Ok(v)
}

fn asset_index_path(v: &VersionJson, dirs: &DataDirs) -> LaunchResult<PathBuf> {
    let id = safe_id(&v.asset_index.id).map_err(unsafe_id)?;
    Ok(dirs.assets().join("indexes").join(format!("{id}.json")))
}

/// Files the start needs that are missing (classpath, natives, asset index).
pub fn missing_files(v: &VersionJson, dirs: &DataDirs, os: &Os) -> LaunchResult<Vec<PathBuf>> {
    let mut need = classpath(v, dirs, os)?;
    need.extend(native_jars(v, dirs, os)?);
    need.push(asset_index_path(v, dirs)?);
    Ok(need.into_iter().filter(|p| !p.is_file()).collect())
}

/// Error if something is missing; names the first file so the user sees what is wrong.
pub fn check_installed(v: &VersionJson, dirs: &DataDirs, os: &Os) -> LaunchResult<()> {
    let missing = missing_files(v, dirs, os)?;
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
    let text = std::fs::read_to_string(asset_index_path(v, dirs)?).map_err(|e| LaunchError::io(&e))?;
    let index = AssetIndex::parse(&text).map_err(|e| LaunchError::Parse(e.to_string()))?;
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
