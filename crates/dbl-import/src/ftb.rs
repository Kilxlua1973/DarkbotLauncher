//! FTB App: `.ftba/instances/<folder>/instance.json`, the game files lie directly in the
//! instance folder.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::text::{number, read_json, text, unix_time};
use crate::version::from_version_id;
use crate::{scan_children, Found, Launcher, Read, Scan};

pub fn scan(root: &Path, scan: &mut Scan) {
    // The instances can be moved; current and older place of the settings.
    let moved = ["storage/settings.json", "bin/settings.json"].iter().find_map(|p| {
        let json: Value = read_json(&root.join(p))?;
        text(&json["instanceLocation"]).map(PathBuf::from).filter(|p| p.is_absolute())
    });
    match moved {
        Some(dir) => scan_children(&dir, Some(Launcher::Ftb), scan),
        // Without its settings this could be the `instances` folder of any other launcher.
        None if root.file_name().is_some_and(|n| n == ".ftba") => {
            scan_children(&root.join("instances"), Some(Launcher::Ftb), scan);
        }
        None => {}
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct File {
    name: Value,
    mc_version: Value,
    mod_loader: Value,
    memory: Value,
    category: Value,
    category_id: Value,
    total_play_time: Value,
    last_played: Value,
}

/// `None`: not a file of the FTB App.
pub fn read(dir: &Path) -> Option<Read> {
    let file: File = read_json(&dir.join("instance.json"))?;
    let minecraft = text(&file.mc_version)?;
    // Named like a version folder of the official launcher: `1.20.1-forge-47.2.0`.
    let id = text(&file.mod_loader).unwrap_or_else(|| minecraft.clone());
    let parsed = from_version_id(&id, Some(&minecraft));
    Some(Found::new(Launcher::Ftb, dir, text(&file.name), parsed, dir.to_path_buf()).map(|mut f| {
        // Played: milliseconds; last played: seconds.
        f.playtime_secs = number(&file.total_play_time).unwrap_or(0) / 1000;
        f.last_played_at = number(&file.last_played).and_then(unix_time);
        f.set_memory(None, number(&file.memory));
        f.set_group(
            text(&file.category_id).and_then(|id| category(dir, &id)).or_else(|| text(&file.category)).as_deref(),
        );
        // The window size there is only the launcher's default, not a choice for this instance.
        f.launcher_file = |name| {
            matches!(
                name,
                ".ftbapp"
                    | ".ftba"
                    | "version.json"
                    | "version_mods.json"
                    | "modifications.json"
                    | "folder.jpg"
                    | "art.png"
                    | "art.jpg"
                    | "natives"
            ) || name.starts_with("instance.json")
        };
        f
    }))
}

/// Name of a category from the list next to the instances: `[{"uuid": …, "name": …}]`.
fn category(dir: &Path, id: &str) -> Option<String> {
    let list: Vec<Value> = read_json(&dir.parent()?.join("categories.json"))?;
    list.iter().find(|c| text(&c["uuid"]).is_some_and(|u| u.eq_ignore_ascii_case(id))).and_then(|c| text(&c["name"]))
}
