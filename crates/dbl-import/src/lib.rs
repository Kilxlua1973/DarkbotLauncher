//! `dbl-import`: finds the instances of other launchers and reads what they are: name, Minecraft
//! version, mod loader, group, play time, memory, window size and where the game files lie.
//!
//! Nothing is ever changed there. Copying the files is the job of `dbl-instances`.
//!
//! Left behind on purpose: Java paths, JVM arguments, environment variables, commands before or
//! after the game, and accounts. They belong to the other launcher or could run something.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod atlauncher;
mod curseforge;
mod ftb;
mod gdlauncher;
mod modrinth;
mod official;
mod places;
mod prism;
mod text;
mod version;

use std::path::{Path, PathBuf};

use dbl_core::instance::{GameVersion, Instance, Loader, Memory, Resolution, MAX_MEMORY_MB, MIN_MEMORY_MB};
use serde::Serialize;

pub use places::Places;
use version::Parsed;

/// Where an instance comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Launcher {
    /// The official launcher
    Minecraft,
    Prism,
    PolyMc,
    MultiMc,
    CurseForge,
    Modrinth,
    AtLauncher,
    GdLauncher,
    Ftb,
}

/// Something the user should know before importing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Hint {
    /// The mod loader was not recognised; the instance comes without one.
    LoaderUnknown,
    /// Parts of the game itself were changed (jar mods); that is not taken over.
    GameModified,
    /// It uses two mod loaders together; only one of them is taken over.
    SecondLoader,
    /// Several profiles use the same folder: every import copies all of it.
    SharedFolder,
}

/// An instance of another launcher, ready to be imported.
#[derive(Debug, Clone)]
pub struct Found {
    pub launcher: Launcher,
    pub name: String,
    pub group: Option<String>,
    pub game: GameVersion,
    /// Only if it was set for this instance.
    pub memory: Option<Memory>,
    pub resolution: Option<Resolution>,
    pub playtime_secs: u64,
    pub last_played_at: Option<i64>,
    pub hints: Vec<Hint>,
    /// The content of this folder becomes the new game folder.
    pub game_dir: PathBuf,
    /// Names directly in `game_dir` (lower case) that belong to the other launcher.
    launcher_file: fn(&str) -> bool,
}

/// Something that looked like an instance but cannot be imported (shown instead of hidden).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub launcher: Launcher,
    /// Name or folder; empty if it concerns the launcher as a whole.
    pub name: String,
    pub why: Why,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    /// Its settings file cannot be read.
    Unreadable,
    /// It does not say (clearly) which Minecraft version it is.
    VersionUnknown,
    /// The folder with the game files is missing (never started, drive not connected).
    FolderMissing,
    /// Not everything can be read until the other launcher was opened once.
    OpenOnce,
}

type Read = Result<Found, Problem>;

impl Found {
    fn new(launcher: Launcher, folder: &Path, name: Option<String>, parsed: Option<Parsed>, game_dir: PathBuf) -> Read {
        let folder_name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name =
            name.and_then(|n| tidy(&n, 64)).or_else(|| tidy(&folder_name, 64)).unwrap_or_else(|| "Minecraft".into());
        let problem = |why| Problem { launcher, name: name.clone(), why };
        let parsed = parsed.ok_or_else(|| problem(Why::VersionUnknown))?;
        if !game_dir.is_dir() {
            return Err(problem(Why::FolderMissing));
        }
        let mut found = Self {
            launcher,
            group: None,
            game: parsed.game,
            memory: None,
            resolution: None,
            playtime_secs: 0,
            last_played_at: None,
            hints: if parsed.loader_unknown { vec![Hint::LoaderUnknown] } else { Vec::new() },
            game_dir,
            launcher_file: |_| false,
            name: name.clone(),
        };
        // The same check as when saving: a strange version never becomes an instance.
        let valid = |f: &Self| f.instance(0, Memory::default()).validate().is_ok();
        if !valid(&found) {
            // Maybe it is only the one of the loader; the worlds count more.
            found.game.loader = Loader::Vanilla;
            found.hints = vec![Hint::LoaderUnknown];
        }
        if valid(&found) {
            Ok(found)
        } else {
            Err(problem(Why::VersionUnknown))
        }
    }

    /// Does this path (relative to `game_dir`) belong to the other launcher, not to the game?
    pub fn leaves_out(&self, rel: &Path) -> bool {
        rel.components()
            .next()
            .is_some_and(|first| (self.launcher_file)(&first.as_os_str().to_string_lossy().to_lowercase()))
    }

