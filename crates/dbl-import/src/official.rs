//! The official launcher: one folder `.minecraft` with several profiles. A profile is a version
//! and mostly nothing else, so profiles often share the same worlds.
//!
//! ```text
//! .minecraft/launcher_profiles.json                    profiles (Microsoft Store: own file)
//! .minecraft/versions/<id>/<id>.json                   what a version is based on
//! .minecraft/versions/version_manifest_v2.json         which version is the latest
//! ```

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use dbl_core::instance::Loader;
use serde::Deserialize;
use serde_json::Value;

use crate::text::{iso_time, number, read_json, text};
use crate::version::{from_version_id, Parsed};
use crate::{plain_name, unreadable, Found, Hint, Launcher, Scan};

const PROFILES: [&str; 2] = ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"];

pub fn is_root(dir: &Path) -> bool {
    PROFILES.iter().any(|f| dir.join(f).is_file())
}

pub fn scan(root: &Path, scan: &mut Scan) {
    let mut profiles: Vec<Value> = Vec::new();
    for file in PROFILES.iter().map(|f| root.join(f)).filter(|f| f.is_file()) {
        match read_json::<Value>(&file) {
            Some(json) => profiles.extend(json["profiles"].as_object().into_iter().flat_map(|p| p.values().cloned())),
            None => scan.add(Err(unreadable(Launcher::Minecraft, root))),
        }
    }
    // The same profile can be in both files (old launcher and Microsoft Store); the one that was
    // used last is the current one.
    let used = |p: &Value| iso_time(&p["lastUsed"]);
    profiles.sort_by_key(|p| Reverse(used(p)));
    let mut seen = HashSet::new();
    profiles.retain(|p| seen.insert(["type", "name", "lastVersionId", "gameDir"].map(|key| p[key].to_string())));
    // "Latest release" and "Latest snapshot" are always there, even if nobody ever used them.
    if profiles.iter().any(|p| used(p).is_some()) {
        let standard = |p: &Value| matches!(p["type"].as_str(), Some("latest-release" | "latest-snapshot"));
        profiles.retain(|p| used(p).is_some() || !standard(p));
    }
    let dir_of = |p: &Value| text(&p["gameDir"]).map_or_else(|| root.to_path_buf(), |d| root.join(d));
    let dirs: Vec<PathBuf> = profiles.iter().map(dir_of).collect();
    for (profile, dir) in profiles.iter().zip(&dirs) {
        let parsed = version_of(root, profile);
        // Both standard profiles have no name. (Not only "Minecraft 1.21": so are new instances
        // called here, and the two would be taken for the same.)
        let unnamed = || Some(format!("Minecraft Launcher {}", parsed.as_ref()?.game.minecraft));
        let name = text(&profile["name"]).or_else(unnamed);
        let read = Found::new(Launcher::Minecraft, root, name, parsed, dir.clone()).map(|mut f| {
            f.last_played_at = iso_time(&profile["lastUsed"]);
            let args = text(&profile["javaArgs"]).unwrap_or_default();
            f.set_memory(heap(&args, "-Xms"), heap(&args, "-Xmx"));
            let size = &profile["resolution"];
            f.set_window(number(&size["width"]), number(&size["height"]), false);
            if dirs.iter().filter(|d| *d == dir).count() > 1 {
                f.hints.push(Hint::SharedFolder);
            }
            f.launcher_file = launcher_file;
            f
        });
        scan.add(read);
    }
}

/// Game files and accounts of the launcher itself; the game files are loaded again anyway.
fn launcher_file(name: &str) -> bool {
    matches!(
        name,
        "assets"
            | "libraries"
            | "versions"
            | "runtime"
            | "bin"
            | "natives"
            | "webcache"
            | "webcache2"
            | "clientid.txt"
            | "treatment_tags.json"
    ) || ["launcher_", "tlauncher"].iter().any(|w| name.starts_with(w))
}

/// `-Xmx4G` → 4096 (MB)
fn heap(args: &str, flag: &str) -> Option<u64> {
    let value = args.split_whitespace().filter_map(|a| a.strip_prefix(flag)).next_back()?.to_ascii_lowercase();
    let digits = value.trim_end_matches(|c: char| !c.is_ascii_digit());
    let n: u64 = digits.parse().ok()?;
    match &value[digits.len()..] {
        "g" => n.checked_mul(1024),
        "m" => Some(n),
        "k" => Some(n / 1024),
        "" => Some(n / 1024 / 1024),
        _ => None,
    }
}

fn version_of(root: &Path, profile: &Value) -> Option<Parsed> {
    let kind = text(&profile["type"]).unwrap_or_default();
    let id = text(&profile["lastVersionId"]).unwrap_or(kind);
    let latest = |which: &str| text(&all_versions(root)?["latest"][which]);
    match id.as_str() {
        "latest-release" => Some(Parsed::new(&latest("release")?, Ok(Loader::Vanilla))),
        "latest-snapshot" => Some(Parsed::new(&latest("snapshot")?, Ok(Loader::Vanilla))),
        id => installed_version(root, id),
    }
}

/// Mojang's list of all versions, as the launcher loaded it last.
fn all_versions(root: &Path) -> Option<Value> {
    read_json(&root.join("versions").join("version_manifest_v2.json"))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct VersionFile {
    inherits_from: Value,
    #[serde(rename = "type")]
    kind: Value,
    downloads: Value,
    release_time: Value,
}

/// Follows `inheritsFrom` to the Minecraft version below a mod loader.
fn installed_version(root: &Path, id: &str) -> Option<Parsed> {
    let read = |id: &str| -> Option<VersionFile> {
        let id = plain_name(id)?;
        read_json(&root.join("versions").join(id).join(format!("{id}.json")))
    };
    let mut base: Option<String> = None;
    // A chain of more than a few steps does not exist (but maybe a circle).
    for _ in 0..8 {
        let Some(file) = read(base.as_deref().unwrap_or(id)) else { break };
        match text(&file.inherits_from) {
            Some(parent) => base = Some(parent),
            None => {
                // Mojang's own file. The folder may have been renamed by hand; the release time
                // still tells which version it is.
                let original = text(&file.kind).is_some() && file.downloads["client"].is_object();
                if base.is_none() && original && from_version_id(id, None).is_none() {
                    let real = text(&file.release_time).and_then(|time| {
                        let list = all_versions(root)?;
                        let same = |v: &&Value| v["releaseTime"].as_str() == Some(time.as_str());
                        text(&list["versions"].as_array()?.iter().find(same)?["id"])
                    });
                    return Some(Parsed::new(real.as_deref().unwrap_or(id), Ok(Loader::Vanilla)));
                }
                break;
            }
        }
    }
    from_version_id(id, base.as_deref())
}
