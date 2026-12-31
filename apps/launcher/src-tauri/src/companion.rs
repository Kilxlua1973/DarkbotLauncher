//! The DarkBot menu in the game: a small mod of our own that comes with the launcher
//! (`companion-mod/`). The loader gets it at the start; it never lies in the profile's own mods
//! folder, so there is nothing to update there and nothing left behind when it is switched off.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use dbl_core::instance::{Instance, Loader};

/// One built mod. `build.rs` puts in what lies in `src-tauri/companion/`.
struct Jar {
    /// `26.4` for `darkbot-26.4.jar`.
    name: &'static str,
    bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/companion.rs"));

/// Which of them runs in which Minecraft. The mod itself names the same versions.
const FITS: [(&str, &str); 3] = [("26.4", "26.4"), ("26.4.1", "26.4"), ("1.21.10", "1.21.10")];

/// What separates paths in a Java property.
const SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };

/// The property with which this loader takes more mods than those in the folder.
fn property(loader: &Loader) -> Option<&'static str> {
    match loader {
        Loader::Fabric { .. } => Some("-Dfabric.addMods="),
        Loader::Quilt { .. } => Some("-Dloader.addMods="),
        _ => None,
    }
}

fn jar(jars: &'static [Jar], minecraft: &str) -> Option<&'static Jar> {
    let name = FITS.iter().find(|(version, _)| *version == minecraft)?.1;
    jars.iter().find(|j| j.name == name)
}

/// The Minecraft versions this launcher has the menu for (with Fabric or Quilt).
#[tauri::command]
pub fn companion_versions() -> Vec<&'static str> {
    FITS.iter().map(|(version, _)| *version).filter(|v| jar(JARS, v).is_some()).collect()
}

/// The profile's Java arguments together with our mod for the loader. `None`: there is no menu for
/// this profile, or the player does not want it. If it cannot be unpacked the game starts without.
pub fn arguments(root: &Path, inst: &Instance) -> Option<Vec<String>> {
    if !inst.game_menu {
        return None;
    }
    let property = property(&inst.game.loader)?;
    let jar = jar(JARS, &inst.game.minecraft)?;
    let file = unpack(&root.join("companion"), jar)
        .inspect_err(|e| log::warn!("DarkBot-Menü im Spiel: {e}"))
        .ok()?;
    let mut args = inst.jvm_args.clone();
    add(&mut args, property, &file).then_some(args)
}

/// Adds the file to what the player hands over themselves: only the last such argument counts.
/// False: this path cannot be handed over.
fn add(args: &mut Vec<String>, property: &str, file: &Path) -> bool {
    let file = file.to_string_lossy();
    if file.contains(SEPARATOR) {
        log::warn!("DarkBot-Menü im Spiel: der Datenordner enthält „{SEPARATOR}“");
        return false;
    }
    match args.iter_mut().rev().find(|a| a.starts_with(property) && a.len() > property.len()) {
        Some(own) => {
            own.push(SEPARATOR);
            own.push_str(&file);
        }
        None => args.push(format!("{property}{file}")),
    }
    true
}

/// Writes the mod next to the other shared files, once per version of the launcher.
fn unpack(dir: &Path, jar: &Jar) -> std::io::Result<PathBuf> {
    let prefix = format!("darkbot-{}-", jar.name);
    let name = format!("{prefix}{}.jar", dbl_core::brand::VERSION);
    let file = dir.join(&name);
    if std::fs::read(&file).is_ok_and(|there| there == jar.bytes) {
        return Ok(file);
    }
    std::fs::create_dir_all(dir)?;
    let part = dir.join(format!("{name}.part"));
    std::fs::write(&part, jar.bytes)?;
    std::fs::rename(&part, &file)?;
    // Those of older launchers. One that is still in use stays (Windows) until the next time.
    for old in std::fs::read_dir(dir)?.flatten() {
        let old_name = old.file_name();
        if old_name != OsStr::new(&name) && old_name.to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    static TWO: [Jar; 2] = [Jar { name: "26.4", bytes: b"new" }, Jar { name: "1.21.10", bytes: b"old" }];

    #[test]
    fn the_right_one_for_each_version() {
        assert_eq!(jar(&TWO, "26.4").unwrap().bytes, b"new");
        assert_eq!(jar(&TWO, "26.4.1").unwrap().bytes, b"new");
        assert_eq!(jar(&TWO, "1.21.10").unwrap().bytes, b"old");
        assert!(jar(&TWO, "1.21.1").is_none());
        assert!(jar(&[], "26.4").is_none(), "built without the mod");
    }

    #[test]
    fn only_loaders_that_take_it() {
        assert_eq!(property(&Loader::Fabric { version: "0.20.1".into() }), Some("-Dfabric.addMods="));
        assert_eq!(property(&Loader::Quilt { version: "0.30.2".into() }), Some("-Dloader.addMods="));
        assert_eq!(property(&Loader::Vanilla), None);
        assert_eq!(property(&Loader::NeoForge { version: "26.4.1.9-beta".into() }), None);
    }

    #[test]
    fn next_to_what_the_player_adds_themselves() {
        let file = Path::new("companion").join("darkbot.jar");
        let shown = file.display();
        let mut args = vec!["-Xss1M".to_string()];
        add(&mut args, "-Dfabric.addMods=", &file);
        assert_eq!(args, ["-Xss1M".to_string(), format!("-Dfabric.addMods={shown}")]);
        let mut args = vec!["-Dfabric.addMods=mine.jar".to_string(), "-Xss1M".to_string()];
        add(&mut args, "-Dfabric.addMods=", &file);
        assert_eq!(args, [format!("-Dfabric.addMods=mine.jar{SEPARATOR}{shown}"), "-Xss1M".to_string()]);
        let mut args = Vec::new();
        assert!(!add(&mut args, "-Dfabric.addMods=", Path::new(&format!("a{SEPARATOR}b.jar"))));
        assert!(args.is_empty(), "a path that cannot be passed on is left out");
    }

    #[test]
    fn unpacked_once_and_the_old_one_goes() {
        let dir = std::env::temp_dir().join(format!("dbl-companion-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("darkbot-26.4-0.0.1.jar"), "older").unwrap();
        std::fs::write(dir.join("darkbot-1.21.10-0.0.1.jar"), "another version").unwrap();
        let file = unpack(&dir, &TWO[0]).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        assert!(!dir.join("darkbot-26.4-0.0.1.jar").exists());
        assert!(dir.join("darkbot-1.21.10-0.0.1.jar").exists());
        // Broken on the disk: written again.
        std::fs::write(&file, "half").unwrap();
        assert_eq!(std::fs::read(unpack(&dir, &TWO[0]).unwrap()).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