    /// Number of mods, for the memory recommendation.
    pub fn mod_count(&self) -> usize {
        std::fs::read_dir(self.game_dir.join("mods"))
            .map(|rd| {
                rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("jar"))).count()
            })
            .unwrap_or(0)
    }

    /// The new instance; `recommended` is used if no memory was set for it.
    pub fn instance(&self, now: i64, recommended: Memory) -> Instance {
        let mut inst = Instance::new(self.name.clone(), self.game.minecraft.clone(), now);
        inst.game = self.game.clone();
        inst.group = self.group.clone();
        inst.memory = self.memory.unwrap_or(recommended);
        inst.resolution = self.resolution;
        inst.playtime_secs = self.playtime_secs;
        inst.last_played_at = self.last_played_at;
        inst
    }

    fn set_group(&mut self, group: Option<&str>) {
        self.group = group.and_then(|g| tidy(g, 32)).filter(|g| !g.eq_ignore_ascii_case("default"));
    }

    /// Memory in MB; a value outside of what this launcher allows is moved to the nearest one.
    fn set_memory(&mut self, min: Option<u64>, max: Option<u64>) {
        let mb = |v: u64| u32::try_from(v).unwrap_or(u32::MAX).clamp(MIN_MEMORY_MB, MAX_MEMORY_MB);
        self.memory = max.filter(|m| *m > 0).map(mb).map(|max_mb| Memory {
            min_mb: min.filter(|m| *m > 0).map_or((max_mb / 4).max(MIN_MEMORY_MB), mb).min(max_mb),
            max_mb,
        });
    }

    /// Window size; an impossible one is left out.
    fn set_window(&mut self, width: Option<u64>, height: Option<u64>, fullscreen: bool) {
        let side =
            |v: Option<u64>, min: u32| v.and_then(|v| u32::try_from(v).ok()).filter(|v| (min..=16384).contains(v));
        self.resolution =
            side(width, 320).zip(side(height, 240)).map(|(width, height)| Resolution { width, height, fullscreen });
    }
}

/// A name without control characters, spaces around it and more than `max` characters.
fn tidy(s: &str, max: usize) -> Option<String> {
    let clean: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let cut: String = clean.trim().chars().take(max).collect();
    Some(cut.trim_end().to_string()).filter(|c| !c.is_empty())
}

/// Everything found, sorted by launcher, the last played first.
#[derive(Debug, Default)]
pub struct Scan {
    pub found: Vec<Found>,
    pub problems: Vec<Problem>,
}

impl Scan {
    fn add(&mut self, read: Read) {
        match read {
            Ok(f) => self.found.push(f),
            Err(p) => self.problems.push(p),
        }
    }

    /// The same folder can be reached in two ways (links, upper and lower case): listed once.
    fn finish(mut self) -> Self {
        let mut seen = Vec::new();
        self.found.retain(|f| {
            let dir = std::fs::canonicalize(&f.game_dir).unwrap_or_else(|_| f.game_dir.clone());
            let key = (dir, f.name.clone(), f.game.clone());
            let new = !seen.contains(&key);
            if new {
                seen.push(key);
            }
            new
        });
        self.found.sort_by(|a, b| {
            (a.launcher, b.last_played_at, a.name.to_lowercase()).cmp(&(
                b.launcher,
                a.last_played_at,
                b.name.to_lowercase(),
            ))
        });
        let mut problems: Vec<Problem> = Vec::new();
        for p in self.problems {
            if !problems.contains(&p) {
                problems.push(p);
            }
        }
        self.problems = problems;
        self
    }
}

/// Looks in the usual folders of all launchers.
pub fn scan_known(places: &Places) -> Scan {
    let mut scan = Scan::default();
    let mut seen = Vec::new();
    for (launcher, root) in places.roots() {
        // Two names of the list can be the same folder (Windows and macOS ignore the case).
        let Ok(real) = std::fs::canonicalize(&root) else { continue };
        if real.is_dir() && !seen.contains(&(launcher, real.clone())) {
            seen.push((launcher, real));
            scan_root(launcher, &root, &mut scan);
        }
    }
    scan.finish()
}

