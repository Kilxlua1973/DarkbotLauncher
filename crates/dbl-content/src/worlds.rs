//! The worlds of a profile (`saves/`).

use std::fs::File;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::nbt::{self, Tag};
use crate::{changed, clean, names, ContentError, ContentResult};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    /// The folder in `saves/`; the game starts it by this name.
    pub folder: String,
    pub name: String,
    pub last_played: i64,
    /// `survival`, `creative`, `adventure`, `spectator` or `hardcore`
    pub mode: Option<&'static str>,
    pub version: Option<String>,
    pub bytes: u64,
    /// There is a small picture (`icon.png`).
    pub icon: bool,
}

/// The folder of a world, if it is one.
pub fn folder(game_dir: &Path, name: &str) -> ContentResult<PathBuf> {
    let saves = game_dir.join("saves");
    let dir = saves.join(name);
    let ok = names::is_plain(name) && dir.join("level.dat").is_file() && names::stays_in(&saves, &dir);
    ok.then_some(dir).ok_or(ContentError::NotFound)
}

/// All worlds, last played first. One whose `level.dat` cannot be read is still listed, by its folder.
pub fn list(game_dir: &Path) -> Vec<World> {
    let Ok(rd) = std::fs::read_dir(game_dir.join("saves")) else { return Vec::new() };
    let mut found: Vec<World> = rd
        .flatten()
        .filter_map(|e| {
            let folder = e.file_name().into_string().ok()?;
            let dir = e.path();
            let file = dir.join("level.dat");
            let meta = std::fs::metadata(&file).ok()?;
            let level = std::fs::read(&file).ok().and_then(|raw| nbt::read(&raw));
            let data = level.as_ref().and_then(|l| l.get("Data"));
            let number = |key: &str| data.and_then(|d| d.get(key)).and_then(Tag::number);
            let mode = match (number("hardcore"), number("GameType")) {
                (Some(1), _) => Some("hardcore"),
                (_, Some(0)) => Some("survival"),
                (_, Some(1)) => Some("creative"),
                (_, Some(2)) => Some("adventure"),
                (_, Some(3)) => Some("spectator"),
                _ => None,
            };
            let name = data
                .and_then(|d| d.get("LevelName"))
                .and_then(Tag::text)
                .map(|n| clean(n, 80))
                .filter(|n| !n.is_empty());
            Some(World {
                name: name.unwrap_or_else(|| clean(&folder, 80)),
                last_played: number("LastPlayed")
                    .map(|ms| ms / 1000)
                    .filter(|s| *s > 0)
                    .unwrap_or_else(|| changed(&meta)),
                mode,
                version: data
                    .and_then(|d| d.get("Version"))
                    .and_then(|v| v.get("Name"))
                    .and_then(Tag::text)
                    .map(|v| clean(v, 40)),
                bytes: size(&dir),
                icon: dir.join("icon.png").is_file(),
                folder,
            })
        })
        .collect();
    found.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.folder.cmp(&b.folder)));
    found
}

/// Packs a world into a zip, with its folder at the top: unpacked into `saves` it is back.
pub fn backup(game_dir: &Path, name: &str, dest: &Path) -> ContentResult<()> {
    let dir = folder(game_dir, name)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("tmp");
    let packed = pack(&dir, name, &tmp).and_then(|()| Ok(std::fs::rename(&tmp, dest)?));
    if packed.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    packed
}

fn pack(dir: &Path, name: &str, to: &Path) -> ContentResult<()> {
    let bad = |e: zip::result::ZipError| ContentError::Io(e.to_string());
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(File::create(to)?));
    let options = zip::write::SimpleFileOptions::default().large_file(true);
    let mut stack = vec![(dir.to_path_buf(), name.to_string())];
    while let Some((dir, inside)) = stack.pop() {
        zip.add_directory(format!("{inside}/"), options).map_err(bad)?;
        for e in std::fs::read_dir(&dir)? {
            let e = e?;
            let Ok(name) = e.file_name().into_string() else { continue };
            let inside = format!("{inside}/{name}");
            let kind = e.file_type()?;
            if kind.is_dir() {
                stack.push((e.path(), inside));
            } else if kind.is_file() && name != "session.lock" {
                zip.start_file(inside, options).map_err(bad)?;
                std::io::copy(&mut File::open(e.path())?, &mut zip)?;
            }
        }
    }
    zip.finish().map_err(bad)?.into_inner().map_err(|e| ContentError::Io(e.to_string()))?.sync_all()?;
    Ok(())
}

/// Size of a folder; links are not followed.
fn size(dir: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(t) if t.is_file() => total += e.metadata().map(|m| m.len()).unwrap_or(0),
                _ => {}
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbt::tests::level;

    #[test]
    fn worlds_with_name_date_and_mode() {
        let game = std::env::temp_dir().join(format!("dbl-worlds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&game);
        assert!(list(&game).is_empty());
        let world = |folder: &str, bytes: &[u8]| {
            std::fs::create_dir_all(game.join("saves").join(folder).join("region")).unwrap();
            std::fs::write(game.join("saves").join(folder).join("level.dat"), bytes).unwrap();
        };
        world("Neue Welt", &level("§6Meine Welt", 2_000_000_000_000, &[("GameType", 0)]));
        world("alt", &level("Alt", 1_000_000_000_000, &[("GameType", 1), ("hardcore", 1)]));
        world("kaputt", b"kein NBT");
        std::fs::write(game.join("saves/alt/icon.png"), "x").unwrap();
        std::fs::create_dir_all(game.join("saves/keine-welt")).unwrap();

        let found = list(&game);
        let short: Vec<_> = found.iter().map(|w| (w.folder.as_str(), w.name.as_str(), w.mode, w.icon)).collect();
        assert_eq!(
            short,
            [
                ("Neue Welt", "Meine Welt", Some("survival"), false),
                ("kaputt", "kaputt", None, false),
                ("alt", "Alt", Some("hardcore"), true)
            ]
        );
        assert_eq!((found[0].last_played, found[0].version.as_deref()), (2_000_000_000, Some("1.21.10")));
        assert!(found[2].bytes > 1);

        assert!(folder(&game, "alt").is_ok());
        let zip = game.join("sicherung/alt.zip");
        backup(&game, "alt", &zip).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(zip).unwrap()).unwrap();
        for name in ["alt/", "alt/level.dat", "alt/icon.png", "alt/region/"] {
            assert!(zip.by_name(name).is_ok(), "{name}");
        }
        assert!(backup(&game, "../saves/alt", &game.join("x.zip")).is_err() && !game.join("x.zip").exists());
        for bad in ["keine-welt", "..", "../saves/alt", "", "fehlt"] {
            assert!(folder(&game, bad).is_err(), "{bad}");
        }
        std::fs::remove_dir_all(&game).unwrap();
    }
}
