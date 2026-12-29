//! The usual folders of the other launchers.

use std::path::PathBuf;

use serde_json::Value;

use crate::text::read_json;
use crate::Launcher;

/// The folders of the user on this system.
#[derive(Debug, Clone, Default)]
pub struct Places {
    pub home: PathBuf,
    /// `%APPDATA%`, `~/Library/Application Support`, `~/.local/share`
    pub data: Option<PathBuf>,
    /// `%LOCALAPPDATA%`; elsewhere the same as `data`
    pub local_data: Option<PathBuf>,
    /// `~/.config`; elsewhere the same as `data`
    pub config: Option<PathBuf>,
    pub documents: Option<PathBuf>,
}

impl Places {
    /// All folders that could belong to a launcher; most of them do not exist.
    pub(crate) fn roots(&self) -> Vec<(Launcher, PathBuf)> {
        use Launcher::*;
        let mut out = Vec::new();
        let mut add = |launcher, base: Option<&PathBuf>, names: &[&str]| {
            if let Some(base) = base {
                out.extend(names.iter().map(|n| (launcher, base.join(n))));
            }
        };
        let home = Some(&self.home);
        let data = self.data.as_ref();
        let config = self.config.as_ref();
        let local = self.local_data.as_ref();
        let documents = self.documents.as_ref();

        // Windows, macOS, then Linux (also as Flatpak and Snap).
        add(Minecraft, data, &[".minecraft", "minecraft"]);
        add(Minecraft, home, &[".minecraft", ".var/app/com.mojang.Minecraft/.minecraft"]);
        add(Minecraft, home, &["snap/minecraft-launcher/current/.minecraft"]);

        add(Prism, data, &["PrismLauncher"]);
        add(Prism, home, &[".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"]);
        add(Prism, home, &["snap/prismlauncher/common", "scoop/persist/prismlauncher"]);
        add(PolyMc, data, &["PolyMC"]);
        add(PolyMc, home, &[".var/app/org.polymc.PolyMC/data/PolyMC"]);
        // MultiMC has no installer: people unpack it where they like.
        add(MultiMc, data, &["multimc", "MultiMC"]);
        add(MultiMc, local, &["MultiMC", "Programs/MultiMC"]);
        add(MultiMc, home, &["MultiMC", "Desktop/MultiMC", "Downloads/MultiMC", "Applications/MultiMC.app/Data"]);
        add(MultiMc, documents, &["MultiMC"]);

        add(CurseForge, home, &["curseforge/minecraft"]);
        add(CurseForge, documents, &["curseforge/minecraft"]);

        add(Modrinth, data, &["ModrinthApp"]);
        add(Modrinth, home, &[".var/app/com.modrinth.ModrinthApp/data/ModrinthApp"]);

        add(AtLauncher, data, &["ATLauncher", "atlauncher", ".atlauncher"]);
        add(AtLauncher, home, &[".atlauncher", "ATLauncher", "Desktop/ATLauncher", "Downloads/ATLauncher"]);
        add(AtLauncher, documents, &["ATLauncher"]);

        add(GdLauncher, data, &["gdlauncher_carbon", "gdlauncher_next"]);
        add(GdLauncher, config, &["gdlauncher_next"]);

        add(Ftb, local, &[".ftba"]);
        add(Ftb, data, &[".ftba"]);
        add(Ftb, home, &[".ftba"]);

        if cfg!(windows) {
            out.extend([r"C:\MultiMC", r"C:\Program Files\MultiMC"].map(|p| (MultiMc, p.into())));
            out.push((AtLauncher, r"C:\ATLauncher".into()));
        }
        if cfg!(target_os = "macos") {
            out.push((MultiMc, "/Applications/MultiMC.app/Data".into()));
        }
        // The Modrinth App before it had a database. Today's app has taken these instances over.
        if !out.iter().any(|(launcher, root)| *launcher == Modrinth && root.join("app.db").is_file()) {
            out.extend([data, config].into_iter().flatten().map(|b| (Modrinth, b.join("com.modrinth.theseus"))));
        }
        // CurseForge can keep its instances elsewhere; its settings name the folder.
        for base in [data, local, config].into_iter().flatten() {
            if let Some(json) = read_json::<Value>(&base.join("CurseForge").join("settings.json")) {
                let mut dirs = Vec::new();
                curseforge_dirs(&json, &mut dirs);
                out.extend(dirs.into_iter().map(|d| (CurseForge, d)));
            }
        }
        out
    }
}

/// The name of the setting is not documented: every full path in the file counts if there is a
/// folder `Instances` in it.
fn curseforge_dirs(json: &Value, out: &mut Vec<PathBuf>) {
    match json {
        Value::String(s) => {
            let dir = PathBuf::from(s.trim());
            if dir.is_absolute() {
                let nested = dir.join("minecraft");
                let parent = dir.parent().map(PathBuf::from).unwrap_or_default();
                out.extend([dir, nested, parent].into_iter().filter(|d| d.join("Instances").is_dir()));
            }
        }
        Value::Array(list) => list.iter().for_each(|v| curseforge_dirs(v, out)),
        Value::Object(map) => map.values().for_each(|v| curseforge_dirs(v, out)),
        _ => {}
    }
}
