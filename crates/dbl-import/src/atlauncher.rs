//! ATLauncher: `instances/<folder>/instance.json`, the game files lie directly in the instance
//! folder. The file is Mojang's version file with a part `launcher` added.

use std::path::Path;

use dbl_core::instance::Loader;
use serde::Deserialize;
use serde_json::Value;

use crate::text::{iso_time, number, read_json_with_mods, text, unix_time};
use crate::version::{loader, Parsed};
use crate::{Found, Launcher, Read};

#[derive(Deserialize, Default)]
#[serde(default)]
struct File {
    /// Minecraft version
    id: Value,
    launcher: Option<Part>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Part {
    name: Value,
    loader_version: Value,
    maximum_memory: Value,
    last_played: Value,
}

/// `None`: not a file of ATLauncher.
pub fn read(dir: &Path) -> Option<Read> {
    let file: File = read_json_with_mods(&dir.join("instance.json"))?;
    let part = file.launcher?;
    let parsed = text(&file.id).map(|minecraft| {
        let found = match text(&part.loader_version["type"]) {
            None => Ok(Loader::Vanilla),
            Some(kind) => loader(&kind, text(&part.loader_version["version"]).as_deref(), &minecraft),
        };
        Parsed::new(&minecraft, found)
    });
    Some(Found::new(Launcher::AtLauncher, dir, text(&part.name), parsed, dir.to_path_buf()).map(|mut f| {
        // Text; another importer has also seen a number.
        f.last_played_at = iso_time(&part.last_played).or_else(|| number(&part.last_played).and_then(unix_time));
        f.set_memory(None, number(&part.maximum_memory));
        f.launcher_file = |name| {
            matches!(name, "instance.png" | "bin" | "lib" | "natives" | ".atlauncher")
                || name.starts_with("instance.json")
        };
        f
    }))
}
