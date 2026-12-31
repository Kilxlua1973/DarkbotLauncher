//! A made-up home folder with every launcher in it, written the way they write their files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use dbl_core::instance::Loader;
use serde_json::json;

use super::*;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("dbl-import-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let p = self.0.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, content).unwrap();
        p
    }

    fn places(&self) -> Places {
        Places {
            home: self.0.clone(),
            data: Some(self.0.join("data")),
            local_data: Some(self.0.join("local")),
            config: Some(self.0.join("config")),
            documents: Some(self.0.join("Documents")),
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn by_name(scan: &Scan) -> BTreeMap<&str, &Found> {
    scan.found.iter().map(|f| (f.name.as_str(), f)).collect()
}

fn why(scan: &Scan) -> Vec<(Launcher, &str, Why)> {
    scan.problems.iter().map(|p| (p.launcher, p.name.as_str(), p.why)).collect()
}

/// All files with their content, to prove that nothing was changed.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                out.insert(e.path(), std::fs::read(e.path()).unwrap());
            }
        }
    }
    out
}

const PRISM: &str = "data/PrismLauncher/instances";

fn prism_instance(h: &Home, base: &str, cfg: &str, components: serde_json::Value) {
    h.write(&format!("{base}/instance.cfg"), cfg);
    h.write(&format!("{base}/mmc-pack.json"), json!({"components": components, "formatVersion": 1}).to_string());
    h.write(&format!("{base}/minecraft/options.txt"), "o");
}

#[test]
fn prism_polymc_and_multimc() {
    let h = Home::new("prism");
    h.write("data/PrismLauncher/prismlauncher.cfg", "[General]\nConfigVersion=1.2\nInstanceDir=instances\n");
    prism_instance(
        &h,
        &format!("{PRISM}/pack-1"),
        "[General]\nConfigVersion=1.2\nInstanceType=OneSix\nJavaPath=/usr/bin/java\nJvmArgs=-Dx=y\nMaxMemAlloc=8192\n\
         MinMemAlloc=1024\nMinecraftWinHeight=720\nMinecraftWinWidth=1280\nOverrideMemory=true\nOverrideWindow=true\n\
         PreLaunchCommand=rm -rf /\nlastLaunchTime=1704164645678\nname=\"B\\xf6ses Pack; v2\"\ntotalTimePlayed=5400\n",
        json!([
            {"uid": "org.lwjgl3", "version": "3.3.1", "dependencyOnly": true},
            {"uid": "net.minecraft", "version": "1.20.1", "important": true},
            {"uid": "net.fabricmc.intermediary", "version": "1.20.1"},
            {"uid": "net.fabricmc.fabric-loader", "version": "0.15.0"},
        ]),
    );
    h.write(&format!("{PRISM}/pack-1/minecraft/mods/a.jar"), "a");
    h.write(&format!("{PRISM}/pack-1/minecraft/mods/b.JAR"), "b");
    h.write(&format!("{PRISM}/pack-1/minecraft/mods/c.jar.disabled"), "c");
    h.write(
        &format!("{PRISM}/instgroups.json"),
        json!({"formatVersion": "1", "groups": {"Leer": {"instances": []}, "Technik": {"hidden": false, "instances": ["pack-1"]}}})
            .to_string(),
    );
    // Memory is written but not switched on; a disabled loader does not count.
    prism_instance(
        &h,
        &format!("{PRISM}/vanilla"),
        "[General]\nConfigVersion=1.3\nname=Vanilla\nMaxMemAlloc=8192\nMinecraftWinWidth=1280\nMinecraftWinHeight=720\n",
        json!([{"uid": "net.minecraft", "cachedVersion": "1.21.4"}, {"uid": "net.minecraftforge", "version": "54.0.0", "disabled": true}]),
    );
    h.write(&format!("{PRISM}/vanilla/jarmods/x.jar"), "x");
    // Broken ones are named, not hidden.
    prism_instance(&h, &format!("{PRISM}/ohne-version"), "name=Ohne Version\n", json!([]));
    prism_instance(&h, &format!("{PRISM}/kaputt"), "name=Kaputt\n", json!([]));
    h.write(&format!("{PRISM}/kaputt/mmc-pack.json"), "{");
    h.write(&format!("{PRISM}/nie-gestartet/instance.cfg"), "name=Nie gestartet\nIntendedVersion=1.7.10\n");
    // Not an instance: temporary folder of the launcher.
    h.write(&format!("{PRISM}/.LAUNCHER_TEMP/x"), "x");

    // MultiMC: old format, `.minecraft`, instances in another folder.
    // A backslash (Windows) would be written twice there.
    let moved = h.0.join("mmc").display().to_string().replace('\\', "\\\\");
    h.write("MultiMC/multimc.cfg", format!("InstanceDir={moved}\n"));
    h.write(
        "mmc/alt/instance.cfg",
        "InstanceType=OneSix\nIntendedVersion=1.7.10\nForgeVersion=10.13.4.1614\nname=Alt \\#1\n",
    );
    h.write("mmc/alt/.minecraft/options.txt", "o");
    // PolyMC: its folder is on a drive that is not there.
    let gone = if cfg!(windows) { "C:/gibt/es/nicht" } else { "/gibt/es/nicht" };
    h.write("data/PolyMC/polymc.cfg", format!("[General]\nConfigVersion=1.2\nInstanceDir={gone}\n"));

    let before = snapshot(&h.0);
    let s = scan_known(&h.places());
    assert_eq!(snapshot(&h.0), before, "nothing changed");

    let f = by_name(&s);
    assert_eq!(f.keys().copied().collect::<Vec<_>>(), ["Alt #1", "Böses Pack; v2", "Vanilla"]);
    let pack = f["Böses Pack; v2"];
    assert_eq!(pack.launcher, Launcher::Prism);
    assert_eq!(pack.game.minecraft, "1.20.1");
    assert_eq!(pack.game.loader, Loader::Fabric { version: "0.15.0".into() });
    assert_eq!(pack.group.as_deref(), Some("Technik"));
    assert_eq!((pack.playtime_secs, pack.last_played_at), (5400, Some(1_704_164_645)));
    assert_eq!(pack.memory, Some(Memory { min_mb: 1024, max_mb: 8192 }));
    assert_eq!(pack.resolution, Some(Resolution { width: 1280, height: 720, fullscreen: false }));
    assert_eq!(pack.mod_count(), 2);
    assert!(pack.hints.is_empty());

    let inst = pack.instance(7, Memory::default());
    inst.validate().unwrap();
    assert_eq!((inst.created_at, inst.memory.max_mb, inst.game.clone()), (7, 8192, pack.game.clone()));
    // Nothing that could run something.
    assert!(inst.jvm_args.is_empty() && inst.env.is_empty() && inst.pre_launch.is_none() && inst.account.is_none());
    assert_eq!(inst.java, dbl_core::instance::JavaChoice::Auto);

    let vanilla = f["Vanilla"];
    assert_eq!((vanilla.game.loader.clone(), vanilla.memory, vanilla.resolution), (Loader::Vanilla, None, None));
    assert_eq!(vanilla.hints, [Hint::GameModified]);
    assert_eq!(vanilla.instance(0, Memory { min_mb: 512, max_mb: 2048 }).memory.max_mb, 2048, "recommended");

    let old = f["Alt #1"];
    assert_eq!(
        (old.launcher, old.game.loader.clone()),
        (Launcher::MultiMc, Loader::Forge { version: "10.13.4.1614".into() })
    );
    assert!(old.game_dir.ends_with(".minecraft"));

    let mut problems = why(&s);
    problems.sort_by_key(|(launcher, name, _)| (*launcher, *name));
    assert_eq!(
        problems,
        [
            (Launcher::Prism, "Nie gestartet", Why::FolderMissing),
            (Launcher::Prism, "Ohne Version", Why::VersionUnknown),
            (Launcher::Prism, "kaputt", Why::Unreadable),
            (Launcher::PolyMc, gone, Why::FolderMissing),
        ]
    );
}

