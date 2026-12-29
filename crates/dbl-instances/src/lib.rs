//! `dbl-instances`: instances on disk.
//!
//! ```text
//! instances/<uuid>/instance.json   settings (format see dbl_core::instance)
//! instances/<uuid>/.minecraft/     game folder (saves, options.txt, mods …)
//! instances/<uuid>/natives/        native libraries, unpacked fresh at every start
//! ```
//!
//! Deleting never destroys anything at once: the folder is moved to `backups/deleted/`.
//! A linked external `.minecraft` folder is never touched.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::io::Write;
use std::path::{Path, PathBuf};

use dbl_core::instance::Instance;
use dbl_core::paths::DataDirs;
use dbl_core::CoreError;
use thiserror::Error;
use uuid::Uuid;

const FILE: &str = "instance.json";

#[derive(Debug, Error)]
pub enum InstanceError {
    #[error("Diese Instanz gibt es nicht (mehr).")]
    NotFound,
    #[error("{0}")]
    Invalid(#[from] CoreError),
    #[error("Instanz konnte nicht gespeichert werden: {0}")]
    Io(String),
}

impl InstanceError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "INSTANCE_NOT_FOUND",
            Self::Invalid(_) => "INSTANCE_INVALID",
            Self::Io(_) => "INSTANCE_IO",
        }
    }
}

fn io(e: &std::io::Error) -> InstanceError {
    InstanceError::Io(e.to_string())
}

pub type InstanceResult<T> = Result<T, InstanceError>;

/// An `instance.json` that could not be read (shown in the UI instead of hiding it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenInstance {
    pub dir: PathBuf,
    pub reason: String,
}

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

#[derive(Debug, Clone)]
pub struct InstanceStore {
    dirs: DataDirs,
}

impl InstanceStore {
    pub fn new(dirs: DataDirs) -> Self {
        Self { dirs }
    }

    pub fn dir(&self, id: &Uuid) -> PathBuf {
        self.dirs.instance_dir(id)
    }

