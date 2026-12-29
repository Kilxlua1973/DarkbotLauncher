//! GDLauncher: the current one ("Carbon") and the old one ("gdlauncher_next").
//!
//! ```text
//! gdlauncher_carbon/runtime_path_override          other data folder (if moved)
//! gdlauncher_carbon/data/instances/<folder>/       instance.json, game files in instance/
//! gdlauncher_next/override.data                    old: other data folder (if moved)
//! gdlauncher_next/instances/<folder>/config.json   old: game files directly in the folder
//! ```

use std::path::{Path, PathBuf};

use dbl_core::instance::Loader;
use serde::Deserialize;
use serde_json::Value;

use crate::text::{iso_time, number, read_json, read_text, text, unix_time};
use crate::version::{loader, Parsed};
use crate::{moved_or, scan_children, Found, Launcher, Read, Scan};

pub fn scan(root: &Path, scan: &mut Scan) {
    let mut instances = |usual: PathBuf, setting: &str| {
        let moved = read_text(&root.join(setting)).map(|p| PathBuf::from(p.trim())).filter(|p| p.is_absolute());
        let data = moved_or(usual, moved, Launcher::GdLauncher, scan);
        scan_children(&data.join("instances"), Some(Launcher::GdLauncher), scan);
    };
    instances(root.join("data"), "runtime_path_override");
    if root.file_name().is_some_and(|n| n == "gdlauncher_next") {
        instances(root.to_path_buf(), "override.data");
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct File {
    name: Value,
    game_configuration: Value,
    last_played: Value,
    seconds_played: Value,
}

/// `None`: not a file of GDLauncher.
pub fn read(dir: &Path) -> Option<Read> {
    let file: File = read_json(&dir.join("instance.json"))?;
    let game = file.game_configuration;
    if !game.is_object() {
        return None;
    }
    let version = &game["version"];
    let parsed = text(&version["release"]).map(|minecraft| {
        let first = version["modloaders"].as_array().and_then(|l| l.first());
        let found = first.map_or(Ok(Loader::Vanilla), |l| {
            loader(&text(&l["type"]).unwrap_or_else(|| "?".into()), text(&l["version"]).as_deref(), &minecraft)
        });
        Parsed::new(&minecraft, found)
    });
    Some(Found::new(Launcher::GdLauncher, dir, text(&file.name), parsed, dir.join("instance")).map(|mut f| {
        f.playtime_secs = number(&file.seconds_played).unwrap_or(0);
        f.last_played_at = iso_time(&file.last_played);
        f.set_memory(number(&game["memory"]["min_mb"]), number(&game["memory"]["max_mb"]));
        // `standard:1920x1080` or `custom:1280x720`
        let size = text(&game["game_resolution"]);
        if let Some((w, h)) = size.as_deref().and_then(|s| s.rsplit(':').next()?.split_once('x')) {
            f.set_window(w.parse().ok(), h.parse().ok(), false);
        }
        f
    }))
}

/// `None`: not a file of the old GDLauncher (many programs have a `config.json`).
pub fn read_old(dir: &Path) -> Option<Read> {
    let file: Value = read_json(&dir.join("config.json"))?;
    let l = &file["loader"];
    let kind = text(&l["loaderType"])?;
    let parsed = text(&l["mcVersion"])
        .map(|minecraft| Parsed::new(&minecraft, loader(&kind, text(&l["loaderVersion"]).as_deref(), &minecraft)));
    // It has no name of its own: the folder is the name.
    Some(Found::new(Launcher::GdLauncher, dir, None, parsed, dir.to_path_buf()).map(|mut f| {
        // Counted in minutes.
        f.playtime_secs = number(&file["timePlayed"]).unwrap_or(0).saturating_mul(60);
        f.last_played_at = number(&file["lastPlayed"]).and_then(unix_time);
        f.set_memory(None, number(&file["javaMemory"]));
        f.set_window(number(&file["resolution"]["width"]), number(&file["resolution"]["height"]), false);
        f.launcher_file = |name| matches!(name, "config.json" | "manifest.json" | "installing.lock" | "natives");
        f
    }))
}