#[test]
fn curseforge() {
    let h = Home::new("curseforge");
    let base = "curseforge/minecraft/Instances";
    let file = |name: &str, version: &str, loader: serde_json::Value, more: serde_json::Value| {
        let mut j = json!({
            "name": name, "gameVersion": version, "baseModLoader": loader, "isUnlocked": true, "projectID": 1,
            "javaArgsOverride": "-javaagent:x", "lastPlayed": "0001-01-01T00:00:00",
            "installedAddons": [{"name": "Mod", "installedFile": {"fileName": "mod.jar"}}],
        });
        j.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        format!("\u{feff}{j}")
    };
    h.write(
        &format!("{base}/ATM 9/minecraftinstance.json"),
        file(
            "All the Mods 9",
            "1.20.1",
            json!({"name": "forge-47.2.0", "minecraftVersion": "1.20.1"}),
            json!({"isMemoryOverride": true, "allocatedMemory": 10240, "lastPlayed": "2024-01-02T03:04:05.678Z",
                "timePlayed": 614_945_106, "playedCount": 114}),
        ),
    );
    h.write(
        &format!("{base}/Fabric/minecraftinstance.json"),
        file(
            "Fabric",
            "1.21",
            json!({"name": "fabric-0.15.11-1.21"}),
            json!({"allocatedMemory": 4096, "isMemoryOverride": false}),
        ),
    );
    h.write(
        &format!("{base}/Neo/minecraftinstance.json"),
        file("Neo", "1.21.1", json!({"name": "neoforge-21.1.80"}), json!({})),
    );
    h.write(&format!("{base}/Vanilla/minecraftinstance.json"), file("Vanilla", "1.21", json!(null), json!({})));
    h.write(&format!("{base}/Defekt/minecraftinstance.json"), "{\"name\":");
    // Moved to another folder; the setting has no documented name.
    h.write(
        "neu/cf/minecraft/Instances/Umgezogen/minecraftinstance.json",
        file("Umgezogen", "1.12.2", json!(null), json!({})),
    );
    h.write(
        "data/CurseForge/settings.json",
        json!({"a": [1, "relativ"], "minecraft": {"dir": h.0.join("neu/cf")}, "other": "/gibt/es/nicht"}).to_string(),
    );

    let s = scan_known(&h.places());
    let f = by_name(&s);
    assert_eq!(f.keys().copied().collect::<Vec<_>>(), ["All the Mods 9", "Fabric", "Neo", "Umgezogen", "Vanilla"]);
    let atm = f["All the Mods 9"];
    assert_eq!(atm.game.loader, Loader::Forge { version: "47.2.0".into() });
    assert_eq!((atm.memory.map(|m| m.max_mb), atm.last_played_at), (Some(10240), Some(1_704_164_645)));
    assert_eq!((atm.playtime_secs, f["Neo"].playtime_secs), (614_945, 0), "milliseconds; missing in older files");
    assert_eq!(f["Fabric"].game.loader, Loader::Fabric { version: "0.15.11".into() });
    assert_eq!((f["Fabric"].memory, f["Fabric"].last_played_at), (None, None));
    assert_eq!(f["Neo"].game.loader, Loader::NeoForge { version: "21.1.80".into() });
    assert_eq!(f["Vanilla"].game.loader, Loader::Vanilla);
    for (path, out) in [
        ("minecraftinstance.json", true),
        ("profileImage/x.png", true),
        ("manifest.json", true),
        ("mods/manifest.json", false),
        ("saves/Welt/level.dat", false),
        ("options.txt", false),
    ] {
        assert_eq!(atm.leaves_out(Path::new(path)), out, "{path}");
    }
    assert_eq!(why(&s), [(Launcher::CurseForge, "Defekt", Why::Unreadable)]);
}

