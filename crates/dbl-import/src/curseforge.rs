//! CurseForge app: `minecraft/Instances/<folder>/minecraftinstance.json`, the game files lie
//! directly in the instance folder.

use std::path::Path;

use dbl_core::instance::Loader;
use serde::Deserialize;
use serde_json::Value;

use crate::text::{iso_time, number, read_json_with_mods, text};
use crate::version::{loader, Parsed, UnknownLoader};
use crate::{unreadable, Found, Launcher, Read};

/// Only what is needed: the file also describes every single mod and gets very large.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct File {
    name: Value,
    game_version: Value,
    base_mod_loader: Value,
    last_played: Value,
    time_played: Value,
    is_memory_override: Value,
    allocated_memory: Value,
}

pub fn read(dir: &Path) -> Read {
    let Some(file) = read_json_with_mods::<File>(&dir.join("minecraftinstance.json")) else {
        return Err(unreadable(Launcher::CurseForge, dir));
    };
    let parsed = text(&file.game_version).map(|minecraft| {
        // `forge-47.2.0`, `fabric-0.15.0-1.20.1`; nothing for vanilla.
        let found = match text(&file.base_mod_loader["name"]) {
            None => Ok(Loader::Vanilla),
            Some(name) => match name.split_once('-') {
                Some((kind, version)) => loader(kind, Some(version), &minecraft),
                None => Err(UnknownLoader),
            },
        };
        Parsed::new(&minecraft, found)
    });
    let mut f = Found::new(Launcher::CurseForge, dir, text(&file.name), parsed, dir.to_path_buf())?;
    f.last_played_at = iso_time(&file.last_played);
    // Milliseconds (missing in older files).
    f.playtime_secs = number(&file.time_played).unwrap_or(0) / 1000;
    if file.is_memory_override == Value::Bool(true) {
        f.set_memory(None, number(&file.allocated_memory));
    }
    f.launcher_file = |name| {
        matches!(name, "minecraftinstance.json" | "manifest.json" | "modlist.html" | ".curseclient")
            || name.starts_with("profileimage")
    };
    Ok(f)
}