    /// The game folder: a linked external `.minecraft` or the instance's own.
    pub fn game_dir(&self, inst: &Instance) -> PathBuf {
        inst.linked_game_dir.clone().unwrap_or_else(|| self.dir(&inst.id).join(".minecraft"))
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
        let inst = Instance::new(name.trim(), minecraft.trim(), now);
        inst.validate()?;
        std::fs::create_dir_all(self.dir(&inst.id).join(".minecraft")).map_err(|e| io(&e))?;
        self.save(&inst)?;
        Ok(inst)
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

    /// Moves the instance folder to `backups/deleted/<id>-<time>` (can be restored by hand).
    pub fn delete(&self, id: &Uuid, now: i64) -> InstanceResult<PathBuf> {
        let dir = self.dir(id);
        if !dir.join(FILE).is_file() {
            return Err(InstanceError::NotFound);
        }
        let trash = self.dirs.backups().join("deleted");
        std::fs::create_dir_all(&trash).map_err(|e| io(&e))?;
        let target = trash.join(format!("{id}-{now}"));
        std::fs::rename(&dir, &target).map_err(|e| io(&e))?;
        Ok(target)
    }

    /// Changes the given top-level fields (each replaced as a whole, e.g. all of `env`).
    /// Id, creation time, play time and pack origin stay as they are.
    pub fn update(&self, id: &Uuid, patch: &serde_json::Value) -> InstanceResult<Instance> {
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
        next.source = old.source;
        next.mods_dir = old.mods_dir;
        // Pre-/post-launch commands do not run yet; they are not accepted until they do.
        next.pre_launch = old.pre_launch;
        next.post_launch = old.post_launch;
        next.name = next.name.trim().to_string();
        next.group = next.group.map(|g| g.trim().to_string()).filter(|g| !g.is_empty());
        // Only a NEW link is checked: an existing one on an unplugged drive must not block
        // every other change.
        if let Some(dir) = next.linked_game_dir.as_ref().filter(|d| old.linked_game_dir.as_ref() != Some(*d)) {
            self.check_linked_dir(dir)?;
        }
        self.save(&next)?;
        Ok(next)
    }

    /// Copy with a new id and "(Kopie)" in the name; worlds and settings are copied,
    /// natives are not. A linked external folder stays linked (it is not copied).
    pub fn duplicate(&self, id: &Uuid, now: i64) -> InstanceResult<Instance> {
        let old = self.load(id)?;
        let mut copy = old.clone();
        copy.id = Uuid::new_v4();
        let name: String = format!("{} (Kopie)", old.name).chars().take(64).collect();
        copy.name = name;
        copy.created_at = now;
        copy.playtime_secs = 0;
        copy.last_played_at = None;
        copy.validate()?;
        let from = self.dir(&old.id);
        let to = self.dir(&copy.id);
        let result = copy_tree(&from, &to, &|rel| rel.starts_with("natives") || rel == Path::new(FILE))
            .and_then(|()| std::fs::create_dir_all(to.join(".minecraft")).map_err(|e| io(&e)))
            .and_then(|()| self.save(&copy));
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&to);
        }
        result.map(|()| copy)
    }

    /// A linked game folder must be a real folder of its own: not the root of a drive, not
    /// the launcher's data folder (or inside it), not the folder that contains it.
    fn check_linked_dir(&self, dir: &Path) -> InstanceResult<()> {
        let bad =
            |g: &str| InstanceError::Invalid(CoreError::Ungueltig { feld: "linkedGameDir", grund: g.to_string() });
        if dir.parent().is_none() || dir.components().count() < 2 {
            return Err(bad("nicht das ganze Laufwerk"));
        }
        if !dir.is_dir() {
            return Err(bad("Ordner gibt es nicht"));
        }
        // Real paths (no `..`, links or other spelling): not inside the data folder, and not
        // the data folder or any folder above it (e.g. the home folder).
        let real = std::fs::canonicalize(dir).map_err(|e| io(&e))?;
        let root = std::fs::canonicalize(&self.dirs.root).unwrap_or_else(|_| self.dirs.root.clone());
        if real.starts_with(&root) || root.starts_with(&real) {
            return Err(bad("nicht der Datenordner des Launchers oder ein Ordner darüber"));
        }
        Ok(())
    }

    /// Zip with `instance.json` (without anything personal, see [`strip_for_sharing`]) and
    /// the game folder under `.minecraft/` (without natives). The zip may not be saved inside
    /// the instance or game folder (it would pack itself).
    pub fn export(&self, id: &Uuid, dest: &Path) -> InstanceResult<()> {
        use std::io::Write as _;
        let mut inst = self.load(id)?;
        let game = self.game_dir(&inst);
        strip_for_sharing(&mut inst);
        let dest_dir = dest.parent().and_then(|p| std::fs::canonicalize(p).ok());
        let inside = |d: &Path| {
            [std::fs::canonicalize(&game).ok(), std::fs::canonicalize(self.dir(id)).ok()]
                .into_iter()
                .flatten()
                .any(|own| d.starts_with(own))
        };
        if dest_dir.as_deref().is_some_and(inside) {
            return Err(InstanceError::Invalid(CoreError::Ungueltig {
                feld: "export",
                grund: "nicht in den Ordner der Instanz speichern".into(),
            }));
        }
        let tmp = dest.with_extension("zip.tmp");
        let file = std::fs::File::create(&tmp).map_err(|e| io(&e))?;
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
        let opts = zip::write::SimpleFileOptions::default().large_file(true);
        let z = |e: zip::result::ZipError| InstanceError::Io(e.to_string());
        let run = (|| -> InstanceResult<()> {
            zip.start_file(FILE, opts).map_err(z)?;
            zip.write_all(inst.to_json()?.as_bytes()).map_err(|e| io(&e))?;
            let mut stack = vec![PathBuf::new()];
            while let Some(rel) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(game.join(&rel)) else { continue };
                for e in rd.flatten() {
                    let Ok(ft) = e.file_type() else { continue };
                    let r = rel.join(e.file_name());
                    let name = format!(".minecraft/{}", r.to_string_lossy().replace('\\', "/"));
                    if ft.is_dir() {
                        zip.add_directory(format!("{name}/"), opts).map_err(z)?;
                        stack.push(r);
                    } else if ft.is_file() {
                        zip.start_file(name, opts).map_err(z)?;
                        let mut f = std::fs::File::open(e.path()).map_err(|e| io(&e))?;
                        std::io::copy(&mut f, &mut zip).map_err(|e| io(&e))?;
                    }
                }
            }
            zip.finish().map_err(z)?.flush().map_err(|e| io(&e))
        })();
        match run {
            Ok(()) => std::fs::rename(&tmp, dest).map_err(|e| io(&e)),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(e)
            }
        }
    }

    /// Imports a zip made by [`export`](Self::export) as a NEW instance. Everything that
    /// points to the other computer or could run programs is dropped: linked folders, own
    /// Java path, account, environment variables, dangerous JVM arguments.
    pub fn import(&self, src: &Path, now: i64) -> InstanceResult<Instance> {
        let bad = |g: &str| InstanceError::Invalid(CoreError::Ungueltig { feld: "import", grund: g.to_string() });
        let z = |e: zip::result::ZipError| bad(&e.to_string());
        let file = std::fs::File::open(src).map_err(|e| io(&e))?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(z)?;
        if zip.len() > MAX_IMPORT_ENTRIES {
            return Err(bad("zu viele Dateien"));
        }
        let mut declared: u64 = 0;
        for i in 0..zip.len() {
            let e = zip.by_index_raw(i).map_err(z)?;
            if e.size() > e.compressed_size().saturating_mul(MAX_RATIO).saturating_add(1024 * 1024) {
                return Err(bad("verdächtig stark gepackt"));
            }
            declared = declared.saturating_add(e.size());
        }
        if declared > MAX_IMPORT_BYTES {
            return Err(bad("zu groß"));
        }
        let mut text = String::new();
        {
            let mut entry = zip.by_name(FILE).map_err(|_| bad("keine instance.json"))?;
            std::io::Read::read_to_string(&mut std::io::Read::take(&mut entry, 1024 * 1024), &mut text)
                .map_err(|e| io(&e))?;
        }
        let mut inst = Instance::from_json(&text)?;
        inst.id = Uuid::new_v4();
        inst.created_at = now;
        inst.playtime_secs = 0;
        inst.last_played_at = None;
        strip_for_sharing(&mut inst);
        inst.validate()?;

        let dir = self.dir(&inst.id);
        let game = dir.join(".minecraft");
        let result = (|| -> InstanceResult<()> {
            std::fs::create_dir_all(&game).map_err(|e| io(&e))?;
            let mut written: u64 = 0;
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i).map_err(z)?;
                let Some(path) = entry.enclosed_name() else { return Err(bad("unsicherer Pfad")) };
                let Ok(rel) = path.strip_prefix(".minecraft") else { continue };
                // Links in the archive are never created (could point anywhere).
                if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
                    continue;
                }
                let out = game.join(rel);
                if entry.is_dir() {
                    std::fs::create_dir_all(&out).map_err(|e| io(&e))?;
                    continue;
                }
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| io(&e))?;
                }
                let mut w = std::fs::File::create(&out).map_err(|e| io(&e))?;
                let left = MAX_IMPORT_BYTES - written;
                let n = std::io::copy(&mut std::io::Read::take(&mut entry, left + 1), &mut w).map_err(|e| io(&e))?;
                written += n;
                if written > MAX_IMPORT_BYTES {
                    return Err(bad("zu groß"));
                }
            }
            self.save(&inst)
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(inst)
    }

    /// After a game session: last played and play time.
    pub fn record_play(&self, id: &Uuid, started_at: i64, secs: u64) -> InstanceResult<Instance> {
        let mut inst = self.load(id)?;
        inst.last_played_at = Some(started_at);
        inst.playtime_secs = inst.playtime_secs.saturating_add(secs);
        self.save(&inst)?;
        Ok(inst)
    }
}

