//! `dbl-instances`: instances on disk.
//!
//! ```text
//! instances/<uuid>/instance.json   settings (format see dbl_core::instance)
//! instances/<uuid>/.minecraft/     game folder (saves, options.txt, mods …)
//! instances/<uuid>/natives/        native libraries, unpacked fresh at every start
//! instances/<uuid>/.unfinished     only while a copy or import fills the folder
//! ```
//!
//! Deleting never destroys anything at once: the folder is moved to `backups/deleted/`, and
//! [`InstanceStore::restore`] brings it back. A linked external `.minecraft` folder is never touched.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod copy;
mod picture;
mod trash;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dbl_core::instance::{Instance, Loader};
use dbl_core::paths::DataDirs;
use dbl_core::CoreError;
use thiserror::Error;
use uuid::Uuid;

use copy::Item;
pub use copy::{Copied, Step};
pub use picture::{picture_kind, MAX_PICTURE_BYTES};
pub use trash::Deleted;

const FILE: &str = "instance.json";
/// Tells a folder the launcher did not finish (power cut, crash) from one that lost its
/// `instance.json` in another way: only the first one may be removed.
const UNFINISHED: &str = ".unfinished";

#[derive(Debug, Error)]
pub enum InstanceError {
    #[error("Diese Instanz gibt es nicht (mehr).")]
    NotFound,
    #[error("{0}")]
    Invalid(#[from] CoreError),
    #[error("Instanz konnte nicht gespeichert werden: {0}")]
    Io(String),
    #[error("Abgebrochen.")]
    Cancelled,
    #[error("Der Ordner mit den Spieldateien ist nicht da.")]
    SourceMissing,
    #[error("Der verknüpfte Ordner „{}“ ist nicht da.", .0.display())]
    LinkMissing(PathBuf),
    #[error("„{}“ geht nicht: {why}.", .path.display())]
    BadFolder { path: PathBuf, why: &'static str },
    #[error("Diese Zip-Datei geht nicht: {0}.")]
    BadZip(String),
    #[error("Nicht in den Ordner der Instanz selbst speichern.")]
    ExportInside,
    #[error("Es ist zu wenig Speicherplatz frei.")]
    NoSpace,
    #[error("„{}“ ist gerade in einem anderen Programm geöffnet.", .0.display())]
    InUse(PathBuf),
    #[error("„{}“ konnte nicht kopiert werden: {cause}", .path.display())]
    Copy { path: PathBuf, cause: String },
    #[error("Die Instanz konnte nicht gelöscht werden: {0}")]
    Delete(String),
    #[error("Das ist kein Bild, das der Launcher zeigen kann.")]
    BadPicture,
}

impl InstanceError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "INSTANCE_NOT_FOUND",
            Self::Invalid(_) => "INSTANCE_INVALID",
            Self::Io(_) => "INSTANCE_IO",
            Self::Cancelled => "cancelled",
            Self::SourceMissing => "INSTANCE_SOURCE_MISSING",
            Self::LinkMissing(_) => "INSTANCE_LINK_MISSING",
            Self::BadFolder { .. } => "INSTANCE_BAD_FOLDER",
            Self::BadZip(_) => "INSTANCE_BAD_ZIP",
            Self::ExportInside => "INSTANCE_EXPORT_INSIDE",
            Self::NoSpace => "INSTANCE_NO_SPACE",
            Self::InUse(_) => "INSTANCE_IN_USE",
            Self::Copy { .. } => "INSTANCE_COPY",
            Self::Delete(_) => "DELETE_FAILED",
            Self::BadPicture => "PICTURE_INVALID",
        }
    }

    /// The file or folder it happened at.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::LinkMissing(path) | Self::InUse(path) | Self::Copy { path, .. } | Self::BadFolder { path, .. } => {
                Some(path)
            }
            _ => None,
        }
    }
}

fn io(e: &std::io::Error) -> InstanceError {
    if copy::is_full(e) {
        return InstanceError::NoSpace;
    }
    InstanceError::Io(e.to_string())
}

/// Reading the zip and writing the file are one step: which of the two went wrong at `rel`?
fn unpack_error(rel: &Path, e: &std::io::Error) -> InstanceError {
    use std::io::ErrorKind::{InvalidData, InvalidInput, UnexpectedEof};
    match e.kind() {
        // Damaged content (a wrong checksum, for example).
        InvalidData | InvalidInput | UnexpectedEof => InstanceError::BadZip(e.to_string()),
        _ => copy::at(rel, e),
    }
}

pub type InstanceResult<T> = Result<T, InstanceError>;

/// An `instance.json` that could not be read (shown in the UI instead of hiding it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenInstance {
    pub dir: PathBuf,
    pub reason: String,
}

/// Stays free after a copy: a full disk would trouble every other program and the system.
pub const KEEP_FREE: u64 = 500 * 1024 * 1024;

/// Import limits (protection against "zip bombs" and broken archives).
pub const MAX_IMPORT_BYTES: u64 = 8 * 1024 * 1024 * 1024;
pub const MAX_IMPORT_ENTRIES: usize = 200_000;
/// A single entry may unpack to at most this many times its packed size (plus 1 MB).
const MAX_RATIO: u64 = 200;

/// JVM arguments that load code or run programs outside the game. Only used for a warning
/// in the UI: imported instances never keep ANY JVM argument (an argument file `@x` or
/// `-XX:VMOptionsFile` could hide anything, so no list is safe enough for foreign input).
const DANGEROUS_JVM: &[&str] = &[
    "@",
    "-javaagent",
    "-agentlib",
    "-agentpath",
    "-Xrun",
    "-XX:OnError",
    "-XX:OnOutOfMemoryError",
    "-XX:VMOptionsFile",
    "-XX:Flags",
    "-Xbootclasspath",
    "--patch-module",
    "--upgrade-module-path",
    "-Djava.ext.dirs",
    "-Djava.endorsed.dirs",
];

pub fn is_dangerous_jvm_arg(arg: &str) -> bool {
    DANGEROUS_JVM.iter().any(|d| arg.starts_with(d))
}

/// Everything that belongs to one computer or person, or could run something: removed
/// before an instance is shared (export) and again when one is taken in (import).
pub fn strip_for_sharing(inst: &mut Instance) {
    inst.linked_game_dir = None;
    inst.mods_dir = None;
    inst.account = None;
    inst.java = dbl_core::instance::JavaChoice::Auto;
    inst.env.clear();
    inst.jvm_args.clear();
    inst.pre_launch = None;
    inst.post_launch = None;
    // A server or Realm of the sender would be joined right at the first start.
    inst.quick_play = None;
    inst.source = None;
    inst.background = None;
    inst.icon = inst.icon.take().filter(|i| i.starts_with("builtin:"));
}

/// Files in a game folder that are not for others, left out when an instance is shared: logs
/// and caches (names, addresses, paths), what other launchers keep in a linked folder, and the
/// accounts some mods store there. Whoever gets such a file can use the account. Folders with
/// content of the pack or the worlds are not searched for such names.
fn private(rel: &Path) -> bool {
    let parts: Vec<String> = rel.iter().map(|p| p.to_string_lossy().to_ascii_lowercase()).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let account = |name: &str| {
        ["account", "password", "credential", "do_not_send"].iter().any(|w| name.contains(w))
            || ["alts.", "ias.", "reauth", ".reauth"].iter().any(|w| name.starts_with(w))
    };
    match parts.as_slice() {
        [name] => {
            matches!(
                *name,
                "logs"
                    | "crash-reports"
                    | "usercache.json"
                    | "usernamecache.json"
                    | "essential"
                    | ".ias"
                    | "assets"
                    | "libraries"
                    | "versions"
                    | "runtime"
                    | "bin"
                    | "natives"
                    | "launcher"
                    | "cachedimages"
                    | "webcache"
                    | "webcache2"
                    | "clientid.txt"
                    | "treatment_tags.json"
                    // Private keys that sign the player's chat messages.
                    | "profilekeys"
                    // The last commands, also `/login <password>`.
                    | "command_history.txt"
                    // Settings of other launchers in a linked folder: paths, account, commands.
                    | "minecraftinstance.json"
                    | "profile.json"
                    | "config.json"
            ) || ["launcher_", "tlauncher", "instance.json"].iter().any(|w| name.starts_with(w))
                // Java's crash files and dumps hold the whole command line with the access token.
                || ["hs_err_pid", "replay_pid", "java_pid"].iter().any(|w| name.starts_with(w))
                || name.ends_with(".log")
                || account(name)
        }
        ["saves" | "mods" | "resourcepacks" | "shaderpacks" | "datapacks" | "kubejs" | "scripts", ..]
        | ["schematics" | "screenshots" | "replay_recordings", ..] => false,
        // Backups a mod makes of its own settings hold its accounts as well.
        ["config", "ias"] | [_, "backups"] => true,
        [_, name] | ["config", _, name] => account(name),
        _ => false,
    }
}

#[derive(Debug, Clone)]
pub struct InstanceStore {
    dirs: DataDirs,
    /// Held while an `instance.json` is read, changed and written again: a game that ends writes its
    /// play time while the player changes something else.
    change: Arc<Mutex<()>>,
}