fn scan_root(launcher: Launcher, root: &Path, scan: &mut Scan) {
    match launcher {
        Launcher::Minecraft => official::scan(root, scan),
        Launcher::Prism | Launcher::PolyMc | Launcher::MultiMc => prism::scan(launcher, root, scan),
        Launcher::CurseForge => scan_children(&root.join("Instances"), Some(launcher), scan),
        Launcher::Modrinth => modrinth::scan(root, None, scan),
        Launcher::AtLauncher => scan_children(&root.join("instances"), Some(launcher), scan),
        Launcher::GdLauncher => gdlauncher::scan(root, scan),
        Launcher::Ftb => ftb::scan(root, scan),
    }
}

/// Looks in a folder the user picked: a single instance, a folder full of them, or the folder
/// of a launcher (e.g. a portable one).
pub fn scan_folder(dir: &Path) -> Scan {
    let mut scan = Scan::default();
    if scan_one(dir, None, &mut scan) {
        return scan.finish();
    }
    // The database of the Modrinth App lies next to the folder `profiles`; maybe that or a single
    // profile was picked. (Other programs have an `app.db` as well.)
    let above = |root: &&Path| dir.starts_with(root.join("profiles")) && root.join("app.db").is_file();
    if let Some(root) = dir.ancestors().skip(1).take(2).find(above) {
        modrinth::scan(root, Some(dir), &mut scan);
        return scan.finish();
    }
    for game in ["", ".minecraft", "minecraft"].map(|sub| dir.join(sub)) {
        if official::is_root(&game) {
            official::scan(&game, &mut scan);
        }
    }
    let mut launcher = dir.join("configs").join("ATLauncher.json").is_file().then_some(Launcher::AtLauncher);
    // A portable Prism can have its data in a folder of its own.
    for root in [dir.to_path_buf(), dir.join("UserData")] {
        if let Some(l) = prism::launcher_of(&root) {
            launcher = Some(l);
            prism::scan(l, &root, &mut scan);
        }
    }
    modrinth::scan(dir, None, &mut scan);
    gdlauncher::scan(dir, &mut scan);
    ftb::scan(dir, &mut scan);
    for sub in ["", "instances", "Instances", "minecraft/Instances"] {
        scan_children(&dir.join(sub), launcher, &mut scan);
    }
    scan.finish()
}

/// The folder another launcher was told to use, or its usual one. If the chosen one is not there
/// (e.g. on a drive that is not connected), that is told.
fn moved_or(usual: PathBuf, moved: Option<PathBuf>, launcher: Launcher, scan: &mut Scan) -> PathBuf {
    match moved {
        Some(dir) if dir.is_dir() => dir,
        Some(dir) if dir != usual => {
            scan.add(Err(folder_missing(launcher, &dir)));
            usual
        }
        _ => usual,
    }
}

fn scan_children(dir: &Path, launcher: Option<Launcher>, scan: &mut Scan) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut children: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    children.sort();
    for child in children {
        scan_one(&child, launcher, scan);
    }
}

/// Is this folder an instance? Its settings file tells which launcher wrote it.
fn scan_one(dir: &Path, launcher: Option<Launcher>, scan: &mut Scan) -> bool {
    let has = |name: &str| dir.join(name).is_file();
    let read = if has("instance.cfg") {
        Some(prism::read(launcher.unwrap_or(Launcher::Prism), dir))
    } else if has("minecraftinstance.json") {
        Some(curseforge::read(dir))
    } else if has("instance.json") {
        // Three launchers use this name; each reader says no to a file of the others.
        let read = gdlauncher::read(dir).or_else(|| ftb::read(dir)).or_else(|| atlauncher::read(dir));
        // Broken or very old. In a folder of unknown origin it can be from any program.
        read.or_else(|| Some(Err(unreadable(launcher?, dir))))
    } else if has("config.json") {
        gdlauncher::read_old(dir)
    } else {
        None
    };
    let hit = read.is_some();
    if let Some(read) = read {
        scan.add(read);
    }
    hit
}

fn unreadable(launcher: Launcher, dir: &Path) -> Problem {
    let name = dir.file_name().and_then(|n| tidy(&n.to_string_lossy(), 64)).unwrap_or_default();
    Problem { launcher, name, why: Why::Unreadable }
}

/// A folder named in the settings of the other launcher is not there.
fn folder_missing(launcher: Launcher, dir: &Path) -> Problem {
    Problem { launcher, name: dir.display().to_string(), why: Why::FolderMissing }
}

/// A folder or file name taken from another launcher's data: never a path that leads elsewhere.
fn plain_name(s: &str) -> Option<&str> {
    let ok = !s.is_empty() && s != "." && s != ".." && !s.contains(['/', '\\', ':', '\0']);
    ok.then_some(s)
}

#[cfg(test)]
mod tests;