fn modrinth_db(path: &Path, sql: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    rusqlite::Connection::open(path).unwrap().execute_batch(sql).unwrap();
}

const OLD_TABLES: &str = "
    CREATE TABLE settings (id INTEGER NOT NULL CHECK (id = 0), custom_dir TEXT NULL);
    INSERT INTO settings VALUES (0, NULL);
    CREATE TABLE minecraft_users (uuid TEXT, access_token TEXT);
    CREATE TABLE profiles (path TEXT NOT NULL, name TEXT NOT NULL, game_version TEXT NOT NULL, mod_loader TEXT NOT NULL,
        mod_loader_version TEXT NULL, groups JSONB NOT NULL, last_played INTEGER NULL,
        submitted_time_played INTEGER NOT NULL DEFAULT 0, recent_time_played INTEGER NOT NULL DEFAULT 0,
        override_mc_memory_max INTEGER NULL, override_mc_force_fullscreen INTEGER NULL,
        override_mc_game_resolution_x INTEGER NULL, override_mc_game_resolution_y INTEGER NULL, PRIMARY KEY (path));
    INSERT INTO profiles VALUES ('Mein Pack', 'Mein Pack!', '1.20.1', 'quilt', '0.26.0', jsonb('[\"Technik\", \"B\"]'),
        1704164645, 100, 20, 6144, 1, 1920, 1080);
    INSERT INTO profiles VALUES ('v', 'Vanilla', '1.21', 'vanilla', NULL, jsonb('[]'), NULL, 0, 0, NULL, NULL, NULL, NULL);
    INSERT INTO profiles VALUES ('../../boese', 'Raus', '1.21', 'vanilla', NULL, jsonb('[]'), NULL, 0, 0, NULL, NULL, NULL, NULL);
    INSERT INTO profiles VALUES ('weg', 'Weg', '1.21', 'vanilla', NULL, jsonb('[]'), NULL, 0, 0, NULL, NULL, NULL, NULL);
    INSERT INTO profiles VALUES ('defekt', 'Defekt', '1.21', 'vanilla', NULL, '[\"x', NULL, 7, 0, NULL, NULL, NULL, NULL);";

const NEW_TABLES: &str = "
    CREATE TABLE settings (id INTEGER NOT NULL CHECK (id = 0), custom_dir TEXT NULL);
    CREATE TABLE instances (id TEXT NOT NULL, path TEXT NOT NULL, applied_content_set_id TEXT NULL, name TEXT NOT NULL,
        last_played INTEGER NULL, submitted_time_played INTEGER NOT NULL DEFAULT 0,
        recent_time_played INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (id));
    CREATE TABLE instance_groups (instance_id TEXT NOT NULL, group_name TEXT NOT NULL);
    CREATE TABLE instance_launch_overrides (instance_id TEXT NOT NULL, overrides JSONB NOT NULL);
    CREATE TABLE instance_content_sets (id TEXT NOT NULL, instance_id TEXT NOT NULL, game_version TEXT NOT NULL,
        loader TEXT NOT NULL, loader_version TEXT NULL, created INTEGER NOT NULL);
    INSERT INTO instances VALUES ('1', 'neo', 's2', 'Neo', 1704164645, 60, 1);
    INSERT INTO instances VALUES ('2', 'erst', NULL, 'Erstes Set', NULL, 0, 0);
    INSERT INTO instance_content_sets VALUES ('s1', '1', '1.20', 'forge', '46.0.14', 1);
    INSERT INTO instance_content_sets VALUES ('s2', '1', '1.21.1', 'neoforge', '21.1.80', 2);
    INSERT INTO instance_content_sets VALUES ('s4', '2', '1.21.4', 'fabric', '0.16.9', 9);
    INSERT INTO instance_content_sets VALUES ('s3', '2', '1.21', 'vanilla', NULL, 5);
    INSERT INTO instance_groups VALUES ('1', 'Z'), ('1', 'Abenteuer');
    INSERT INTO instance_launch_overrides VALUES ('1', jsonb('{\"memory\": {\"maximum\": 4096}, \"game_resolution\": [1280, 720]}'));
    INSERT INTO instance_launch_overrides VALUES ('2', x'ff00');";