/// Free space on the drive of this folder, which does not have to exist yet.
pub fn free_space_at(dir: &Path) -> Option<u64> {
    dir.ancestors().find_map(|d| fs4::available_space(d).ok())
}

impl InstanceStore {
    pub fn new(dirs: DataDirs) -> Self {
        Self { dirs, change: Arc::default() }
    }

    fn locked(&self) -> MutexGuard<'_, ()> {
        self.change.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn dir(&self, id: &Uuid) -> PathBuf {
        self.dirs.instance_dir(id)
    }

    /// The game folder: a linked external `.minecraft` or the instance's own.
    pub fn game_dir(&self, inst: &Instance) -> PathBuf {
        inst.linked_game_dir.clone().unwrap_or_else(|| self.dir(&inst.id).join(".minecraft"))
    }

    /// The game folder, ready to use: the instance's own one is created if it is missing. A linked
    /// one never is: it was moved or deleted, or its drive is not connected. An empty folder in
    /// its place would look as if all worlds were gone.
    pub fn open_game_dir(&self, inst: &Instance) -> InstanceResult<PathBuf> {
        let dir = self.game_dir(inst);
        if inst.linked_game_dir.is_none() {
            std::fs::create_dir_all(&dir).map_err(|e| io(&e))?;
        } else if !dir.is_dir() {
            return Err(InstanceError::LinkMissing(dir));
        }
        Ok(dir)
    }

    pub fn natives_dir(&self, id: &Uuid) -> PathBuf {
        self.dir(id).join("natives")
    }

    /// All instances, most recently played first, then by name. Unreadable ones separately.
    pub fn list(&self) -> (Vec<Instance>, Vec<BrokenInstance>) {
        let mut ok = Vec::new();
        let mut broken = Vec::new();
        let Ok(rd) = std::fs::read_dir(self.dirs.instances()) else { return (ok, broken) };
        for e in rd.flatten() {
            let dir = e.path();
            // Only folders named like an instance id; anything else is not ours.
            let Some(id) = dir.file_name().and_then(|n| n.to_str()).and_then(|n| Uuid::parse_str(n).ok()) else {
                continue;
            };
            if !dir.join(FILE).is_file() {
                continue;
            }
            match self.load(&id) {
                Ok(i) => ok.push(i),
                Err(err) => broken.push(BrokenInstance { dir, reason: err.to_string() }),
            }
        }
        ok.sort_by(|a, b| {
            b.last_played_at.cmp(&a.last_played_at).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        (ok, broken)
    }

    pub fn load(&self, id: &Uuid) -> InstanceResult<Instance> {
        let text = match std::fs::read_to_string(self.dir(id).join(FILE)) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(InstanceError::NotFound),
            Err(e) => return Err(io(&e)),
        };
        let inst = Instance::from_json(&text)?;
        // The folder name decides which instance this is, not the file content.
        if inst.id != *id {
            return Err(InstanceError::Invalid(CoreError::Ungueltig {
                feld: "id",
                grund: "passt nicht zum Ordner".into(),
            }));
        }
        Ok(inst)
    }

    /// New vanilla instance with its own game folder.
    pub fn create(&self, name: &str, minecraft: &str, now: i64) -> InstanceResult<Instance> {
        self.create_with_loader(name, minecraft, Loader::Vanilla, now)
    }

    /// Like [`Self::create`], with a mod loader (checked like every other field).
    pub fn create_with_loader(
        &self,
        name: &str,
        minecraft: &str,
        loader: Loader,
        now: i64,
    ) -> InstanceResult<Instance> {
        let mut inst = Instance::new(name.trim(), minecraft.trim(), now);
        inst.game.loader = loader;
        self.create_from(&inst)?;
        Ok(inst)
    }

    /// A new, empty instance with these settings.
    pub fn create_from(&self, inst: &Instance) -> InstanceResult<()> {
        inst.validate()?;
        std::fs::create_dir_all(self.dir(&inst.id).join(".minecraft")).map_err(|e| io(&e))?;
        self.save(inst)
    }

    /// Checks and writes `instance.json` (via a temporary file, so a crash never leaves half a file).
    pub fn save(&self, inst: &Instance) -> InstanceResult<()> {
        inst.validate()?;
        let dir = self.dir(&inst.id);
        if !dir.is_dir() {
            return Err(InstanceError::NotFound);
        }
        write_atomic(&dir.join(FILE), inst.to_json()?.as_bytes())
    }

    /// Changes the given top-level fields (each replaced as a whole, e.g. all of `env`).
    /// Id, creation time, play time and pack origin stay as they are. Another version or mod loader
    /// can damage worlds and settings: before that a [`backup`](Self::backup) is made, and without
    /// one nothing is changed.
    pub fn update(&self, id: &Uuid, patch: &serde_json::Value, now: i64) -> InstanceResult<Instance> {
        let _guard = self.locked();
        let old = self.load(id)?;
        let mut value = serde_json::to_value(&old).map_err(|e| InstanceError::Io(e.to_string()))?;
        if let (Some(target), Some(p)) = (value.as_object_mut(), patch.as_object()) {
            for (k, v) in p {
                target.insert(k.clone(), v.clone());
            }
        } else {
            return Err(InstanceError::Invalid(CoreError::Ungueltig { feld: "patch", grund: "kein Objekt".into() }));
        }
        let mut next: Instance = serde_json::from_value(value)
            .map_err(|e| InstanceError::Invalid(CoreError::Ungueltig { feld: "patch", grund: e.to_string() }))?;
        next.id = old.id;
        next.format = old.format;
        next.created_at = old.created_at;
        next.playtime_secs = old.playtime_secs;
        next.last_played_at = old.last_played_at;
        next.source = old.source.clone();
        next.mods_dir = old.mods_dir.clone();
        // Pre-/post-launch commands do not run yet; they are not accepted until they do.
        next.pre_launch = old.pre_launch.clone();
        next.post_launch = old.post_launch.clone();
        next.name = next.name.trim().to_string();
        next.group = next.group.map(|g| g.trim().to_string()).filter(|g| !g.is_empty());
        // Only a NEW link is checked: an existing one on an unplugged drive must not block
        // every other change.
        if let Some(dir) = next.linked_game_dir.as_ref().filter(|d| old.linked_game_dir.as_ref() != Some(*d)) {
            self.check_linked_dir(dir)?;
        }
        next.validate()?;
        if next.game != old.game {
            self.backup(id, now)?;
        }
        self.save(&next)?;
        self.drop_picture(&old, &next);
        Ok(next)
    }

    /// Copy with a new id and "(Kopie)" in the name; worlds and settings are copied,
    /// natives are not. A linked external folder stays linked (it is not copied): both then use
    /// the same worlds, and the UI says so. Also returns what else was copied, or left out
    /// because it is a link.
    pub fn duplicate(&self, id: &Uuid, now: i64) -> InstanceResult<(Instance, Copied)> {
        let old = self.load(id)?;
        let mut copy = old.clone();
        copy.id = Uuid::new_v4();
        let name: String = format!("{} (Kopie)", old.name).chars().take(64).collect();
        copy.name = name;
        copy.created_at = now;
        copy.playtime_secs = 0;
        copy.last_played_at = None;
        let from = self.dir(&old.id);
        let skip = |rel: &Path| [FILE, UNFINISHED, "natives"].iter().any(|own| rel == Path::new(own));
        self.check_space(&copy::measure(&from, &skip, &mut |_| true)?)?;
        let copied = self.build(&copy, |to| copy::copy(&from, to, &skip, &mut |_| true))?;
        Ok((copy, copied))
    }

    /// New instance with a copy of a game folder from elsewhere (another launcher). `leave`:
    /// paths in it that are not wanted. The original is only read.
    pub fn take_in(
        &self,
        inst: &Instance,
        from: &Path,
        leave: &dyn Fn(&Path) -> bool,
        step: Step,
    ) -> InstanceResult<Copied> {
        self.check_source(from)?;
        self.build(inst, |dir| copy::copy(from, &dir.join(".minecraft"), leave, step))
    }

    /// New instance that uses the game folder of another launcher where it is, without a copy.
    /// Both launchers then work with the same files; deleting the instance here leaves them.
    pub fn link_in(&self, inst: &Instance, dir: &Path) -> InstanceResult<()> {
        self.check_linked_dir(dir)?;
        let inst = Instance { linked_game_dir: Some(dir.to_path_buf()), ..inst.clone() };
        self.build(&inst, |_| Ok(()))
    }

    /// What [`take_in`](Self::take_in) would copy.
    pub fn measure(&self, from: &Path, leave: &dyn Fn(&Path) -> bool, step: Step) -> InstanceResult<Copied> {
        self.check_source(from)?;
        copy::measure(from, leave, step)
    }

    /// Not a folder that holds the launcher's own data, like the home folder (some profiles use
    /// it): everything the player has would come along, and the copy into itself, without end.
    fn check_source(&self, from: &Path) -> InstanceResult<()> {
        let real = std::fs::canonicalize(from).map_err(|_| InstanceError::SourceMissing)?;
        // Has to exist to be recognised.
        std::fs::create_dir_all(self.dirs.instances()).map_err(|e| io(&e))?;
        if self.own_folders().iter().any(|own| own.starts_with(&real)) {
            return Err(InstanceError::BadFolder { path: from.to_path_buf(), why: "darin liegt auch der Launcher" });
        }
        Ok(())
    }

    /// Real paths (no `..`, links or other spelling) of the data folder and of the one with the
    /// instances, which can lie on another drive.
    fn own_folders(&self) -> [PathBuf; 2] {
        [self.dirs.root.clone(), self.dirs.instances()].map(|d| std::fs::canonicalize(&d).unwrap_or(d))
    }

    /// Free space for instances in bytes, if the system tells. Their folder can lie on another
    /// drive than the rest; it does not exist before the first instance.
    pub fn free_space(&self) -> Option<u64> {
        [&self.dirs.instances(), &self.dirs.root].into_iter().find_map(|d| fs4::available_space(d).ok())
    }

    /// Is there room for all of it, and something left for the others?
    fn check_space(&self, size: &Copied) -> InstanceResult<()> {
        match self.free_space() {
            Some(free) if free < size.on_disk().saturating_add(KEEP_FREE) => Err(InstanceError::NoSpace),
            _ => Ok(()),
        }
    }

    /// Creates the folder of a new instance; `fill` writes what belongs into it. Only then comes
    /// `instance.json`, so an instance is never listed half. After an error nothing is left.
    fn build<T>(&self, inst: &Instance, fill: impl FnOnce(&Path) -> InstanceResult<T>) -> InstanceResult<T> {
        let building = self.begin(inst)?;
        let out = fill(&building.dir)?;
        building.finish(inst)?;
        Ok(out)
    }

    /// Like `build`, for files that take longer to come (a modpack from the internet).
    pub fn begin(&self, inst: &Instance) -> InstanceResult<Building> {
        inst.validate()?;
        let mut building = Building { store: self.clone(), dir: self.dir(&inst.id), marker: None };
        std::fs::create_dir_all(&building.dir).map_err(|e| io(&e))?;
        let marker = std::fs::File::create(building.dir.join(UNFINISHED)).map_err(|e| io(&e))?;
        // Held until the end, so a second launcher does not take this copy for an abandoned
        // one. Where files cannot be locked it goes on without.
        let _ = fs4::FileExt::try_lock(&marker);
        building.marker = Some(marker);
        Ok(building)
    }

    /// Folders of instances that were never finished because the launcher was ended in the
    /// middle; for [`discard`]. A copy that is still running is not one of them.
    pub fn unfinished(&self) -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(self.dirs.instances()) else { return Vec::new() };
        let mut found = Vec::new();
        for dir in rd.flatten().map(|e| e.path()) {
            // The lock first: whoever still copies writes `instance.json` before letting go of it.
            let Ok(marker) = std::fs::File::open(dir.join(UNFINISHED)) else { continue };
            if matches!(fs4::FileExt::try_lock(&marker), Err(fs4::TryLockError::WouldBlock)) {
                continue;
            }
            match dir.join(FILE).try_exists() {
                Ok(false) => found.push(dir),
                // Complete, only the marker was left over. It must not stay: should the
                // `instance.json` ever get lost, all worlds would be taken for leftovers.
                Ok(true) => {
                    drop(marker);
                    let _ = std::fs::remove_file(dir.join(UNFINISHED));
                }
                // Not readable right now says nothing about what is in there.
                Err(_) => {}
            }
        }
        found
    }

