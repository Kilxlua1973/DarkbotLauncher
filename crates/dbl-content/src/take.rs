//! Taking things over from another profile. What is there already always stays.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{names, ContentError, ContentResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Mods,
    /// Settings of the mods.
    Config,
    ResourcePacks,
    Shaders,
    Worlds,
    /// Settings of the game and its list of servers.
    Settings,
}

impl Part {
    fn paths(self) -> &'static [&'static str] {
        match self {
            Self::Mods => &["mods"],
            Self::Config => &["config"],
            Self::ResourcePacks => &["resourcepacks"],
            Self::Shaders => &["shaderpacks"],
            Self::Worlds => &["saves"],
            Self::Settings => &["options.txt", "servers.dat"],
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Taken {
    pub files: usize,
    /// Were there already and stayed as they are.
    pub kept: usize,
    pub bytes: u64,
}

/// How much `parts` of a profile are.
pub fn measure(from: &Path, parts: &[Part]) -> Taken {
    let mut sum = Taken::default();
    let mut stack: Vec<_> = parts.iter().flat_map(|p| p.paths()).map(|p| from.join(p)).collect();
    while let Some(path) = stack.pop() {
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => {
                stack.extend(std::fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path()))
            }
            Ok(m) if m.is_file() => {
                sum.files += 1;
                sum.bytes += m.len();
            }
            _ => {}
        }
    }
    sum
}

/// Copies `parts` of one game folder into another.
pub fn take(from: &Path, to: &Path, parts: &[Part]) -> ContentResult<Taken> {
    if names::stays_in(from, to) || names::stays_in(to, from) || from == to {
        return Err(ContentError::BadFile(to.display().to_string()));
    }
    let mut done = Taken::default();
    for name in parts.iter().flat_map(|p| p.paths()) {
        let (from, to) = (from.join(name), to.join(name));
        if *name == "saves" {
            // A world is one thing: half of it from here and half from there would destroy both.
            for world in std::fs::read_dir(&from).into_iter().flatten().flatten() {
                let to = to.join(world.file_name());
                if to.exists() {
                    done.kept += 1;
                } else {
                    world_in_one(&world.path(), &to, &mut done)?;
                }
            }
        } else {
            copy(&from, &to, &mut done)?;
        }
    }
    Ok(done)
}

/// The ending of what is not complete yet.
const PART: &str = ".dbl-teil";

fn unfinished(to: &Path) -> std::path::PathBuf {
    let mut name = to.as_os_str().to_os_string();
    name.push(PART);
    name.into()
}

/// A whole world or none: half of one would look finished, and would count as there the next time.
fn world_in_one(from: &Path, to: &Path, done: &mut Taken) -> ContentResult<()> {
    if !std::fs::symlink_metadata(from).is_ok_and(|m| m.is_dir()) || from.to_string_lossy().ends_with(PART) {
        return Ok(());
    }
    let tmp = unfinished(to);
    // Left over when the launcher was closed in the middle.
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp)?;
    }
    let mut sum = Taken::default();
    let copied = copy(from, &tmp, &mut sum).and_then(|()| Ok(std::fs::rename(&tmp, to)?));
    if copied.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
        return copied;
    }
    done.files += sum.files;
    done.bytes += sum.bytes;
    Ok(())
}

fn copy(from: &Path, to: &Path, done: &mut Taken) -> ContentResult<()> {
    // Links are left out: what is behind them does not belong to the profile.
    let Ok(meta) = std::fs::symlink_metadata(from) else { return Ok(()) };
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy(&e.path(), &to.join(e.file_name()), done)?;
        }
    } else if meta.is_file() && !from.ends_with("session.lock") {
        let name = to.to_string_lossy();
        // The same mod, only switched off there.
        let other = match name.strip_suffix(".disabled") {
            Some(on) => on.to_string(),
            None => format!("{name}.disabled"),
        };
        if std::fs::symlink_metadata(to).is_ok() || std::fs::symlink_metadata(other).is_ok() {
            done.kept += 1;
            return Ok(());
        }
        let tmp = unfinished(to);
        let copied = std::fs::copy(from, &tmp).and_then(|n| std::fs::rename(&tmp, to).map(|()| n));
        if copied.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done.bytes += copied?;
        done.files += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_world_comes_whole_or_not_at_all() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("dbl-take-half-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let (a, b) = (home.join("a"), home.join("b"));
        std::fs::create_dir_all(a.join("saves/Welt/region")).unwrap();
        std::fs::write(a.join("saves/Welt/level.dat"), "a").unwrap();
        let locked = a.join("saves/Welt/region/r.mca");
        std::fs::write(&locked, "a").unwrap();
        let mode = |m| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o000);
        if std::fs::read(&locked).is_err() {
            assert!(take(&a, &b, &[Part::Worlds]).is_err());
            assert_eq!(std::fs::read_dir(b.join("saves")).unwrap().count(), 0, "nothing half is left");
        }
        mode(0o644);
        // Left over from a launcher that was closed in the middle.
        std::fs::create_dir_all(b.join("saves/Welt.dbl-teil/alt")).unwrap();
        assert_eq!(take(&a, &b, &[Part::Worlds]).unwrap(), Taken { files: 2, kept: 0, bytes: 2 });
        assert!(b.join("saves/Welt/region/r.mca").is_file() && !b.join("saves/Welt/alt").exists());
        assert_eq!(std::fs::read_dir(b.join("saves")).unwrap().count(), 1);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn what_is_there_stays() {
        let home = std::env::temp_dir().join(format!("dbl-take-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let (a, b) = (home.join("a"), home.join("b"));
        let write = |file: std::path::PathBuf, text: &str| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        for (file, text) in [
            ("mods/eins.jar", "a"),
            ("mods/zwei.jar", "a"),
            ("mods/drei.jar", "a"),
            ("options.txt", "a"),
            ("saves/Welt/level.dat", "a"),
            ("saves/Welt/region/r.mca", "a"),
            ("saves/Neu/level.dat", "a"),
            ("saves/Neu/session.lock", "a"),
            ("screenshots/x.png", "a"),
        ] {
            write(a.join(file), text);
        }
        write(b.join("mods/zwei.jar"), "b");
        write(b.join("mods/drei.jar.disabled"), "b");
        write(b.join("saves/Welt/level.dat"), "b");
        let all = [Part::Mods, Part::Worlds, Part::Settings, Part::Shaders];
        assert_eq!(measure(&a, &all).files, 8);
        assert_eq!(take(&a, &b, &all).unwrap(), Taken { files: 3, kept: 3, bytes: 3 });
        let read = |f: &str| std::fs::read_to_string(b.join(f)).ok();
        assert_eq!((read("mods/eins.jar").as_deref(), read("mods/zwei.jar").as_deref()), (Some("a"), Some("b")));
        assert!(read("mods/drei.jar").is_none(), "switched off stays switched off");
        assert!(read("saves/Welt/region/r.mca").is_none(), "a world is never mixed");
        assert_eq!((read("saves/Neu/level.dat").as_deref(), read("saves/Neu/session.lock")), (Some("a"), None));
        assert!(!b.join("screenshots").exists());
        assert!(take(&a, &a, &all).is_err() && take(&a, &a.join("mods"), &all).is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