#[test]
fn modrinth_app_before_june_2026() {
    let h = Home::new("modrinth-alt");
    let root = h.0.join("data/ModrinthApp");
    modrinth_db(&root.join("app.db"), OLD_TABLES);
    h.write("data/ModrinthApp/profiles/Mein Pack/options.txt", "o");
    h.write("data/ModrinthApp/profiles/v/options.txt", "o");
    h.write("data/ModrinthApp/profiles/defekt/options.txt", "o");
    h.write("data/boese/options.txt", "o");

    let before = snapshot(&h.0);
    let s = scan_known(&h.places());
    assert_eq!(snapshot(&h.0), before, "no lock file, no copy, nothing changed");

    let f = by_name(&s);
    assert_eq!(
        f.keys().copied().collect::<Vec<_>>(),
        ["Defekt", "Mein Pack!", "Vanilla"],
        "a path that leads outside is ignored"
    );
    assert_eq!((f["Defekt"].group.clone(), f["Defekt"].playtime_secs), (None, 7), "one broken field hides nothing");
    let pack = f["Mein Pack!"];
    assert_eq!(pack.game.loader, Loader::Quilt { version: "0.26.0".into() });
    assert_eq!(
        (pack.group.as_deref(), pack.playtime_secs, pack.last_played_at),
        (Some("Technik"), 120, Some(1_704_164_645))
    );
    assert_eq!(pack.memory.map(|m| m.max_mb), Some(6144));
    assert_eq!(pack.resolution, Some(Resolution { width: 1920, height: 1080, fullscreen: true }));
    assert_eq!((f["Vanilla"].memory, f["Vanilla"].resolution), (None, None));
    assert_eq!(why(&s), [(Launcher::Modrinth, "Weg", Why::FolderMissing)]);

    // Picked by hand: the folder of the app, all profiles, a single one.
    for (dir, n) in [(root.clone(), 3), (root.join("profiles"), 3), (root.join("profiles/v"), 1)] {
        assert_eq!(scan_folder(&dir).found.len(), n, "{}", dir.display());
    }
}

#[test]
fn modrinth_app_since_june_2026() {
    let h = Home::new("modrinth-neu");
    // Special characters in the path (it becomes part of an address for SQLite). Windows allows no `?`.
    let root = h.0.join(if cfg!(windows) { "data #1 100% ä" } else { "data #1 100% ä?" }).join("ModrinthApp");
    let moved = h.0.join("anderswo");
    modrinth_db(&root.join("app.db"), NEW_TABLES);
    modrinth_db(&root.join("app.db"), &format!("INSERT INTO settings VALUES (0, '{}')", moved.display()));
    std::fs::create_dir_all(moved.join("profiles/neo")).unwrap();
    std::fs::create_dir_all(moved.join("profiles/erst")).unwrap();
    let places = Places { data: root.parent().map(PathBuf::from), ..h.places() };

    let s = scan_known(&places);
    let f = by_name(&s);
    let neo = f["Neo"];
    assert_eq!(
        (neo.game.minecraft.as_str(), neo.game.loader.clone()),
        ("1.21.1", Loader::NeoForge { version: "21.1.80".into() })
    );
    assert_eq!(
        (neo.group.as_deref(), neo.playtime_secs, neo.memory.map(|m| m.max_mb)),
        (Some("Abenteuer"), 61, Some(4096))
    );
    assert_eq!(neo.resolution, Some(Resolution { width: 1280, height: 720, fullscreen: false }));
    assert_eq!(
        (f["Erstes Set"].game.minecraft.as_str(), f["Erstes Set"].game.loader.clone()),
        ("1.21", Loader::Vanilla)
    );
    assert!(s.problems.is_empty(), "{:?}", s.problems);

    // While the app is open, or if it ended without closing the file, its latest changes are in a
    // second one.
    let writer = rusqlite::Connection::open(root.join("app.db")).unwrap();
    writer.pragma_update(None, "journal_mode", "wal").unwrap();
    writer.execute_batch("UPDATE instances SET name = 'Neuer Name' WHERE id = '1'").unwrap();
    // As after a crash: the three files, and nobody has them open.
    let killed = h.0.join("abgestuerzt/ModrinthApp");
    std::fs::create_dir_all(&killed).unwrap();
    for file in ["app.db", "app.db-wal", "app.db-shm"] {
        std::fs::copy(root.join(file), killed.join(file)).unwrap();
    }
    for dir in [&root, &killed] {
        let before = snapshot(dir);
        let s = scan_folder(dir);
        assert!(s.problems.is_empty() && by_name(&s).contains_key("Neuer Name"), "{}: {s:?}", dir.display());
        // (Writer and reader are one process in this test and share the third file.)
        let same =
            |(p, v): (&PathBuf, &Vec<u8>)| before.get(p) == Some(v) || (dir == &root && p.ends_with("app.db-shm"));
        assert!(snapshot(dir).iter().all(same), "not a single byte changed");
    }
    // Without the third file the latest changes cannot be read: say so.
    std::fs::remove_file(killed.join("app.db-shm")).unwrap();
    let before = snapshot(&killed);
    let s = scan_folder(&killed);
    assert_eq!((why(&s), s.found.len()), (vec![(Launcher::Modrinth, "", Why::OpenOnce)], 2));
    assert!(snapshot(&killed) == before);
    drop(writer);
    let s = scan_known(&places);
    assert!(s.problems.is_empty() && by_name(&s).contains_key("Neuer Name"), "after closing the app");

    // The other folder is gone (drive not connected), or the file is no database.
    std::fs::remove_dir_all(&moved).unwrap();
    assert_eq!(why(&scan_known(&places)), [(Launcher::Modrinth, moved.to_str().unwrap(), Why::FolderMissing)]);
    std::fs::write(root.join("app.db"), "keine Datenbank, sondern irgendetwas anderes".repeat(50)).unwrap();
    assert_eq!(why(&scan_known(&places)), [(Launcher::Modrinth, "app.db", Why::Unreadable)]);
}