    /// A linked game folder must be a real folder of its own: not the root of a drive, not
    /// the launcher's data folder (or inside it), not the folder that contains it.
    fn check_linked_dir(&self, dir: &Path) -> InstanceResult<()> {
        let bad = |why| InstanceError::BadFolder { path: dir.to_path_buf(), why };
        // A path that depends on where the launcher was started would point elsewhere next time.
        if !dir.is_absolute() || !dir.is_dir() {
            return Err(InstanceError::SourceMissing);
        }
        let real = std::fs::canonicalize(dir).map_err(|e| io(&e))?;
        if real.parent().is_none() {
            return Err(bad("das ist ein ganzes Laufwerk"));
        }
        if self.own_folders().iter().any(|own| real.starts_with(own) || own.starts_with(&real)) {
            return Err(bad("er gehört zum Launcher oder enthält ihn"));
        }
        Ok(())
    }

    /// Zip with `instance.json`, its picture and the game folder under `.minecraft/`, all without
    /// anything personal (see [`strip_for_sharing`] and [`private`]), without natives. The zip may not
    /// be saved inside the instance or game folder (it would pack itself). Returns the links in the
    /// game folder: they are not followed, so what is behind them is missing in the zip.
    pub fn export(&self, id: &Uuid, dest: &Path) -> InstanceResult<Vec<PathBuf>> {
        let mut inst = self.load(id)?;
        let game = self.open_game_dir(&inst)?;
        let picture = self.picture(&inst).and_then(|p| std::fs::read(p).ok());
        let icon = inst.icon.clone();
        strip_for_sharing(&mut inst);
        if picture.is_some() {
            inst.icon = icon;
        }
        self.pack(&inst, &game, picture.as_deref(), dest, &private, &[])
    }

    /// Everything of the instance as a zip in `backups/profiles/`, before a change that could damage
    /// it. "Import" makes a new instance of it. Only logs and caches are left out. What is behind a
    /// link (worlds on another drive) comes along: the game changes it just the same. `None`: there
    /// is nothing in it yet that could be lost.
    pub fn backup(&self, id: &Uuid, now: i64) -> InstanceResult<Option<PathBuf>> {
        let inst = self.load(id)?;
        let game = self.open_game_dir(&inst)?;
        let mut size = copy::measure(&game, &rebuilt, &mut |_| true)?;
        let mut linked = Vec::new();
        for link in std::mem::take(&mut size.links) {
            // A link that leads nowhere has nothing to lose.
            let Ok(real) = std::fs::canonicalize(game.join(&link)) else { continue };
            if real.is_dir() {
                let more = copy::measure(&real, &|_| false, &mut |_| true)?;
                size.files += more.files;
                size.bytes += more.bytes;
            } else if let Ok(meta) = std::fs::metadata(&real) {
                size.files += 1;
                size.bytes += meta.len();
            }
            linked.push((link, real));
        }
        if size.files == 0 {
            return Ok(None);
        }
        self.check_space(&size)?;
        let dir = self.dirs.backups().join("profiles");
        std::fs::create_dir_all(&dir).map_err(|e| io(&e))?;
        let dest = dir.join(format!("{id}-{now}.zip"));
        let picture = self.picture(&inst).and_then(|p| std::fs::read(p).ok());
        self.pack(&inst, &game, picture.as_deref(), &dest, &rebuilt, &linked)?;
        Ok(Some(dest))
    }

    fn pack(
        &self,
        inst: &Instance,
        game: &Path,
        picture: Option<&[u8]>,
        dest: &Path,
        leave: &dyn Fn(&Path) -> bool,
        linked: &[(PathBuf, PathBuf)],
    ) -> InstanceResult<Vec<PathBuf>> {
        use std::io::Write as _;
        let id = &inst.id;
        let dest_dir = dest.parent().and_then(|p| std::fs::canonicalize(p).ok());
        let inside = |d: &Path| {
            [std::fs::canonicalize(game).ok(), std::fs::canonicalize(self.dir(id)).ok()]
                .into_iter()
                .flatten()
                .any(|own| d.starts_with(own))
        };
        if dest_dir.as_deref().is_some_and(inside) {
            return Err(InstanceError::ExportInside);
        }
        // Two instances saved under the same name do not get in each other's way.
        let tmp = dest.with_extension(format!("zip.{}.tmp", id.simple()));
        let file = std::fs::File::create(&tmp).map_err(|e| copy::at(dest, &e))?;
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
        let opts = zip::write::SimpleFileOptions::default().large_file(true);
        let z = |e: zip::result::ZipError| match e {
            zip::result::ZipError::Io(e) => copy::at(dest, &e),
            e => InstanceError::Io(e.to_string()),
        };
        let mut links = Vec::new();
        let run = (|| -> InstanceResult<()> {
            zip.start_file(FILE, opts).map_err(z)?;
            zip.write_all(inst.to_json()?.as_bytes()).map_err(|e| io(&e))?;
            if let (Some(bytes), Some(name)) = (picture, picture::own(inst)) {
                zip.start_file(name, opts).map_err(z)?;
                zip.write_all(bytes).map_err(|e| io(&e))?;
            }
            let named = |rel: &Path| format!(".minecraft/{}", rel.to_string_lossy().replace('\\', "/"));
            let mut add = |rel: &Path, from: &Path, item: Item| -> InstanceResult<()> {
                match item {
                    Item::Folder => zip.add_directory(format!("{}/", named(rel)), opts).map_err(z)?,
                    Item::File(_) => {
                        zip.start_file(named(rel), opts).map_err(z)?;
                        let mut f = std::fs::File::open(from).map_err(|e| copy::at(rel, &e))?;
                        std::io::copy(&mut f, &mut zip).map_err(|e| copy::at(rel, &e))?;
                    }
                    Item::Link => links.push(rel.to_path_buf()),
                }
                Ok(())
            };
            copy::walk(game, leave, &mut |rel, item| match item {
                Item::Link if linked.iter().any(|(link, _)| link == rel) => Ok(()),
                item => add(rel, &game.join(rel), item),
            })?;
            for (link, real) in linked {
                let meta = std::fs::metadata(real).map_err(|e| copy::at(link, &e))?;
                if meta.is_dir() {
                    add(link, real, Item::Folder)?;
                    copy::walk(real, &|_| false, &mut |rel, item| add(&link.join(rel), &real.join(rel), item))?;
                } else {
                    add(link, real, Item::File(meta))?;
                }
            }
            zip.finish().map_err(z)?.flush().map_err(|e| io(&e))
        })();
        let saved = run.and_then(|()| std::fs::rename(&tmp, dest).map_err(|e| copy::at(dest, &e)));
        if saved.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        saved.map(|()| links)
    }

