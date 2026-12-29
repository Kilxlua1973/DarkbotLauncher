//! Safe unpacking of `.tar.gz` and `.zip` archives (Adoptium).
//!
//! No entry may end up outside the target folder: absolute paths, `..`, drive letters and
//! links pointing outside are rejected ("zip slip").

use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use crate::mojang::{check_links_on_disk, has_link_ancestor, key, resolve_link};
use crate::{JavaError, JavaResult};

pub fn unpack(archive: &Path, dest: &Path) -> JavaResult<()> {
    let name = archive.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    std::fs::create_dir_all(dest).map_err(|e| JavaError::io(&e))?;
    if name.ends_with(".zip") {
        unpack_zip(archive, dest)
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        unpack_tar_gz(archive, dest)?;
        check_links_on_disk(dest)
    } else {
        Err(JavaError::Unsafe(format!("unbekanntes Archivformat: {name}")))
    }
}

fn unpack_tar_gz(archive: &Path, dest: &Path) -> JavaResult<()> {
    let f = File::open(archive).map_err(|e| JavaError::io(&e))?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(BufReader::new(f)));
    // Only the normal rights (rwx), never setuid/setgid/sticky from the archive.
    tar.set_preserve_permissions(false);
    tar.set_overwrite(true);
    let mut links: HashSet<String> = HashSet::new();
    for entry in tar.entries().map_err(|e| JavaError::io(&e))? {
        let mut entry = entry.map_err(|e| JavaError::io(&e))?;
        let path = entry.path().map_err(|e| JavaError::io(&e))?.into_owned();
        let rel =
            dbl_download::plan::safe_relative(&path.to_string_lossy()).map_err(|e| JavaError::Unsafe(e.to_string()))?;
        // Nothing may be written through a link from this archive.
        if has_link_ancestor(&rel, &links) {
            return Err(JavaError::Unsafe(format!("Eintrag liegt unter einer Verknüpfung: {}", rel.display())));
        }
        let kind = entry.header().entry_type();
        if kind.is_symlink() || kind.is_hard_link() {
            let target = entry
                .link_name()
                .map_err(|e| JavaError::io(&e))?
                .map(|t| t.to_string_lossy().into_owned())
                .unwrap_or_default();
            // Symlink targets are relative to the link's folder, hard link targets to the archive root.
            let resolved = if kind.is_hard_link() {
                dbl_download::plan::safe_relative(&target).ok()
            } else {
                resolve_link(&rel, &target)
            };
            let inside = resolved.is_some_and(|r| !has_link_ancestor(&r, &links) && !links.contains(&key(&r)));
            if !inside {
                return Err(JavaError::Unsafe(format!("Verknüpfung zeigt aus dem Archiv: {}", rel.display())));
            }
            if kind.is_symlink() {
                links.insert(key(&rel));
            }
        }
        // `unpack_in` checks once more that nothing leaves `dest`.
        entry.unpack_in(dest).map_err(|e| JavaError::io(&e))?;
    }
    Ok(())
}

fn unpack_zip(archive: &Path, dest: &Path) -> JavaResult<()> {
    let f = File::open(archive).map_err(|e| JavaError::io(&e))?;
    let mut zip = zip::ZipArchive::new(BufReader::new(f)).map_err(|e| JavaError::Io(e.to_string()))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| JavaError::Io(e.to_string()))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(JavaError::Unsafe(format!("unsicherer Pfad im Archiv (Eintrag {i})")));
        };
        let out = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| JavaError::io(&e))?;
            continue;
        }
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| JavaError::io(&e))?;
        }
        let mut w = File::create(&out).map_err(|e| JavaError::io(&e))?;
        std::io::copy(&mut entry, &mut w).map_err(|e| JavaError::io(&e))?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode & 0o777));
        }
    }
    Ok(())
}