#[test]
fn atlauncher_gdlauncher_and_ftb() {
    let h = Home::new("rest");
    h.write(
        "data/ATLauncher/instances/SkyFactory/instance.json",
        json!({"id": "1.12.2", "mainClass": "x", "libraries": [], "launcher": {
            "name": "Sky Factory 4", "pack": "SkyFactory", "maximumMemory": 6000, "lastPlayed": "2024-01-02T03:04:05.123456Z",
            "javaPath": "/x", "preLaunchCommand": "x", "mods": [{"name": "a"}],
            "loaderVersion": {"version": "14.23.5.2860", "rawVersion": "1.12.2-14.23.5.2860", "type": "Forge"}}})
        .to_string(),
    );
    h.write(
        "data/ATLauncher/instances/Paper/instance.json",
        json!({"id": "1.21", "launcher": {"name": "Paper",
        "loaderVersion": {"version": "130", "type": "Paper"}}})
        .to_string(),
    );
    h.write("data/ATLauncher/instances/Kaputt/instance.json", "nichts");

    let gdl = |name: &str| {
        json!({"_version": "1", "name": name, "last_played": "2024-01-02T03:04:05Z", "seconds_played": 90,
        "game_configuration": {"version": {"release": "1.21.1", "modloaders": [{"type": "Neoforge", "version": "21.1.80"}]},
            "global_java_args": true, "extra_java_args": "-Dx", "memory": {"min_mb": 1024, "max_mb": 5120},
            "game_resolution": "custom:1600x900"}})
    .to_string()
    };
    h.write("data/gdlauncher_carbon/data/instances/Neo/instance.json", gdl("Neo"));
    h.write("data/gdlauncher_carbon/data/instances/Neo/instance/options.txt", "o");
    h.write(
        "config/gdlauncher_next/instances/Altes Pack/config.json",
        json!({"loader": {"loaderType": "forge",
        "loaderVersion": "1.16.5-36.2.39", "mcVersion": "1.16.5", "source": "curseforge"}, "timePlayed": 2,
        "lastPlayed": 1_704_164_645_678_u64, "javaMemory": 4096, "resolution": {"width": 854, "height": 480}})
        .to_string(),
    );

    let ftb = json!({"uuid": "x", "name": "FTB Skies", "mcVersion": "1.19.2", "modLoader": "1.19.2-forge-43.4.0",
        "memory": 6144, "width": 1920, "height": 1080, "totalPlayTime": 7_200_999, "lastPlayed": 1_704_164_645,
        "categoryId": "AB-1", "jvmArgs": "-x"});
    h.write("local/.ftba/instances/a/instance.json", ftb.to_string());
    h.write("local/.ftba/instances/categories.json", json!([{"uuid": "ab-1", "name": "Himmel"}]).to_string());
    h.write(
        "local/.ftba/instances/b/instance.json",
        json!({"uuid": "y", "name": "Pur", "mcVersion": "1.21",
        "modLoader": "1.21", "category": "Default"})
        .to_string(),
    );

    let s = scan_known(&h.places());
    let f = by_name(&s);
    assert_eq!(f.len(), 6, "{:?}", s.problems);
    let atl = f["Sky Factory 4"];
    assert_eq!(
        (atl.launcher, atl.game.loader.clone()),
        (Launcher::AtLauncher, Loader::Forge { version: "14.23.5.2860".into() })
    );
    assert_eq!((atl.memory.map(|m| m.max_mb), atl.last_played_at), (Some(6000), Some(1_704_164_645)));
    assert!(atl.leaves_out(Path::new("instance.json.bak")) && !atl.leaves_out(Path::new("config/x")));
    assert_eq!(
        (f["Paper"].game.loader.clone(), f["Paper"].hints.clone()),
        (Loader::Vanilla, vec![Hint::LoaderUnknown])
    );
    let neo = f["Neo"];
    assert_eq!(
        (neo.launcher, neo.playtime_secs, neo.memory),
        (Launcher::GdLauncher, 90, Some(Memory { min_mb: 1024, max_mb: 5120 }))
    );
    assert_eq!(neo.game.loader, Loader::NeoForge { version: "21.1.80".into() });
    assert_eq!(neo.resolution.map(|r| (r.width, r.height)), Some((1600, 900)));
    assert!(neo.game_dir.ends_with("Neo/instance"));
    let old = f["Altes Pack"];
    assert_eq!(
        (old.playtime_secs, old.last_played_at, old.memory.map(|m| m.max_mb)),
        (120, Some(1_704_164_645), Some(4096))
    );
    assert_eq!(old.game.loader, Loader::Forge { version: "36.2.39".into() });
    let skies = f["FTB Skies"];
    assert_eq!(
        (skies.launcher, skies.game.loader.clone()),
        (Launcher::Ftb, Loader::Forge { version: "43.4.0".into() })
    );
    assert_eq!(
        (skies.playtime_secs, skies.last_played_at, skies.group.as_deref()),
        (7200, Some(1_704_164_645), Some("Himmel"))
    );
    assert_eq!(skies.resolution, None);
    assert_eq!((f["Pur"].game.loader.clone(), f["Pur"].group.clone()), (Loader::Vanilla, None));
    assert_eq!(why(&s), [(Launcher::AtLauncher, "Kaputt", Why::Unreadable)]);

    // The data folders of both were moved.
    h.write("weg/instances/Umzug/instance.json", gdl("Umzug"));
    std::fs::create_dir_all(h.0.join("weg/instances/Umzug/instance")).unwrap();
    h.write("data/gdlauncher_carbon/runtime_path_override", format!("{}\n", h.0.join("weg").display()));
    let mut b = ftb.clone();
    b["name"] = "FTB Umzug".into();
    h.write("ftbneu/c/instance.json", b.to_string());
    h.write("local/.ftba/storage/settings.json", json!({"instanceLocation": h.0.join("ftbneu")}).to_string());
    let s = scan_known(&h.places());
    let f = by_name(&s);
    assert!(f.contains_key("Umzug") && !f.contains_key("Neo"));
    assert!(f.contains_key("FTB Umzug") && !f.contains_key("FTB Skies"));
}

