//! Native libraries of old versions (LWJGL 2 …) come as jars that must be unpacked before
//! the start. New versions load them from the classpath themselves.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use crate::{LaunchError, LaunchResult};

/// Empties `dir` and unpacks every jar into it, without `META-INF/` (signatures) and without
/// any entry that would leave the folder.
pub fn unpack_all(jars: &[PathBuf], dir: &Path) -> LaunchResult<()> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(LaunchError::io(&e)),
    }
    std::fs::create_dir_all(dir).map_err(|e| LaunchError::io(&e))?;
    for jar in jars {
        unpack(jar, dir)?;
    }
    Ok(())
}

fn unpack(jar: &Path, dir: &Path) -> LaunchResult<()> {
    let f = File::open(jar).map_err(|e| LaunchError::io(&e))?;
    let mut zip = zip::ZipArchive::new(BufReader::new(f)).map_err(|e| LaunchError::Io(e.to_string()))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| LaunchError::Io(e.to_string()))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(LaunchError::Unsafe(format!("unsicherer Pfad in {}", jar.display())));
        };
        if rel.starts_with("META-INF") {
            continue;
        }
        let out = dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| LaunchError::io(&e))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| LaunchError::io(&e))?;
        }
        let mut w = File::create(&out).map_err(|e| LaunchError::io(&e))?;
        std::io::copy(&mut entry, &mut w).map_err(|e| LaunchError::io(&e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(path: &Path, entries: &[&str]) {
        let mut w = zip::ZipWriter::new(File::create(path).unwrap());
        for name in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(b"x").unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn unpacks_without_meta_inf_and_refuses_escapes() {
        let base = std::env::temp_dir().join(format!("dbl-natives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let good = base.join("lwjgl-platform-natives-linux.jar");
        jar(&good, &["liblwjgl64.so", "META-INF/MANIFEST.MF", "sub/libopenal64.so"]);
        let dir = base.join("natives");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.so"), "alt").unwrap();

        unpack_all(std::slice::from_ref(&good), &dir).unwrap();
        assert!(dir.join("liblwjgl64.so").is_file());
        assert!(dir.join("sub/libopenal64.so").is_file());
        assert!(!dir.join("META-INF").exists());
        assert!(!dir.join("old.so").exists(), "fresh every start");

        let evil = base.join("evil.jar");
        jar(&evil, &["../escaped.so"]);
        assert!(matches!(unpack_all(&[evil], &dir), Err(LaunchError::Unsafe(_))));
        assert!(!base.join("escaped.so").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