    /// Imports a zip made by [`export`](Self::export) as a NEW instance. Everything that
    /// points to the other computer or could run programs is dropped: linked folders, own
    /// Java path, account, environment variables, dangerous JVM arguments.
    pub fn import(&self, src: &Path, now: i64) -> InstanceResult<Instance> {
        let bad = |why: &str| InstanceError::BadZip(why.to_string());
        let z = |e: zip::result::ZipError| bad(&e.to_string());
        let file = std::fs::File::open(src).map_err(|e| bad(&e.to_string()))?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(z)?;
        // Our own backup of a large profile has to come back whatever its size is, as long as there is
        // room for it.
        let real = |p: &Path| std::fs::canonicalize(p).ok();
        let backups = real(&self.dirs.backups().join("profiles"));
        let own = backups.zip(real(src)).is_some_and(|(dir, src)| src.starts_with(dir));
        let max_bytes = if own { u64::MAX } else { MAX_IMPORT_BYTES };
        if zip.len() > MAX_IMPORT_ENTRIES && !own {
            return Err(bad("zu viele Dateien"));
        }
        let mut declared: u64 = 0;
        for i in 0..zip.len() {
            let e = zip.by_index_raw(i).map_err(z)?;
            if !own && e.size() > e.compressed_size().saturating_mul(MAX_RATIO).saturating_add(1024 * 1024) {
                return Err(bad("verdächtig stark gepackt"));
            }
            declared = declared.saturating_add(e.size());
        }
        if declared > max_bytes {
            return Err(bad("zu groß"));
        }
        let mut text = String::new();
        {
            let mut entry = zip.by_name(FILE).map_err(|_| bad("keine instance.json"))?;
            std::io::Read::read_to_string(&mut std::io::Read::take(&mut entry, 1024 * 1024), &mut text)
                .map_err(|e| bad(&e.to_string()))?;
        }
        let mut inst = Instance::from_json(&text).map_err(|e| bad(&e.to_string()))?;
        inst.id = Uuid::new_v4();
        inst.created_at = now;
        inst.playtime_secs = 0;
        inst.last_played_at = None;
        // A picture that is none, or too large, is left out: the player can choose another one.
        let picture = picture::own(&inst).and_then(|name| {
            let mut bytes = Vec::new();
            let entry = zip.by_name(name).ok()?;
            std::io::Read::read_to_end(&mut std::io::Read::take(entry, MAX_PICTURE_BYTES + 1), &mut bytes).ok()?;
            Some(bytes)
        });
        strip_for_sharing(&mut inst);
        self.check_space(&Copied { files: zip.len() as u64, bytes: declared, links: Vec::new() })?;

        let building = self.begin(&inst)?;
        if let Some(bytes) = picture {
            let _ = picture::store_in(&building.dir, &mut inst, &bytes, now);
        }
        (|game: &Path| {
            let mut written: u64 = 0;
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i).map_err(z)?;
                if entry.name().map_err(z)?.split(['/', '\\']).any(|part| part == "..") {
                    return Err(bad("unsicherer Pfad"));
                }
                // Windows knows fewer names than the other systems: `Haus?.nbt` becomes `Haus-.nbt`.
                let path = entry.mangled_name().map_err(z)?;
                let Ok(rel) = path.strip_prefix(".minecraft") else { continue };
                // Links in the archive are never created (could point anywhere).
                if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
                    continue;
                }
                let out = game.join(rel);
                if entry.is_dir() {
                    std::fs::create_dir_all(&out).map_err(|e| copy::at(rel, &e))?;
                    continue;
                }
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| copy::at(rel, &e))?;
                }
                let mut w = create_free(&out).map_err(|e| copy::at(rel, &e))?;
                // More than was declared would go past the check for free space.
                let left = declared - written;
                let n = std::io::copy(&mut std::io::Read::take(&mut entry, left.saturating_add(1)), &mut w)
                    .map_err(|e| unpack_error(rel, &e))?;
                written += n;
                if written > declared {
                    return Err(bad("zu groß"));
                }
            }
            Ok(())
        })(&building.open_game_dir()?)?;
        building.finish(&inst)?;
        Ok(inst)
    }

    /// After a game session: last played and play time.
    pub fn record_play(&self, id: &Uuid, started_at: i64, secs: u64) -> InstanceResult<Instance> {
        let _guard = self.locked();
        let mut inst = self.load(id)?;
        inst.last_played_at = Some(started_at);
        inst.playtime_secs = inst.playtime_secs.saturating_add(secs);
        self.save(&inst)?;
        Ok(inst)
    }
}

/// A new instance whose folder is still being filled. Dropped before [`finish`](Self::finish), e.g.
/// after an error or "cancel", nothing is left of it.
#[derive(Debug)]
pub struct Building {
    store: InstanceStore,
    dir: PathBuf,
    /// Open (and locked) as long as it is not finished.
    marker: Option<std::fs::File>,
}

impl Building {
    /// Its game folder, still empty.
    pub fn open_game_dir(&self) -> InstanceResult<PathBuf> {
        let dir = self.dir.join(".minecraft");
        std::fs::create_dir_all(&dir).map_err(|e| io(&e))?;
        Ok(dir)
    }

    /// Everything is there: from now on the instance is listed.
    pub fn finish(mut self, inst: &Instance) -> InstanceResult<()> {
        self.open_game_dir()?;
        self.store.save(inst)?;
        self.marker = None;
        let _ = std::fs::remove_file(self.dir.join(UNFINISHED));
        Ok(())
    }
}

impl Drop for Building {
    fn drop(&mut self) {
        // Windows removes no file that is still open.
        let begun = self.marker.take().is_some();
        if begun || !self.dir.join(FILE).exists() {
            let _ = discard(&self.dir);
        }
    }
}

/// What a game writes again by itself, or what only tells about earlier starts.
fn rebuilt(rel: &Path) -> bool {
    [
        "logs",
        "crash-reports",
        ".fabric",
        ".quilt",
        ".mixin.out",
        "natives",
        "libraries",
        "versions",
        "assets",
        "webcache2",
    ]
    .iter()
    .any(|name| rel == Path::new(name))
}

/// Removes the folder of an instance that was never finished. The marker goes last: should this
/// be interrupted as well, the next start still finds the rest.
pub fn discard(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name() == UNFINISHED {
            continue;
        }
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(entry.path())?;
        } else {
            std::fs::remove_file(entry.path())?;
        }
    }
    std::fs::remove_dir_all(dir)
}

/// Creates the file, or `name (2)` if there is one with this name already: `Karte.txt` and
/// `karte.txt` are two files on Linux, but the same one on Windows and macOS.
fn create_free(path: &Path) -> std::io::Result<std::fs::File> {
    let text = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (name, end) = (text(path.file_stem()), text(path.extension()));
    let mut result = std::fs::File::create_new(path);
    for n in 2..100 {
        if !result.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::AlreadyExists) {
            break;
        }
        let dot = if end.is_empty() { "" } else { "." };
        result = std::fs::File::create_new(path.with_file_name(format!("{name} ({n}){dot}{end}")));
    }
    result
}