#[test]
fn official_launcher() {
    let h = Home::new("offiziell");
    let mc = "data/.minecraft";
    let version =
        |id: &str, json: serde_json::Value| h.write(&format!("{mc}/versions/{id}/{id}.json"), json.to_string());
    version("1.20.1", json!({"id": "1.20.1", "type": "release", "downloads": {"client": {}}}));
    version("3D Shareware v1.34", json!({"id": "3D Shareware v1.34", "type": "snapshot", "downloads": {"client": {}}}));
    version("1.20.1-forge-47.2.0", json!({"inheritsFrom": "1.20.1", "type": "release"}));
    version("neoforge-20.4.80-beta", json!({"inheritsFrom": "1.20.4"}));
    version("Mein Eigenbau", json!({"inheritsFrom": "1.20.1-forge-47.2.0"}));
    version("kreis-a", json!({"inheritsFrom": "kreis-b"}));
    version("kreis-b", json!({"inheritsFrom": "kreis-a"}));
    h.write(
        &format!("{mc}/versions/version_manifest_v2.json"),
        json!({"latest": {"release": "26.4.1", "snapshot": "26.5-snapshot-1"}}).to_string(),
    );
    let own = h.0.join("eigener ordner");
    std::fs::create_dir_all(&own).unwrap();
    let used = "2024-01-02T03:04:05.678Z";
    h.write(
        &format!("{mc}/launcher_profiles.json"),
        json!({"profiles": {
            "a": {"name": "", "type": "latest-release", "lastVersionId": "latest-release", "lastUsed": used},
            "b": {"name": "", "type": "latest-snapshot", "lastVersionId": "latest-snapshot", "lastUsed": "1970-01-01T00:00:00.000Z"},
            "c": {"name": "Forge", "type": "custom", "lastVersionId": "1.20.1-forge-47.2.0", "lastUsed": used,
                "javaArgs": "-Xmx6G -XX:+UseG1GC", "resolution": {"width": 1024, "height": 768}, "gameDir": own},
            "d": {"name": "Neo", "type": "custom", "lastVersionId": "neoforge-20.4.80-beta", "lastUsed": used},
            "e": {"name": "Eigenbau", "type": "custom", "lastVersionId": "Mein Eigenbau", "lastUsed": used},
            "f": {"name": "Kreis", "type": "custom", "lastVersionId": "kreis-a", "lastUsed": used},
            "g": {"name": "Raus", "type": "custom", "lastVersionId": "../../../x", "lastUsed": used},
            "h": {"name": "Aprilscherz", "type": "custom", "lastVersionId": "3D Shareware v1.34", "lastUsed": used},
        }, "version": 3})
        .to_string(),
    );
    h.write(
        &format!("{mc}/launcher_profiles_microsoft_store.json"),
        json!({"profiles": {"z": {"name": "Aus dem Store", "type": "custom", "lastVersionId": "1.8.9", "lastUsed": used}}}).to_string(),
    );
    h.write(&format!("{mc}/launcher_accounts.json"), "geheim");

    let s = scan_known(&h.places());
    let f = by_name(&s);
    let versions: Vec<_> = f.iter().map(|(n, f)| (*n, f.game.minecraft.as_str(), f.game.loader.clone())).collect();
    assert_eq!(
        versions,
        [
            ("Aprilscherz", "3D Shareware v1.34", Loader::Vanilla),
            ("Aus dem Store", "1.8.9", Loader::Vanilla),
            ("Eigenbau", "1.20.1", Loader::Vanilla),
            ("Forge", "1.20.1", Loader::Forge { version: "47.2.0".into() }),
            ("Minecraft Launcher 26.4.1", "26.4.1", Loader::Vanilla),
            ("Neo", "1.20.4", Loader::NeoForge { version: "20.4.80-beta".into() }),
        ]
    );
    let forge = f["Forge"];
    assert_eq!((forge.game_dir.clone(), forge.memory.map(|m| m.max_mb)), (own, Some(6144)));
    assert_eq!(forge.resolution.map(|r| (r.width, r.height)), Some((1024, 768)));
    assert!(forge.hints.is_empty(), "has a folder of its own");
    assert_eq!(f["Neo"].hints, [Hint::SharedFolder]);
    assert_eq!(f["Eigenbau"].hints, [Hint::LoaderUnknown, Hint::SharedFolder]);
    // The launcher's accounts and the big shared folders stay where they are.
    for (path, out) in [
        ("launcher_accounts.json", true),
        ("launcher_msa_credentials.bin", true),
        ("TlauncherProfiles.json", true),
        ("assets/objects/aa/x", true),
        ("versions/1.20.1/1.20.1.jar", true),
        ("saves/Welt/level.dat", false),
        ("screenshots/x.png", false),
        ("servers.dat", false),
    ] {
        assert_eq!(f["Neo"].leaves_out(Path::new(path)), out, "{path}");
    }
    assert_eq!(
        why(&s),
        [(Launcher::Minecraft, "Kreis", Why::VersionUnknown), (Launcher::Minecraft, "Raus", Why::VersionUnknown)]
    );
}

