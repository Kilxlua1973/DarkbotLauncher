//! Prism Launcher, PolyMC and MultiMC: they share one format.
//!
//! ```text
//! prismlauncher.cfg                     where the instances are (InstanceDir)
//! instgroups.json                       groups (older: instances/instgroups.json)
//! instances/<folder>/instance.cfg       name, play time, memory …
//! instances/<folder>/mmc-pack.json      Minecraft version and mod loader
//! instances/<folder>/minecraft/         game folder (or .minecraft/)
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use dbl_core::instance::Loader;
use serde::Deserialize;
use serde_json::Value;

use crate::text::{number, parse_cfg, read_json, read_text, text, unix_time};
use crate::version::{loader, Parsed};
use crate::{folder_missing, scan_children, unreadable, Found, Hint, Launcher, Read, Scan};

const SETTINGS: [(&str, Launcher); 3] =
    [("prismlauncher.cfg", Launcher::Prism), ("polymc.cfg", Launcher::PolyMc), ("multimc.cfg", Launcher::MultiMc)];

/// Which of the three launchers this folder belongs to (its settings file tells).
pub fn launcher_of(root: &Path) -> Option<Launcher> {
    SETTINGS.iter().find(|(file, _)| root.join(file).is_file()).map(|(_, l)| *l)
}

pub fn scan(launcher: Launcher, root: &Path, scan: &mut Scan) {
    let cfg =
        SETTINGS.iter().find_map(|(file, _)| read_text(&root.join(file))).map(|t| parse_cfg(&t)).unwrap_or_default();
    let set = |key: &str| cfg.get(key).map(|v| v.trim()).filter(|v| !v.is_empty());
    // A relative folder is meant from the launcher's folder, a full path replaces it.
    let mut dirs: Vec<PathBuf> = vec![root.join(set("InstanceDir").unwrap_or("instances"))];
    let more: Vec<String> =
        set("AdditionalInstanceDirs").and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default();
    dirs.extend(more.iter().filter(|d| !d.trim().is_empty()).map(|d| root.join(d.trim())));
    let before = scan.found.len();
    for dir in dirs {
        if dir.is_dir() {
            scan_children(&dir, Some(launcher), scan);
        } else if dir != root.join("instances") {
            // E.g. on a drive that is not connected.
            scan.add(Err(folder_missing(launcher, &dir)));
        }
    }
    // Newer versions keep the groups of all folders here; the file in `instances/` is then a
    // leftover.
    if let Some(groups) = read_json::<Value>(&root.join("instgroups.json")) {
        for f in scan.found.iter_mut().skip(before) {
            let group = f.game_dir.parent().and_then(|dir| group_in(&groups, dir));
            f.set_group(group.as_deref());
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pack {
    components: Vec<Component>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Component {
    uid: Value,
    version: Value,
    cached_version: Value,
    disabled: Value,
}

pub fn read(launcher: Launcher, dir: &Path) -> Read {
    let Some(cfg) = read_text(&dir.join("instance.cfg")).map(|t| parse_cfg(&t)) else {
        return Err(unreadable(launcher, dir));
    };
    let pack_file = dir.join("mmc-pack.json");
    let versions = if pack_file.is_file() {
        let Some(pack) = read_json::<Pack>(&pack_file) else { return Err(unreadable(launcher, dir)) };
        from_components(&pack.components)
    } else {
        // Very old MultiMC instances keep the versions in instance.cfg.
        from_old_cfg(&cfg)
    };
    let second_loader = versions.as_ref().is_some_and(|(_, loaders)| loaders.len() > 1);
    let parsed = versions.map(|(minecraft, loaders)| {
        let found = loaders.first().map_or(Ok(Loader::Vanilla), |(name, v)| loader(name, v.as_deref(), &minecraft));
        Parsed::new(&minecraft, found)
    });
    // The launcher's own rule: `minecraft` counts unless only `.minecraft` is there.
    let (plain, dotted) = (dir.join("minecraft"), dir.join(".minecraft"));
    let game_dir = if dotted.is_dir() && !plain.is_dir() { dotted } else { plain };

    let mut f = Found::new(launcher, dir, cfg.get("name").cloned(), parsed, game_dir)?;
    let num = |key: &str| cfg.get(key).and_then(|v| number(&Value::from(v.as_str())));
    let on = |key: &str| cfg.get(key).is_some_and(|v| v.trim() == "true");
    f.playtime_secs = num("totalTimePlayed").unwrap_or(0);
    f.last_played_at = num("lastLaunchTime").and_then(unix_time);
    if on("OverrideMemory") {
        // The launcher starts the game with the larger one as maximum, whichever it is.
        f.set_memory(num("MinMemAlloc").min(num("MaxMemAlloc")), num("MinMemAlloc").max(num("MaxMemAlloc")));
    }
    if on("OverrideWindow") {
        f.set_window(num("MinecraftWinWidth"), num("MinecraftWinHeight"), false);
    }
    f.set_group(group_of(dir).as_deref());
    // Added jars and own versions of components change the game itself.
    if ["jarmods", "patches"].iter().any(|d| std::fs::read_dir(dir.join(d)).is_ok_and(|mut rd| rd.next().is_some())) {
        f.hints.push(Hint::GameModified);
    }
    if second_loader {
        f.hints.push(Hint::SecondLoader);
    }
    Ok(f)
}

/// Minecraft version and the mod loaders (name, version), the most important one first.
type Versions = (String, Vec<(&'static str, Option<String>)>);

fn from_components(components: &[Component]) -> Option<Versions> {
    let version = |c: &Component| text(&c.version).or_else(|| text(&c.cached_version));
    let active = || components.iter().filter(|c| c.disabled != Value::Bool(true));
    let uid = |c: &Component| text(&c.uid).unwrap_or_default();
    let minecraft = active().find(|c| uid(c) == "net.minecraft").and_then(version)?;
    let loaders = [
        "net.neoforged",
        "net.minecraftforge",
        "net.fabricmc.fabric-loader",
        "org.quiltmc.quilt-loader",
        // Last: it was also used together with Forge.
        "com.mumfrey.liteloader",
    ];
    let found = loaders.iter().filter_map(|l| active().find(|c| uid(c) == *l).map(|c| (*l, version(c))));
    Some((minecraft, found.collect()))
}

fn from_old_cfg(cfg: &BTreeMap<String, String>) -> Option<Versions> {
    let set = |key: &str| cfg.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let found = [("forge", "ForgeVersion"), ("liteloader", "LiteloaderVersion")];
    Some((
        set("IntendedVersion")?,
        found.into_iter().filter_map(|(name, key)| set(key).map(|v| (name, Some(v)))).collect(),
    ))
}

fn group_of(dir: &Path) -> Option<String> {
    group_in(&read_json(&dir.parent()?.join("instgroups.json"))?, dir)
}

/// `{"groups": {"Survival": {"instances": ["folder", …]}}}`
fn group_in(json: &Value, dir: &Path) -> Option<String> {
    let folder = dir.file_name()?.to_str()?;
    let has = |g: &Value| g["instances"].as_array().is_some_and(|l| l.iter().any(|i| i.as_str() == Some(folder)));
    json["groups"].as_object()?.iter().find(|(_, g)| has(g)).map(|(name, _)| name.clone())
}