fn write_atomic(path: &Path, bytes: &[u8]) -> InstanceResult<()> {
    let tmp = path.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp).map_err(|e| io(&e))?;
    f.write_all(bytes).map_err(|e| io(&e))?;
    f.sync_all().map_err(|e| io(&e))?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| io(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> (InstanceStore, PathBuf) {
        let home = std::env::temp_dir().join(format!("dbl-inst-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        (InstanceStore::new(DataDirs::in_home(&home)), home)
    }

    #[test]
    fn create_list_save_delete() {
        let (s, home) = store("cycle");
        let a = s.create("Survival", "1.21.4", 100).unwrap();
        let mut b = s.create("  Creative ", "26.4.1", 200).unwrap();
        assert_eq!(b.name, "Creative");
        // Its own game folder is made again if somebody removed it.
        std::fs::remove_dir_all(s.game_dir(&a)).unwrap();
        assert!(s.open_game_dir(&a).unwrap().is_dir());

        b.favorite = true;
        s.save(&b).unwrap();
        s.record_play(&b.id, 300, 60).unwrap();
        s.record_play(&b.id, 400, 30).unwrap();
        let (list, broken) = s.list();
        assert!(broken.is_empty());
        assert_eq!(list.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Creative", "Survival"]);
        assert_eq!((list[0].playtime_secs, list[0].last_played_at, list[0].favorite), (90, Some(400), true));

        std::fs::write(s.game_dir(&a).join("options.txt"), "x").unwrap();
        let key = s.delete(&a.id, 500).unwrap();
        assert!(matches!(s.load(&a.id), Err(InstanceError::NotFound)));
        assert_eq!(s.list().0.len(), 1);
        let trash = s.trash();
        assert_eq!((trash.len(), trash[0].deleted_at, trash[0].instance.name.as_str()), (1, 500, "Survival"));
        // Back as it was, and only once.
        assert_eq!(s.restore(&key).unwrap(), a);
        assert_eq!(std::fs::read_to_string(s.game_dir(&a).join("options.txt")).unwrap(), "x");
        assert!(matches!(s.restore(&key), Err(InstanceError::NotFound)));
        assert!(s.trash().is_empty());
        // Twice in the same second: both stay apart. "For good" removes exactly one.
        let first = s.delete(&a.id, 500).unwrap();
        s.create_from(&a).unwrap();
        let second = s.delete(&a.id, 500).unwrap();
        assert_ne!(first, second);
        s.purge(&first).unwrap();
        assert_eq!(s.trash().iter().map(|d| d.key.as_str()).collect::<Vec<_>>(), [second.as_str()]);
        assert!(matches!(s.purge("../../instances"), Err(InstanceError::NotFound)));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn bad_input_and_broken_files() {
        let (s, home) = store("bad");
        assert!(matches!(s.create("", "1.21", 0), Err(InstanceError::Invalid(_))));
        assert!(matches!(s.create("X", "../../evil", 0), Err(InstanceError::Invalid(_))));

        // A copied instance.json (other id than its folder) and a garbled one.
        let a = s.create("A", "1.21", 0).unwrap();
        let other = s.dir(&Uuid::new_v4());
        std::fs::create_dir_all(&other).unwrap();
        std::fs::copy(s.dir(&a.id).join("instance.json"), other.join("instance.json")).unwrap();
        let garbled = s.dir(&Uuid::new_v4());
        std::fs::create_dir_all(&garbled).unwrap();
        std::fs::write(garbled.join("instance.json"), "{kaputt").unwrap();
        // Not an instance folder at all: ignored.
        std::fs::create_dir_all(home.join(".darkbot-launcher/instances/notes")).unwrap();

        let (ok, broken) = s.list();
        assert_eq!(ok.len(), 1);
        assert_eq!(broken.len(), 2);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn create_with_a_loader() {
        let (s, home) = store("loader");
        let fabric = Loader::Fabric { version: "0.17.2".into() };
        let a = s.create_with_loader("Mods", "1.21.4", fabric.clone(), 0).unwrap();
        assert_eq!(s.load(&a.id).unwrap().game.loader, fabric);
        let bad = Loader::Quilt { version: "../../x".into() };
        assert!(matches!(s.create_with_loader("B", "1.21.4", bad, 0), Err(InstanceError::Invalid(_))));
        assert_eq!(s.list().0.len(), 1);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn update_keeps_protected_fields() {
        let (s, home) = store("update");
        let a = s.create("A", "1.21", 10).unwrap();
        s.record_play(&a.id, 20, 100).unwrap();
        let patch = serde_json::json!({
            "name": " Neu ", "memory": {"minMb": 1024, "maxMb": 6144}, "jvmArgs": ["-XX:+UseG1GC"],
            "id": uuid::Uuid::new_v4(), "playtimeSecs": 0, "createdAt": 0,
            "quickPlay": {"kind": "server", "address": "play.x.net"}
        });
        let b = s.update(&a.id, &patch, 30).unwrap();
        assert_eq!(
            (b.id, b.name.as_str(), b.memory.max_mb, b.playtime_secs, b.created_at),
            (a.id, "Neu", 6144, 100, 10)
        );
        assert!(s.update(&a.id, &serde_json::json!({"memory": {"minMb": 9000, "maxMb": 1024}}), 30).is_err());
        assert_eq!(s.load(&a.id).unwrap(), b, "invalid change not saved");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn duplicate_export_import() {
        let (s, home) = store("copy");
        let mut a = s.create("Survival", "1.21", 0).unwrap();
        a.jvm_args =
            vec!["-XX:+UseG1GC".into(), "-javaagent:evil.jar".into(), "-XX:OnOutOfMemoryError=rm -rf ~".into()];
        a.env.insert("JAVA_TOOL_OPTIONS".into(), "-Dx".into());
        a.java = dbl_core::instance::JavaChoice::Custom { path: "/usr/bin/java".into() };
        a.account = Some("acc-1".into());
        s.save(&a).unwrap();
        let game = s.game_dir(&a);
        std::fs::create_dir_all(game.join("saves/Welt")).unwrap();
        std::fs::write(game.join("saves/Welt/level.dat"), "welt").unwrap();
        std::fs::create_dir_all(s.natives_dir(&a.id)).unwrap();
        std::fs::write(s.natives_dir(&a.id).join("x.so"), "n").unwrap();

        let (copy, copied) = s.duplicate(&a.id, 5).unwrap();
        assert_eq!((copy.name.as_str(), copied.files), ("Survival (Kopie)", 1));
        assert_eq!(std::fs::read_to_string(s.game_dir(&copy).join("saves/Welt/level.dat")).unwrap(), "welt");
        assert!(!s.natives_dir(&copy.id).exists());

        let zip = home.join("export.zip");
        // Not into its own folder (would pack itself).
        assert!(matches!(s.export(&a.id, &game.join("x.zip")), Err(InstanceError::ExportInside)));
        s.export(&a.id, &zip).unwrap();
        // The zip carries nothing personal.
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("instance.json").unwrap(), &mut text).unwrap();
        assert!(
            !text.contains("JAVA_TOOL_OPTIONS") && !text.contains("acc-1") && !text.contains("/usr/bin/java"),
            "{text}"
        );
        let imported = s.import(&zip, 9).unwrap();
        assert_ne!(imported.id, a.id);
        assert_eq!(std::fs::read_to_string(s.game_dir(&imported).join("saves/Welt/level.dat")).unwrap(), "welt");
        assert!(imported.jvm_args.is_empty(), "no JVM argument from foreign input (could hide @file etc.)");
        assert!(imported.env.is_empty());
        assert_eq!(imported.java, dbl_core::instance::JavaChoice::Auto);
        assert_eq!(imported.account, None);
        assert_eq!(s.list().0.len(), 3);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn another_version_only_with_a_backup() {
        let (s, home) = store("backup");
        let a = s.create("A", "1.21", 0).unwrap();
        let profiles = home.join(".darkbot-launcher/backups/profiles");
        let game =
            |version: &str| serde_json::json!({ "game": { "minecraft": version, "loader": { "kind": "vanilla" } } });
        // Nothing in it yet: nothing to save.
        s.update(&a.id, &game("1.21.1"), 10).unwrap();
        assert!(!profiles.exists());

        let dir = s.game_dir(&a);
        for (file, text) in [("saves/Welt/level.dat", "welt"), ("mods/a.jar", "mod"), ("logs/latest.log", "log")] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        // Other settings need none.
        s.update(&a.id, &serde_json::json!({ "favorite": true }), 20).unwrap();
        s.update(&a.id, &game("1.21.1"), 20).unwrap();
        assert!(!profiles.exists());
        assert!(s.update(&a.id, &game("../x"), 20).is_err());

        // Very well packed, as an empty part of a world is: a foreign file like that is refused.
        std::fs::write(dir.join("saves/Welt/leer.mca"), vec![0u8; 8 * 1024 * 1024]).unwrap();
        #[cfg(unix)]
        {
            let far = home.join("anderes laufwerk/Weit weg");
            std::fs::create_dir_all(far.join("region")).unwrap();
            std::fs::write(far.join("region/r.mca"), "weit").unwrap();
            std::os::unix::fs::symlink(&far, dir.join("saves/Weit weg")).unwrap();
            std::os::unix::fs::symlink(home.join("nichts"), dir.join("saves/Leer")).unwrap();
        }
        s.update(&a.id, &game("1.21.4"), 30).unwrap();
        let zip = profiles.join(format!("{}-30.zip", a.id));
        // It can be brought back as an instance of its own, as it was before.
        let back = s.import(&zip, 40).unwrap();
        assert_eq!((back.game.minecraft.as_str(), back.name.as_str()), ("1.21.1", "A"));
        assert_eq!(std::fs::read_to_string(s.game_dir(&back).join("saves/Welt/level.dat")).unwrap(), "welt");
        assert_eq!(std::fs::read_to_string(s.game_dir(&back).join("mods/a.jar")).unwrap(), "mod");
        assert!(!s.game_dir(&back).join("logs").exists());
        assert_eq!(std::fs::metadata(s.game_dir(&back).join("saves/Welt/leer.mca")).unwrap().len(), 8 * 1024 * 1024);
        if cfg!(unix) {
            let far = s.game_dir(&back).join("saves/Weit weg");
            assert!(!far.is_symlink());
            assert_eq!(std::fs::read_to_string(far.join("region/r.mca")).unwrap(), "weit");
        }
        let foreign = home.join("fremd.zip");
        std::fs::copy(&zip, &foreign).unwrap();
        assert_eq!(s.import(&foreign, 40).unwrap_err().code(), InstanceError::BadZip(String::new()).code());

        // Without a backup the version stays.
        std::fs::remove_dir_all(&profiles).unwrap();
        std::fs::write(&profiles, "im Weg").unwrap();
        assert!(s.update(&a.id, &game("26.4.1"), 50).is_err());
        assert_eq!(s.load(&a.id).unwrap().game.minecraft, "1.21.4");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn own_pictures() {
        let (s, home) = store("picture");
        let a = s.create("A", "1.21", 0).unwrap();
        let png = b"\x89PNG\r\n\x1a\nbild";
        let code = |bytes: &[u8]| s.set_picture(&a.id, bytes, 1).unwrap_err().code();
        assert_eq!(code(b"<svg onload=x>"), "PICTURE_INVALID");
        assert_eq!(code(&[png.as_slice(), &vec![0; 2 * 1024 * 1024]].concat()), "PICTURE_INVALID");
        assert_eq!(s.load(&a.id).unwrap().icon, None);

        let one = s.set_picture(&a.id, png, 1).unwrap();
        let first = s.picture(&one).unwrap();
        assert_eq!(std::fs::read(&first).unwrap(), png);
        // The next one takes its place, and nothing stays behind.
        let two = s.set_picture(&a.id, b"\xff\xd8\xffbild", 2).unwrap();
        assert_eq!(two.icon.as_deref(), Some("icon-2.jpg"));
        assert!(!first.exists());

        // It comes along with a copy and a zip.
        let (copy, _) = s.duplicate(&a.id, 3).unwrap();
        assert!(s.picture(&copy).is_some());
        s.export(&a.id, &home.join("a.zip")).unwrap();
        let back = s.import(&home.join("a.zip"), 4).unwrap();
        assert_eq!(std::fs::read(s.picture(&back).unwrap()).unwrap(), b"\xff\xd8\xffbild");

        // A built-in picture instead.
        let last = s.update(&a.id, &serde_json::json!({ "icon": "builtin:sword" }), 5).unwrap();
        assert!(s.picture(&last).is_none() && !s.dir(&a.id).join("icon-2.jpg").exists());
        // Only its own files are ever removed.
        s.update(&a.id, &serde_json::json!({ "icon": "instance.json" }), 6).unwrap();
        s.update(&a.id, &serde_json::json!({ "icon": null }), 7).unwrap();
        assert!(s.load(&a.id).is_ok());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_folder_that_is_never_finished_goes_away() {
        let (s, home) = store("building");
        let inst = Instance::new("Paket", "1.21", 0);
        let building = s.begin(&inst).unwrap();
        std::fs::write(building.open_game_dir().unwrap().join("options.txt"), "x").unwrap();
        assert!(s.list().0.is_empty() && s.unfinished().is_empty(), "neither listed nor abandoned");
        drop(building);
        assert!(!s.dir(&inst.id).exists());

        let building = s.begin(&inst).unwrap();
        std::fs::write(building.open_game_dir().unwrap().join("options.txt"), "x").unwrap();
        building.finish(&inst).unwrap();
        assert_eq!(s.list().0.len(), 1);
        assert!(s.game_dir(&inst).join("options.txt").is_file() && !s.dir(&inst.id).join(UNFINISHED).exists());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn export_leaves_out_accounts_and_logs() {
        let (s, home) = store("private");
        let a = s.create("A", "1.21", 0).unwrap();
        let game = s.game_dir(&a);
        let stay = [
            "options.txt",
            "servers.dat",
            "saves/Welt/accounts.json",
            "mods/account-switcher.jar",
            "config/mod.toml",
            "config/ftbquests/quests/chapters/accounts.snbt",
            "kubejs/passwords.js",
            "screenshots/altstadt.png",
            "schematics/3x3_password_door.litematic",
            "backups/Welt.zip",
            "saves/Welt/instance.json",
            "config/config.json",
        ];
        let leave = [
            "logs/latest.log",
            "hs_err_pid4711.log",
            "hs_err_pid4711.mdmp",
            "java_pid4711.hprof",
            "output-client.log",
            "command_history.txt",
            "crash-reports/crash.txt",
            "usercache.json",
            "essential/microsoft_accounts.json",
            ".ias/accounts_v1.do_not_send_to_anyone",
            "config/ias.json",
            "config/IAS/x.json",
            "config/ReAuth.toml",
            "config/client/Accounts.json",
            "meteor-client/accounts.nbt",
            "wurst/alts.encrypted_json",
            "LiquidBounce/backups/auto.zip",
            ".sl_password",
            "launcher_msa_credentials.bin",
            "TlauncherProfiles.json",
            "webcache2/Cookies",
            "profilekeys/11111111-2222-3333-4444-555555555555.json",
            "bin/ab12/lwjgl.dll",
            // Other launchers
            "minecraftinstance.json",
            "instance.json",
            "instance.json.bak",
            "profile.json",
            "config.json",
        ];
        for f in stay.iter().chain(&leave) {
            std::fs::create_dir_all(game.join(f).parent().unwrap()).unwrap();
            std::fs::write(game.join(f), "x").unwrap();
        }
        let zip = home.join("a.zip");
        s.export(&a.id, &zip).unwrap();
        let archive = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        let mut got: Vec<String> = archive
            .file_names()
            .map(|n| n.unwrap().into_owned())
            .filter(|n| !n.ends_with('/'))
            .filter_map(|n| n.strip_prefix(".minecraft/").map(String::from))
            .collect();
        got.sort_unstable();
        let mut want = stay;
        want.sort_unstable();
        assert_eq!(got, want);
        // A copy on the same computer keeps everything.
        let (copy, _) = s.duplicate(&a.id, 1).unwrap();
        assert!(leave.iter().all(|f| s.game_dir(&copy).join(f).is_file()));
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// Folder of another launcher with a world, an empty folder and files that stay behind.
    fn foreign(home: &Path) -> PathBuf {
        let d = home.join("anderer");
        for (p, body) in
            [("options.txt", "o"), ("saves/Welt/level.dat", "welt"), ("launcher.json", "l"), ("sub/launcher.json", "s")]
        {
            std::fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
            std::fs::write(d.join(p), body).unwrap();
        }
        std::fs::create_dir_all(d.join("resourcepacks")).unwrap();
        d
    }

    /// Everything below a folder with content and date.
    fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut out = Vec::new();
        copy::walk(dir, &|_| false, &mut |rel, item| {
            let path = dir.join(rel);
            let body = if matches!(item, Item::File(_)) { std::fs::read(&path).unwrap() } else { Vec::new() };
            out.push((rel.to_path_buf(), body, std::fs::symlink_metadata(&path).unwrap().modified().unwrap()));
            Ok(())
        })
        .unwrap();
        out.sort();
        out
    }

    fn entries(dir: &Path) -> usize {
        std::fs::read_dir(dir).map(|rd| rd.count()).unwrap_or(0)
    }

    #[test]
    fn take_in_copies_everything_and_changes_nothing_there() {
        let (s, home) = store("takein");
        let from = foreign(&home);
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        // Opened for writing: Windows allows the change of a date only then.
        std::fs::File::options().write(true).open(from.join("options.txt")).unwrap().set_modified(old).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&home, from.join("saves/verknuepft")).unwrap();
        let leave = |rel: &Path| rel == Path::new("launcher.json");
        let before = snapshot(&from);

        let want = s.measure(&from, &leave, &mut |_| true).unwrap();
        assert_eq!((want.files, want.bytes), (3, 6));
        let mut seen = 0;
        let inst = Instance::new("Neu", "1.21", 5);
        let got = s
            .take_in(&inst, &from, &leave, &mut |bytes| {
                seen += bytes;
                true
            })
            .unwrap();
        assert_eq!((&got, seen), (&want, 6), "measured and copied are the same");
        #[cfg(unix)]
        assert_eq!(got.links, [Path::new("saves/verknuepft")], "not followed, but told");

        let game = s.game_dir(&s.load(&inst.id).unwrap());
        assert_eq!(std::fs::read_to_string(game.join("saves/Welt/level.dat")).unwrap(), "welt");
        assert_eq!(std::fs::read_to_string(game.join("sub/launcher.json")).unwrap(), "s", "only at the top");
        assert!(game.join("resourcepacks").is_dir() && !game.join("launcher.json").exists());
        assert_eq!(entries(&game.join("saves")), 1);
        assert_eq!(std::fs::metadata(game.join("options.txt")).unwrap().modified().unwrap(), old);
        assert!(!s.dir(&inst.id).join(UNFINISHED).exists());
        assert_eq!(snapshot(&from), before);

        // Duplicating and sharing tell about links as well.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&from, game.join("verknuepft")).unwrap();
            let (copy, copied) = s.duplicate(&inst.id, 6).unwrap();
            assert_eq!(copied.links, [Path::new(".minecraft/verknuepft")]);
            assert!(!s.game_dir(&copy).join("verknuepft").exists());
            assert_eq!(s.export(&inst.id, &home.join("a.zip")).unwrap(), [Path::new("verknuepft")]);
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn large_files_are_copied_in_pieces() {
        use std::io::Seek;
        let (s, home) = store("takein-large");
        let from = foreign(&home).join("resourcepacks");
        let size = 2 * copy::PIECE + 5;
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        let mut f = std::fs::File::create(from.join("welt.sqlite")).unwrap();
        f.write_all(b"anfang").unwrap();
        f.set_len(size).unwrap();
        f.seek(std::io::SeekFrom::End(-4)).unwrap();
        f.write_all(b"ende").unwrap();
        #[cfg(unix)]
        f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o640)).unwrap();
        f.set_modified(old).unwrap();
        drop(f);

        let inst = Instance::new("Groß", "1.21", 5);
        let mut steps = Vec::new();
        let step = &mut |bytes| {
            steps.push(bytes);
            true
        };
        s.take_in(&inst, &from, &|_| false, step).unwrap();
        let want: &[u64] = if cfg!(target_os = "macos") { &[size] } else { &[copy::PIECE, copy::PIECE, 5] };
        assert_eq!(steps, want);
        let copy = s.game_dir(&inst).join("welt.sqlite");
        assert!(std::fs::read(from.join("welt.sqlite")).unwrap() == std::fs::read(&copy).unwrap(), "same content");
        let meta = std::fs::metadata(&copy).unwrap();
        assert_eq!(meta.modified().unwrap(), old);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777, 0o640);

        // Stopped in the middle of the file: nothing stays.
        let other = Instance::new("Gestoppt", "1.21", 5);
        let mut n = 0;
        let step = &mut |_| {
            n += 1;
            false
        };
        assert!(matches!(s.take_in(&other, &from, &|_| false, step), Err(InstanceError::Cancelled)));
        assert!(n == 1 && !s.dir(&other.id).exists());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_link_uses_the_other_folder_and_copies_nothing() {
        let (s, home) = store("linkin");
        let from = foreign(&home);
        let before = snapshot(&from);
        let inst = Instance::new("Neu", "1.21", 5);
        s.link_in(&inst, &from).unwrap();
        let there = s.load(&inst.id).unwrap();
        assert_eq!((s.game_dir(&there), there.name.as_str()), (from.clone(), "Neu"));
        assert_eq!(entries(&s.dir(&inst.id).join(".minecraft")), 0);
        // A duplicate uses the same folder; nothing in there is copied.
        let (copy, copied) = s.duplicate(&inst.id, 6).unwrap();
        assert_eq!((s.game_dir(&copy), copied.files), (from.clone(), 0));
        s.delete(&copy.id, 7).unwrap();
        assert_eq!(s.open_game_dir(&there).unwrap(), from);

        // Renamed in the other launcher: told, instead of starting in a new empty folder.
        let renamed = home.join("umbenannt");
        std::fs::rename(&from, &renamed).unwrap();
        let e = s.open_game_dir(&there).unwrap_err();
        assert_eq!((e.code(), e.path()), ("INSTANCE_LINK_MISSING", Some(from.as_path())));
        let zip = home.join("weg.zip");
        assert_eq!(s.export(&inst.id, &zip).unwrap_err().code(), "INSTANCE_LINK_MISSING");
        assert!(!from.exists() && !zip.exists());
        std::fs::rename(&renamed, &from).unwrap();
        s.delete(&inst.id, 8).unwrap();
        assert_eq!(snapshot(&from), before);

        let missing = s.link_in(&Instance::new("Weg", "1.21", 5), &home.join("weg"));
        assert!(matches!(missing, Err(InstanceError::SourceMissing)));
        // A folder above the launcher's own data would contain itself.
        let above = s.link_in(&Instance::new("Oben", "1.21", 5), &home);
        assert!(matches!(above, Err(InstanceError::BadFolder { .. })));
        assert_eq!(entries(&home.join(".darkbot-launcher/instances")), 0);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_stopped_or_failed_copy_leaves_nothing() {
        let (s, home) = store("takein-fail");
        let from = foreign(&home);
        let before = snapshot(&from);
        let inst = Instance::new("Neu", "1.21", 5);
        let mut n = 0;
        let stop = s.take_in(&inst, &from, &|_| false, &mut |_| {
            n += 1;
            n < 3
        });
        assert!(matches!(stop, Err(InstanceError::Cancelled)) && n == 3);
        assert_eq!(snapshot(&from), before);
        assert!(matches!(s.measure(&from, &|_| false, &mut |_| false), Err(InstanceError::Cancelled)));

        let missing = s.take_in(&inst, &home.join("weg"), &|_| false, &mut |_| true);
        assert!(matches!(missing, Err(InstanceError::SourceMissing)));
        let mut bad = inst.clone();
        bad.game.minecraft = "../x".into();
        assert!(matches!(s.take_in(&bad, &from, &|_| false, &mut |_| true), Err(InstanceError::Invalid(_))));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path, m| std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
            for locked in ["saves/Welt", "saves/Welt/level.dat"].map(|p| from.join(p)) {
                mode(&locked, 0o000);
                // As root nothing is locked.
                if std::fs::File::open(&locked).and_then(|_| std::fs::read_dir(from.join("saves/Welt"))).is_err() {
                    let e = s.take_in(&inst, &from, &|_| false, &mut |_| true).unwrap_err();
                    assert_eq!((e.code(), e.path()), ("INSTANCE_COPY", locked.strip_prefix(&from).ok()), "{e}");
                }
                mode(&locked, 0o755);
            }
        }
        assert_eq!(entries(&home.join(".darkbot-launcher/instances")), 0);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn never_copied_into_itself() {
        let (s, home) = store("takein-self");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("privat.txt"), "o").unwrap();
        let root = home.join(".darkbot-launcher");
        let all = root.join("instances");
        // A profile that uses the home folder (there is no instance yet), and our own folders.
        for from in [&home, &root, &all] {
            let never = &mut |_: u64| -> bool { panic!("nothing is read") };
            let measured = s.measure(from, &|_| false, never);
            assert!(matches!(measured, Err(InstanceError::BadFolder { .. })), "{measured:?}");
            let e = s.take_in(&Instance::new("Neu", "1.21", 5), from, &|_| false, never).unwrap_err();
            assert_eq!((e.code(), e.path()), ("INSTANCE_BAD_FOLDER", Some(from.as_path())));
        }
        assert_eq!(entries(&all), 0);
        // The instances lie on another drive, reached through a link.
        #[cfg(unix)]
        {
            let drive = home.join("laufwerk");
            std::fs::create_dir_all(drive.join("instances")).unwrap();
            std::fs::remove_dir(&all).unwrap();
            std::os::unix::fs::symlink(drive.join("instances"), &all).unwrap();
            for from in [&home, &drive] {
                assert!(matches!(s.measure(from, &|_| false, &mut |_| true), Err(InstanceError::BadFolder { .. })));
                assert!(matches!(s.check_linked_dir(from), Err(InstanceError::BadFolder { .. })));
            }
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_own_unfinished_folders_are_found() {
        let (s, home) = store("unfinished");
        let done = s.create("Fertig", "1.21", 0).unwrap();
        let folder = |marker: bool| {
            let d = s.dir(&Uuid::new_v4());
            std::fs::create_dir_all(d.join(".minecraft/saves")).unwrap();
            if marker {
                std::fs::write(d.join(UNFINISHED), "").unwrap();
            }
            d
        };
        let half = folder(true);
        // Lost its instance.json in another way: may hold worlds, stays.
        let lost = folder(false);
        // Ended right between the last two steps: complete. The marker goes, so that these worlds
        // are safe even if the `instance.json` gets lost one day.
        let left = s.dir(&done.id).join(UNFINISHED);
        std::fs::write(&left, "").unwrap();
        assert_eq!(s.unfinished(), std::slice::from_ref(&half));
        assert!(lost.is_dir() && !left.exists());
        // Whether there is an `instance.json` cannot be told right now: nothing is concluded.
        #[cfg(unix)]
        {
            let unclear = folder(true);
            std::os::unix::fs::symlink(FILE, unclear.join(FILE)).unwrap();
            assert_eq!(s.unfinished(), std::slice::from_ref(&half));
            std::fs::remove_dir_all(&unclear).unwrap();
        }
        // A copy that is running (maybe in a second launcher) is not abandoned.
        let running = Instance::new("Läuft", "1.21", 0);
        let mut steps = 0;
        s.take_in(&running, &foreign(&home), &|_| false, &mut |_| {
            assert!(s.dir(&running.id).join(UNFINISHED).is_file());
            assert_eq!(s.unfinished(), std::slice::from_ref(&half));
            steps += 1;
            true
        })
        .unwrap();
        assert_eq!(steps, 4);
        // The marker does not wander into a copy.
        std::fs::write(&left, "").unwrap();
        let (copy, _) = s.duplicate(&done.id, 1).unwrap();
        assert!(!s.dir(&copy.id).join(UNFINISHED).exists());

        // Something cannot be deleted right now: the marker stays, so the next start tries again.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let saves = half.join(".minecraft/saves");
            let mode = |m| std::fs::set_permissions(&saves, std::fs::Permissions::from_mode(m)).unwrap();
            std::fs::write(saves.join("level.dat"), "x").unwrap();
            mode(0o500);
            // As root nothing is locked.
            if discard(&half).is_err() {
                assert_eq!(s.unfinished(), std::slice::from_ref(&half));
                mode(0o700);
                discard(&half).unwrap();
            }
        }
        #[cfg(not(unix))]
        discard(&half).unwrap();
        assert!(!half.exists() && s.unfinished().is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_damaged_zip_and_a_full_disk_are_told_apart() {
        use std::io::{ErrorKind, Write};
        let (s, home) = store("damaged-zip");
        let a = s.create("A", "1.21", 0).unwrap();
        let path = home.join("a.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zip.start_file(FILE, plain).unwrap();
        zip.write_all(a.to_json().unwrap().as_bytes()).unwrap();
        zip.start_file(".minecraft/saves/Welt/level.dat", plain).unwrap();
        zip.write_all(b"alles gut").unwrap();
        zip.finish().unwrap();
        assert_eq!(s.import(&path, 0).unwrap().name, "A");

        // One changed byte, as from a broken stick: the checksum tells.
        let mut bytes = std::fs::read(&path).unwrap();
        let at = bytes.windows(9).position(|w| w == b"alles gut").unwrap();
        bytes[at] = b'A';
        std::fs::write(&path, bytes).unwrap();
        let before = std::fs::read_dir(s.dirs.instances()).unwrap().count();
        assert!(matches!(s.import(&path, 0), Err(InstanceError::BadZip(_))));
        assert_eq!(std::fs::read_dir(s.dirs.instances()).unwrap().count(), before, "nothing is left");
        assert!(matches!(s.import(&home.join("weg.zip"), 0), Err(InstanceError::BadZip(_))));

        let rel = Path::new("saves/Welt/level.dat");
        assert_eq!(unpack_error(rel, &ErrorKind::StorageFull.into()).code(), "INSTANCE_NO_SPACE");
        assert_eq!(unpack_error(rel, &ErrorKind::UnexpectedEof.into()).code(), "INSTANCE_BAD_ZIP");
        assert_eq!(unpack_error(rel, &ErrorKind::PermissionDenied.into()).path(), Some(rel));
        assert_eq!(io(&ErrorKind::StorageFull.into()).code(), "INSTANCE_NO_SPACE");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_failed_export_leaves_nothing_behind() {
        let (s, home) = store("export-fails");
        let a = s.create("A", "1.21", 0).unwrap();
        let target = home.join("ziel");
        // A folder has the name already, so the finished zip cannot get it.
        std::fs::create_dir_all(target.join("a.zip/voll")).unwrap();
        assert!(s.export(&a.id, &target.join("a.zip")).is_err());
        let left: Vec<_> = std::fs::read_dir(&target).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["a.zip"]);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn malicious_import_is_refused_and_leaves_nothing() {
        use std::io::Write;
        let (s, home) = store("evil-import");
        let a = s.create("A", "1.21", 0).unwrap();
        let mut inst = s.load(&a.id).unwrap();
        inst.linked_game_dir = Some(if cfg!(windows) { "C:/Windows" } else { "/etc" }.into());
        let make = |entries: &[(&str, &str)]| {
            let p = home.join(format!("evil-{}.zip", entries.len()));
            let mut w = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            for (name, body) in entries {
                w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(body.as_bytes()).unwrap();
            }
            w.finish().unwrap();
            p
        };
        let json = inst.to_json().unwrap();
        let slip = make(&[("instance.json", &json), (".minecraft/../../escape.txt", "x")]);
        assert!(s.import(&slip, 0).is_err());
        assert!(!home.join(".darkbot-launcher/escape.txt").exists());
        // Modpacks and instances of other launchers, and something that is no zip at all.
        for file in [("manifest.json", "{}"), ("instance.json", r#"{"mcVersion":"1.21"}"#)] {
            assert!(matches!(s.import(&make(&[file]), 0), Err(InstanceError::BadZip(_))), "{file:?}");
        }
        std::fs::write(home.join("text.zip"), "kein Zip").unwrap();
        assert!(matches!(s.import(&home.join("text.zip"), 0), Err(InstanceError::BadZip(_))));
        // linked folder from the other computer is dropped
        let ok = make(&[("instance.json", &json), (".minecraft/options.txt", "o"), ("outside.txt", "ignored")]);
        let imported = s.import(&ok, 0).unwrap();
        assert_eq!(imported.linked_game_dir, None);
        assert!(s.game_dir(&imported).join("options.txt").is_file());
        assert_eq!(s.list().0.len(), 2, "failed imports left nothing behind");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_zip_from_another_system_loses_nothing() {
        use std::io::Write;
        let (s, home) = store("other-system");
        let a = s.create("A", "1.21", 0).unwrap();
        let path = home.join("a.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file(FILE, opts).unwrap();
        w.write_all(a.to_json().unwrap().as_bytes()).unwrap();
        // All of these are ordinary names on Linux.
        let names = ["Karte.txt", "karte.txt", "Haus?.nbt", "Haus-.nbt", "nul.json", "c:heim.dat", "ende."];
        for name in names {
            w.start_file(format!(".minecraft/config/{name}"), opts).unwrap();
            w.write_all(name.as_bytes()).unwrap();
        }
        w.finish().unwrap();

        let dir = s.game_dir(&s.import(&path, 0).unwrap()).join("config");
        let mut found: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| (std::fs::read_to_string(e.path()).unwrap(), e.file_name().into_string().unwrap()))
            .collect();
        found.sort();
        let mut contents = names.map(String::from);
        contents.sort();
        assert_eq!(found.iter().map(|(text, _)| text.clone()).collect::<Vec<_>>(), contents, "{found:?}");
        let stored = |name: &str| found.iter().find(|(text, _)| text == name).unwrap().1.as_str();
        assert_eq!(stored("Karte.txt"), "Karte.txt");
        assert_eq!(stored("karte.txt"), if cfg!(target_os = "linux") { "karte.txt" } else { "karte (2).txt" });
        if cfg!(windows) {
            assert_eq!(stored("Haus?.nbt"), "Haus-.nbt");
            assert_eq!(stored("Haus-.nbt"), "Haus- (2).nbt");
            assert_eq!(stored("nul.json"), "_nul.json");
        } else {
            assert_eq!(stored("Haus?.nbt"), "Haus?.nbt");
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn an_open_file_stops_deleting_and_nothing_is_lost() {
        use std::os::windows::fs::OpenOptionsExt;
        let (s, home) = store("delete-open");
        let a = s.create("A", "1.21", 0).unwrap();
        let file = s.game_dir(&a).join("options.txt");
        std::fs::write(&file, "o").unwrap();
        // As most programs open a file: nobody else may delete it.
        let open = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
        assert_eq!(s.delete(&a.id, 1).unwrap_err().code(), "DELETE_FAILED");
        assert!(file.is_file() && s.load(&a.id).is_ok());
        drop(open);
        let key = s.delete(&a.id, 1).unwrap();
        let back = s.restore(&key).unwrap();
        assert!(s.game_dir(&back).join("options.txt").is_file());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn linked_dir_must_be_a_real_own_folder() {
        let (s, home) = store("linkcheck");
        let a = s.create("A", "1.21", 0).unwrap();
        std::fs::create_dir_all(home.join("x")).unwrap();
        let code = |dir: &str| s.update(&a.id, &serde_json::json!({ "linkedGameDir": dir }), 30).unwrap_err().code();
        for bad in [
            if cfg!(windows) { "C:/" } else { "/" }.to_string(),
            home.join("x/../.darkbot-launcher").display().to_string(),
            home.join(".darkbot-launcher").display().to_string(),
            home.display().to_string(),
        ] {
            assert_eq!(code(&bad), "INSTANCE_BAD_FOLDER", "{bad}");
        }
        // Not there, or only from where the tests happen to run.
        for missing in [home.join("missing").to_str().unwrap(), "src"] {
            assert_eq!(code(missing), "INSTANCE_SOURCE_MISSING", "{missing}");
        }
        let ok = home.join("mc");
        std::fs::create_dir_all(&ok).unwrap();
        s.update(&a.id, &serde_json::json!({ "linkedGameDir": ok, "group": "  " }), 30).unwrap();
        assert_eq!(s.load(&a.id).unwrap().group, None, "empty group becomes none");
        // Drive unplugged: other changes still work.
        std::fs::remove_dir_all(&ok).unwrap();
        s.update(&a.id, &serde_json::json!({ "favorite": true }), 30).unwrap();
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn linked_game_dir_is_used_and_never_deleted() {
        let (s, home) = store("linked");
        let outside = home.join("my-minecraft");
        std::fs::create_dir_all(&outside).unwrap();
        let mut a = s.create("Linked", "1.20.1", 0).unwrap();
        a.linked_game_dir = Some(outside.clone());
        s.save(&a).unwrap();
        assert_eq!(s.game_dir(&s.load(&a.id).unwrap()), outside);
        s.delete(&a.id, 1).unwrap();
        assert!(outside.is_dir());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