#[test]
fn folder_picked_by_hand() {
    let h = Home::new("ordner");
    prism_instance(&h, "usb/Prism/instances/eins", "name=Eins\n", json!([{"uid": "net.minecraft", "version": "1.21"}]));
    prism_instance(&h, "usb/Prism/instances/zwei", "name=Zwei\n", json!([{"uid": "net.minecraft", "version": "1.21"}]));
    h.write("usb/Prism/multimc.cfg", "x=y\n");
    let usb = h.0.join("usb");
    let names = |dir: &Path| scan_folder(dir).found.iter().map(|f| (f.launcher, f.name.clone())).collect::<Vec<_>>();
    let both = vec![(Launcher::MultiMc, "Eins".to_string()), (Launcher::MultiMc, "Zwei".to_string())];
    assert_eq!(names(&usb.join("Prism")), both, "the launcher's folder: each instance once");
    assert_eq!(names(&usb.join("Prism/instances")).len(), 2);
    assert_eq!(names(&usb.join("Prism/instances/zwei")), [(Launcher::Prism, "Zwei".to_string())]);
    // One level too high, for a folder with .minecraft in it.
    h.write(
        "alt/.minecraft/launcher_profiles.json",
        json!({"profiles": {"a": {"name": "A", "lastVersionId": "1.21"}}}).to_string(),
    );
    assert_eq!(names(&h.0.join("alt")).len(), 1);
    assert_eq!(names(&h.0.join("alt/.minecraft")).len(), 1);
    // Any other program can have an `app.db`, too.
    h.write("usb/app.db", "etwas anderes");
    assert_eq!(names(&usb.join("Prism")), both);
    h.write("usb/Prism/app.db", "etwas anderes");
    let s = scan_folder(&usb.join("Prism"));
    assert_eq!((s.found.len(), why(&s)), (2, vec![(Launcher::Modrinth, "app.db", Why::Unreadable)]));
    // Nothing in it, not there at all, or our own instances (same file name, other content).
    h.write("eigene/instances/x/instance.json", Instance::new("Eigene", "1.21", 0).to_json().unwrap());
    h.write("eigene/instances/y/config.json", "{\"other\": 1}");
    for dir in ["eigene", "eigene/instances", "eigene/instances/x", "gibt/es/nicht"] {
        let s = scan_folder(&h.0.join(dir));
        assert!(s.found.is_empty() && s.problems.is_empty(), "{dir}: {s:?}");
    }
}

#[test]
fn names_groups_and_limits() {
    assert_eq!(tidy("  a\tb\n ", 64).as_deref(), Some("a b"));
    assert_eq!(tidy(&"ä".repeat(70), 64).map(|s| s.chars().count()), Some(64));
    assert_eq!(tidy(" \u{7} ", 64), None);
    for bad in ["", ".", "..", "a/b", "a\\b", "C:x", "a\0"] {
        assert_eq!(plain_name(bad), None, "{bad:?}");
    }
    assert_eq!(plain_name("Mein Pack (1)"), Some("Mein Pack (1)"));

    let h = Home::new("grenzen");
    let game = |mc: &str| Some(Parsed::new(mc, Ok(Loader::Vanilla)));
    let mut f = Found::new(Launcher::Prism, &h.0, Some(" ".into()), game("1.21"), h.0.clone()).unwrap();
    assert_eq!(f.name, h.0.file_name().unwrap().to_str().unwrap(), "without a name: the folder");
    for ((min, max), want) in [
        ((None, Some(6000)), Some((1500, 6000))),
        ((Some(8192), Some(4096)), Some((4096, 4096))),
        ((None, Some(1)), Some((512, 512))),
        ((None, Some(u64::MAX)), Some((16384, 65536))),
        ((Some(1024), None), None),
        ((None, Some(0)), None),
    ] {
        f.set_memory(min, max);
        assert_eq!(f.memory.map(|m| (m.min_mb, m.max_mb)), want, "{min:?} {max:?}");
        f.instance(0, Memory::default()).validate().unwrap();
    }
    f.set_window(Some(100), Some(720), false);
    assert_eq!(f.resolution, None);
    f.set_group(Some(&"g".repeat(40)));
    f.instance(0, Memory::default()).validate().unwrap();
    // A version that would lead outside never becomes an instance.
    let bad = Found::new(Launcher::Prism, &h.0, None, game("../../x"), h.0.clone()).unwrap_err();
    assert_eq!(bad.why, Why::VersionUnknown);
}

