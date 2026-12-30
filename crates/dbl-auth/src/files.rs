//! Kleine JSON-Dateien sicher schreiben: Kontenliste und DarkBot-Konto (nur Metadaten, nie Tokens).

use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{AuthError, AuthResult};

/// Schreibt in einem Zug: Hilfsdatei, auf die Platte bringen, umbenennen. Ein Absturz
/// mittendrin lässt die alte Datei ganz.
pub fn write_atomic(path: &Path, content: &str) -> AuthResult<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let storage = |e: std::io::Error| AuthError::Storage(e.to_string());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(storage)?;
    }
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("json.{}-{n}.tmp", std::process::id()));
    let write = || -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        Ok(())
    };
    if let Err(e) = write() {
        let _ = fs::remove_file(&tmp);
        return Err(storage(e));
    }
    fs::rename(&tmp, path).map_err(storage)
}

/// Legt eine beschädigte Datei als `<name>.json.damaged-<zeit>` beiseite, statt sie zu löschen.
pub fn set_aside(path: &Path, now: i64) -> AuthResult<()> {
    match fs::rename(path, path.with_extension(format!("json.damaged-{now}"))) {
        Ok(()) => Ok(()),
        // Ein gleichzeitiger Aufruf war schneller: auch gut.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(AuthError::Storage(e.to_string())),
    }
}