/// Copies files and folders (links are not followed); `skip` gets the relative path.
fn copy_tree(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool) -> InstanceResult<()> {
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        std::fs::create_dir_all(to.join(&rel)).map_err(|e| io(&e))?;
        let Ok(rd) = std::fs::read_dir(from.join(&rel)) else { continue };
        for e in rd.flatten() {
            let r = rel.join(e.file_name());
            if skip(&r) {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(r);
            } else if ft.is_file() {
                std::fs::copy(e.path(), to.join(&r)).map_err(|e| io(&e))?;
            }
        }
    }
    Ok(())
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
        assert!(s.game_dir(&a).is_dir());

        b.favorite = true;
        s.save(&b).unwrap();
        s.record_play(&b.id, 300, 60).unwrap();
        s.record_play(&b.id, 400, 30).unwrap();
        let (list, broken) = s.list();
        assert!(broken.is_empty());
        assert_eq!(list.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Creative", "Survival"]);
        assert_eq!((list[0].playtime_secs, list[0].last_played_at, list[0].favorite), (90, Some(400), true));

        let moved = s.delete(&a.id, 500).unwrap();
        assert!(moved.join("instance.json").is_file(), "kept in backups/deleted");
        assert!(matches!(s.load(&a.id), Err(InstanceError::NotFound)));
        assert_eq!(s.list().0.len(), 1);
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
    fn update_keeps_protected_fields() {
        let (s, home) = store("update");
        let a = s.create("A", "1.21", 10).unwrap();
        s.record_play(&a.id, 20, 100).unwrap();
        let patch = serde_json::json!({
            "name": " Neu ", "memory": {"minMb": 1024, "maxMb": 6144}, "jvmArgs": ["-XX:+UseG1GC"],
            "id": uuid::Uuid::new_v4(), "playtimeSecs": 0, "createdAt": 0,
            "quickPlay": {"kind": "server", "address": "play.x.net"}
        });
        let b = s.update(&a.id, &patch).unwrap();
        assert_eq!(
            (b.id, b.name.as_str(), b.memory.max_mb, b.playtime_secs, b.created_at),
            (a.id, "Neu", 6144, 100, 10)
        );
        assert!(s.update(&a.id, &serde_json::json!({"memory": {"minMb": 9000, "maxMb": 1024}})).is_err());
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

        let copy = s.duplicate(&a.id, 5).unwrap();
        assert_eq!(copy.name, "Survival (Kopie)");
        assert_eq!(std::fs::read_to_string(s.game_dir(&copy).join("saves/Welt/level.dat")).unwrap(), "welt");
        assert!(!s.natives_dir(&copy.id).exists());

        let zip = home.join("export.zip");
        // Not into its own folder (would pack itself).
        assert!(s.export(&a.id, &game.join("x.zip")).is_err());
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
    fn malicious_import_is_refused_and_leaves_nothing() {
        use std::io::Write;
        let (s, home) = store("evil-import");
        let a = s.create("A", "1.21", 0).unwrap();
        let mut inst = s.load(&a.id).unwrap();
        inst.linked_game_dir = Some("/etc".into());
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
        assert!(s.import(&make(&[(".minecraft/a", "x")]), 0).is_err(), "no instance.json");
        // linked folder from the other computer is dropped
        let ok = make(&[("instance.json", &json), (".minecraft/options.txt", "o"), ("outside.txt", "ignored")]);
        let imported = s.import(&ok, 0).unwrap();
        assert_eq!(imported.linked_game_dir, None);
        assert!(s.game_dir(&imported).join("options.txt").is_file());
        assert_eq!(s.list().0.len(), 2, "failed imports left nothing behind");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn linked_dir_must_be_a_real_own_folder() {
        let (s, home) = store("linkcheck");
        let a = s.create("A", "1.21", 0).unwrap();
        std::fs::create_dir_all(home.join("x")).unwrap();
        for bad in [
            "/".to_string(),
            home.join("x/../.darkbot-launcher").display().to_string(),
            home.join(".darkbot-launcher").display().to_string(),
            home.display().to_string(),
            home.join("missing").display().to_string(),
        ] {
            assert!(s.update(&a.id, &serde_json::json!({ "linkedGameDir": bad })).is_err(), "{bad}");
        }
        let ok = home.join("mc");
        std::fs::create_dir_all(&ok).unwrap();
        s.update(&a.id, &serde_json::json!({ "linkedGameDir": ok, "group": "  " })).unwrap();
        assert_eq!(s.load(&a.id).unwrap().group, None, "empty group becomes none");
        // Drive unplugged: other changes still work.
        std::fs::remove_dir_all(&ok).unwrap();
        s.update(&a.id, &serde_json::json!({ "favorite": true })).unwrap();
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