#[test]
fn moved_folders_and_newer_places() {
    let h = Home::new("umzug");
    // Prism: the groups are now in the launcher's folder; the old file is a leftover.
    let two = json!([{"uid": "net.minecraft", "version": "1.12.2"}, {"uid": "com.mumfrey.liteloader", "version": "1.12.2"},
        {"uid": "net.minecraftforge", "version": "14.23.5.2860"}]);
    prism_instance(&h, &format!("{PRISM}/a"), "name=A\nOverrideMemory=true\nMinMemAlloc=8192\nMaxMemAlloc=4096\n", two);
    let groups = |name: &str| json!({"groups": {name: {"instances": ["a"]}}}).to_string();
    h.write(&format!("{PRISM}/instgroups.json"), groups("Damals"));
    h.write("data/PrismLauncher/instgroups.json", groups("Heute"));
    // GDLauncher and FTB: the chosen folder is gone, the usual one still has instances.
    let gdl = json!({"name": "G", "game_configuration": {"version": {"release": "1.21"}}}).to_string();
    h.write("data/gdlauncher_carbon/data/instances/g/instance.json", gdl);
    std::fs::create_dir_all(h.0.join("data/gdlauncher_carbon/data/instances/g/instance")).unwrap();
    h.write("data/gdlauncher_carbon/runtime_path_override", h.0.join("weg").display().to_string());
    h.write("local/.ftba/instances/f/instance.json", json!({"name": "F", "mcVersion": "1.21"}).to_string());
    h.write("local/.ftba/storage/settings.json", json!({"instanceLocation": h.0.join("fort")}).to_string());
    // Old GDLauncher, moved; ATLauncher from a Linux package with one broken file.
    h.write("config/gdlauncher_next/override.data", h.0.join("neu").display().to_string());
    h.write(
        "neu/instances/Alt/config.json",
        json!({"loader": {"loaderType": "vanilla", "mcVersion": "1.16.5"}}).to_string(),
    );
    h.write("data/atlauncher/configs/ATLauncher.json", "{}");
    let atl = json!({"id": "1.21", "launcher": {"name": "T", "lastPlayed": 1_704_164_645_678_u64}}).to_string();
    h.write("data/atlauncher/instances/t/instance.json", atl);
    h.write("data/atlauncher/instances/k/instance.json", "{");

    let s = scan_known(&h.places());
    let f = by_name(&s);
    assert_eq!(f.keys().copied().collect::<Vec<_>>(), ["A", "Alt", "F", "G", "T"]);
    assert_eq!((f["A"].group.as_deref(), f["A"].hints.clone()), (Some("Heute"), vec![Hint::SecondLoader]));
    assert_eq!(f["A"].memory, Some(Memory { min_mb: 4096, max_mb: 8192 }));
    assert_eq!(f["T"].last_played_at, Some(1_704_164_645));
    let gone = |dir: &str| h.0.join(dir).display().to_string();
    let mut problems: Vec<_> = s.problems.iter().map(|p| (p.name.clone(), p.why)).collect();
    problems.sort_by(|a, b| a.0.cmp(&b.0));
    let mut want =
        [(gone("weg"), Why::FolderMissing), (gone("fort"), Why::FolderMissing), ("k".into(), Why::Unreadable)];
    want.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(problems, want);
    // Picked by hand it is told as well, and a portable Prism is found through its folder.
    assert_eq!(why(&scan_folder(&h.0.join("data/atlauncher"))), [(Launcher::AtLauncher, "k", Why::Unreadable)]);
    prism_instance(&h, "p/UserData/instances/x", "name=X\n", json!([{"uid": "net.minecraft", "version": "1.21"}]));
    h.write("p/UserData/prismlauncher.cfg", "");
    assert_eq!(scan_folder(&h.0.join("p")).found.len(), 1);
    // Profiles of the Modrinth App before it had a database.
    h.write("data/com.modrinth.theseus/profiles/x/profile.json", "{}");
    assert!(why(&scan_known(&h.places())).contains(&(Launcher::Modrinth, "", Why::OpenOnce)));
}

#[test]
fn official_launcher_in_two_editions_and_renamed_versions() {
    let h = Home::new("beide");
    let file = json!({"type": "release", "releaseTime": "T1", "downloads": {"client": {}}}).to_string();
    h.write(".minecraft/versions/MeinVanilla/MeinVanilla.json", file);
    h.write(
        ".minecraft/versions/version_manifest_v2.json",
        json!({"versions": [{"id": "1.7.10", "releaseTime": "T1"}]}).to_string(),
    );
    let profile = |used: &str, args: &str| json!({"name": "S", "type": "custom", "lastVersionId": "1.21", "lastUsed": used, "javaArgs": args, "gameDir": h.0});
    let old = json!({"a": profile("2020-01-02T03:04:05Z", "-Xmx2G"),
        "b": {"name": "Neu angelegt", "type": "custom", "lastVersionId": "MeinVanilla"},
        "c": {"name": "Kopie", "type": "custom", "lastVersionId": "1.8.9-forge1.8.9-11.15.1.2318-1.8.9 - Kopie"},
        "d": {"name": "", "type": "latest-release", "lastVersionId": "latest-release"}});
    h.write(".minecraft/launcher_profiles.json", json!({"profiles": old}).to_string());
    let store = json!({"profiles": {"x": profile("2026-01-02T03:04:05Z", "-Xmx8G")}}).to_string();
    h.write(".minecraft/launcher_profiles_microsoft_store.json", store);

    let s = scan_known(&h.places());
    let f = by_name(&s);
    assert!(s.problems.is_empty(), "the unused standard profile is left out: {:?}", s.problems);
    assert_eq!(f.keys().copied().collect::<Vec<_>>(), ["Kopie", "Neu angelegt", "S"]);
    assert_eq!((f["S"].memory.map(|m| m.max_mb), f["S"].hints.len()), (Some(8192), 0), "the current one, counted once");
    assert_eq!(f["Neu angelegt"].game.minecraft, "1.7.10", "a renamed folder");
    assert_eq!((f["Kopie"].game.minecraft.as_str(), f["Kopie"].hints[0]), ("1.8.9", Hint::LoaderUnknown));
}
