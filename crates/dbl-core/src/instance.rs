//! Instanzen. Jede Instanz liegt als `instance.json` in ihrem eigenen Ordner
//! (`instances/<id>/instance.json`). So bleibt sie lesbar, leicht zu exportieren und
//! funktioniert auch im portablen Modus.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::settings::LaunchBehavior;
use crate::{CoreError, CoreResult};

/// Aktuelle Version des Dateiformats. Wird bei Änderungen hochgezählt und migriert.
pub const INSTANCE_FORMAT: u32 = 1;

/// Grenzen für den RAM-Slider (MB).
pub const MIN_MEMORY_MB: u32 = 512;
pub const MAX_MEMORY_MB: u32 = 64 * 1024;
const MAX_NAME_LEN: usize = 64;

/// Was in älteren Dateien noch nicht steht und eingeschaltet ist.
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub format: u32,
    pub id: Uuid,
    pub name: String,
    /// Eingebautes Icon (`builtin:grass`) oder Dateiname im Instanzordner.
    pub icon: Option<String>,
    /// Ordner in der Instanzliste („Survival“, „Modpacks“ …).
    pub group: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub favorite: bool,

    pub game: GameVersion,
    #[serde(default)]
    pub java: JavaChoice,
    #[serde(default)]
    pub memory: Memory,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub pre_launch: Option<String>,
    pub post_launch: Option<String>,
    pub resolution: Option<Resolution>,

    /// Fester Account für diese Instanz (interne Konto-ID aus accounts.json). Leer = aktiver Account.
    pub account: Option<String>,
    /// Eigenes Hintergrundbild für diese Instanz.
    pub background: Option<String>,
    /// Externer `.minecraft`-Ordner, der verknüpft statt kopiert wird.
    pub linked_game_dir: Option<PathBuf>,
    /// Eigener Mod-Ordner statt `<spielordner>/mods`.
    pub mods_dir: Option<PathBuf>,
    /// Weicht vom globalen Verhalten beim Spielstart ab.
    pub launch_behavior: Option<LaunchBehavior>,
    /// Herkunft, wenn die Instanz aus einem Modpack stammt.
    pub source: Option<PackSource>,
    /// Direkt in eine Welt oder auf einen Server starten (Quick Play).
    #[serde(default)]
    pub quick_play: Option<QuickPlayTarget>,
    /// Das DarkBot-Menü im Spiel, wo es eines gibt (Fabric und Quilt, bestimmte Versionen).
    #[serde(default = "yes")]
    pub game_menu: bool,

    pub created_at: i64,
    pub last_played_at: Option<i64>,
    #[serde(default)]
    pub playtime_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameVersion {
    /// Minecraft-Version, z. B. `1.21.4` oder `24w14a`.
    pub minecraft: String,
    pub loader: Loader,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Loader {
    Vanilla,
    Fabric { version: String },
    LegacyFabric { version: String },
    Quilt { version: String },
    Forge { version: String },
    NeoForge { version: String },
    OptiFine { version: String },
    LiteLoader { version: String },
}

impl Loader {
    /// Version des Loaders (Vanilla hat keine).
    pub fn version(&self) -> Option<&str> {
        match self {
            Loader::Vanilla => None,
            Loader::Fabric { version }
            | Loader::LegacyFabric { version }
            | Loader::Quilt { version }
            | Loader::Forge { version }
            | Loader::NeoForge { version }
            | Loader::OptiFine { version }
            | Loader::LiteLoader { version } => Some(version),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum JavaChoice {
    /// Passende Version automatisch laden (zuerst Mojang, dann Adoptium/Zulu).
    #[default]
    Auto,
    Custom {
        path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub min_mb: u32,
    pub max_mb: u32,
}

impl Default for Memory {
    fn default() -> Self {
        Self { min_mb: 1024, max_mb: 4096 }
    }
}

impl Memory {
    /// „Empfohlen erkennen“: grobe, vorsichtige Empfehlung aus dem Gesamt-RAM und der
    /// Anzahl der Mods. Nie mehr als die Hälfte des Rechners, damit das System flüssig bleibt.
    pub fn recommended(total_system_mb: u64, mod_count: usize) -> Memory {
        let wanted: u64 = match mod_count {
            0 => 2048,
            1..=49 => 4096,
            50..=149 => 6144,
            _ => 8192,
        };
        let cap = (total_system_mb / 2).max(u64::from(MIN_MEMORY_MB));
        let max = wanted.min(cap).clamp(u64::from(MIN_MEMORY_MB), u64::from(MAX_MEMORY_MB));
        // In 256-MB-Schritten, wie der Slider. Sicher, weil max ≤ MAX_MEMORY_MB.
        let max = u32::try_from(max / 256 * 256).unwrap_or(MAX_MEMORY_MB);
        Memory { min_mb: MIN_MEMORY_MB.max(max / 4), max_mb: max }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub fullscreen: bool,
}

/// Ziel für Quick Play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum QuickPlayTarget {
    /// Ordnername der Welt in `saves/`.
    World {
        name: String,
    },
    /// `host`, `host:port` oder `[ipv6]:port`
    Server {
        address: String,
    },
    Realm {
        id: String,
    },
}

/// Höchstens so viele eigene JVM-Argumente, jedes höchstens so lang.
pub const MAX_JVM_ARGS: usize = 64;
const MAX_ARG_LEN: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackSource {
    /// `modrinth`, `curseforge`, `ftb`, `technic`, `atlauncher`, `shared` (geteilte Instanz)
    pub platform: String,
    pub project_id: String,
    pub version_id: String,
}

impl Instance {
    /// Neue Vanilla-Instanz mit sinnvollen Standardwerten.
    pub fn new(name: impl Into<String>, minecraft: impl Into<String>, now: i64) -> Self {
        Self {
            format: INSTANCE_FORMAT,
            id: Uuid::new_v4(),
            name: name.into(),
            icon: None,
            group: None,
            tags: Vec::new(),
            favorite: false,
            game: GameVersion { minecraft: minecraft.into(), loader: Loader::Vanilla },
            java: JavaChoice::Auto,
            memory: Memory::default(),
            jvm_args: Vec::new(),
            env: BTreeMap::new(),
            pre_launch: None,
            post_launch: None,
            resolution: None,
            account: None,
            background: None,
            linked_game_dir: None,
            mods_dir: None,
            launch_behavior: None,
            source: None,
            quick_play: None,
            game_menu: true,
            created_at: now,
            last_played_at: None,
            playtime_secs: 0,
        }
    }

    /// Prüft alles, was ein Nutzer eingeben kann. Wird vor jedem Speichern aufgerufen.
    pub fn validate(&self) -> CoreResult<()> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(CoreError::ungueltig("name", "darf nicht leer sein"));
        }
        if name.chars().count() > MAX_NAME_LEN {
            return Err(CoreError::ungueltig("name", format!("höchstens {MAX_NAME_LEN} Zeichen")));
        }
        if name.chars().any(char::is_control) {
            return Err(CoreError::ungueltig("name", "enthält Steuerzeichen"));
        }
        let mc = &self.game.minecraft;
        // Muss mit Buchstabe/Ziffer beginnen und darf kein „..“ enthalten: die Version wird
        // später Ordnername unter versions/, „.“ oder „..“ würden dort hinausführen.
        let starts_ok = mc.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
        if !starts_ok
            // Mojang's longest so far: `1.19_deep_dark_experimental_snapshot-1`
            || mc.len() > 64
            || mc.contains("..")
            || !mc.chars().all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c))
        {
            return Err(CoreError::ungueltig("minecraft", "unbekanntes Versionsformat"));
        }
        // Wird später ebenfalls Teil von Pfaden und Adressen.
        if let Some(v) = self.game.loader.version() {
            if !v.starts_with(|c: char| c.is_ascii_alphanumeric())
                || v.len() > 64
                || v.contains("..")
                || !v.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
            {
                return Err(CoreError::ungueltig("loader", "unbekanntes Versionsformat"));
            }
        }
        if let Some(icon) = &self.icon {
            let ok = match icon.strip_prefix("builtin:") {
                Some(name) => crate::paths::is_safe_id(name),
                None => crate::paths::is_safe_file_name(icon),
            };
            if !ok {
                return Err(CoreError::ungueltig("icon", "eingebautes Icon oder Dateiname im Instanzordner"));
            }
        }
        if let Some(bg) = &self.background {
            if !crate::paths::is_safe_file_name(bg) {
                return Err(CoreError::ungueltig("background", "nur ein Dateiname im Instanzordner"));
            }
        }
        let m = self.memory;
        if m.max_mb < MIN_MEMORY_MB || m.max_mb > MAX_MEMORY_MB {
            return Err(CoreError::ungueltig(
                "memory",
                format!("Maximum muss zwischen {MIN_MEMORY_MB} und {MAX_MEMORY_MB} MB liegen"),
            ));
        }
        if m.min_mb > m.max_mb {
            return Err(CoreError::ungueltig("memory", "Minimum ist größer als Maximum"));
        }
        if let Some(r) = self.resolution {
            if r.width < 320 || r.height < 240 || r.width > 16384 || r.height > 16384 {
                return Err(CoreError::ungueltig("resolution", "unrealistische Auflösung"));
            }
        }
        for (key, value) in &self.env {
            if key.is_empty() || key.len() > 128 || key.contains('=') || key.chars().any(char::is_control) {
                return Err(CoreError::ungueltig("env", format!("ungültiger Variablenname „{key}“")));
            }
            if value.len() > 4096 || value.contains('\0') {
                return Err(CoreError::ungueltig("env", format!("Wert von „{key}“ ist zu lang oder ungültig")));
            }
        }
        if self.env.len() > 64 {
            return Err(CoreError::ungueltig("env", "höchstens 64 Variablen"));
        }
        if self.jvm_args.len() > MAX_JVM_ARGS
            || self.jvm_args.iter().any(|a| a.is_empty() || a.len() > MAX_ARG_LEN || a.chars().any(char::is_control))
        {
            return Err(CoreError::ungueltig(
                "jvmArgs",
                format!("höchstens {MAX_JVM_ARGS} Argumente ohne Steuerzeichen"),
            ));
        }
        if let Some(dir) = &self.linked_game_dir {
            if !dir.is_absolute() {
                return Err(CoreError::ungueltig("linkedGameDir", "muss ein vollständiger Pfad sein"));
            }
        }
        if let Some(group) = &self.group {
            if group.chars().count() > 32 || group.chars().any(char::is_control) {
                return Err(CoreError::ungueltig("group", "höchstens 32 Zeichen"));
            }
        }
        if self.tags.len() > 16
            || self.tags.iter().any(|t| t.is_empty() || t.chars().count() > 24 || t.chars().any(char::is_control))
        {
            return Err(CoreError::ungueltig("tags", "höchstens 16 Tags mit je 24 Zeichen"));
        }
        if let Some(account) = &self.account {
            if account.is_empty()
                || account.len() > 64
                || !account.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return Err(CoreError::ungueltig("account", "ungültige Konto-ID"));
            }
        }
        if let Some(qp) = &self.quick_play {
            let (field, v, max) = match qp {
                QuickPlayTarget::World { name } => ("quickPlay.world", name, 128),
                QuickPlayTarget::Server { address } => ("quickPlay.server", address, 255),
                QuickPlayTarget::Realm { id } => ("quickPlay.realm", id, 64),
            };
            let bad_world = matches!(qp, QuickPlayTarget::World { .. })
                && (v.contains('/') || v.contains('\\') || v == "." || v == "..");
            let bad_server = matches!(qp, QuickPlayTarget::Server { .. })
                && !v.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]_".contains(c));
            // A leading "-" would read like an option of the game (e.g. a world called "--demo").
            if v.trim().is_empty()
                || v.starts_with('-')
                || v.chars().count() > max
                || v.chars().any(char::is_control)
                || bad_world
                || bad_server
            {
                return Err(CoreError::ungueltig(field, "ungültig"));
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> CoreResult<String> {
        serde_json::to_string_pretty(self).map_err(|e| CoreError::Format { was: "Instanz-JSON", grund: e.to_string() })
    }

    /// Liest `instance.json`. Neuere Formate als bekannt werden abgelehnt statt falsch gelesen.
    pub fn from_json(text: &str) -> CoreResult<Self> {
        let inst: Instance =
            serde_json::from_str(text).map_err(|e| CoreError::Format { was: "Instanz-JSON", grund: e.to_string() })?;
        if inst.format > INSTANCE_FORMAT {
            return Err(CoreError::Format {
                was: "Instanz-JSON",
                grund: format!(
                    "Format {} ist neuer als dieser Launcher ({INSTANCE_FORMAT}). Bitte Launcher aktualisieren.",
                    inst.format
                ),
            });
        }
        inst.validate()?;
        Ok(inst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neue_instanz_ist_gueltig_und_ueberlebt_json() {
        let mut i = Instance::new("Survival", "1.21.4", 1_700_000_000);
        i.game.loader = Loader::Fabric { version: "0.16.9".into() };
        i.env.insert("JAVA_TOOL_OPTIONS".into(), "-Dfoo=bar".into());
        i.validate().unwrap();
        let back = Instance::from_json(&i.to_json().unwrap()).unwrap();
        assert_eq!(back, i);
    }

    #[test]
    fn loader_json_ist_lesbar() {
        let json = serde_json::to_string(&Loader::NeoForge { version: "21.1.80".into() }).unwrap();
        assert_eq!(json, r#"{"kind":"neo-forge","version":"21.1.80"}"#);
    }

    #[test]
    fn eingaben_werden_geprueft() {
        let mut i = Instance::new("  ", "1.21.4", 0);
        assert!(i.validate().is_err());
        i.name = "x".repeat(65);
        assert!(i.validate().is_err());
        i.name = "Gut".into();
        i.memory = Memory { min_mb: 4096, max_mb: 2048 };
        assert!(i.validate().is_err());
        i.memory = Memory::default();
        i.game.minecraft = "../../evil".into();
        assert!(i.validate().is_err());
        for bad in [".", "..", "1..2", "-x", " 1.20"] {
            i.game.minecraft = bad.into();
            assert!(i.validate().is_err(), "{bad}");
        }
        i.game.minecraft = "1.20.1".into();
        for (version, ok) in [
            ("0.16.9", true),
            ("21.1.80-beta+1", true),
            ("HD_U_I6", true),
            ("", false),
            ("../../x", false),
            ("a/b", false),
            ("1..2", false),
            ("1 2", false),
        ] {
            i.game.loader = Loader::Forge { version: version.into() };
            assert_eq!(i.validate().is_ok(), ok, "{version}");
        }
        i.game.loader = Loader::Vanilla;
        i.icon = Some("/etc/passwd".into());
        assert!(i.validate().is_err());
        i.icon = Some("builtin:grass".into());
        i.validate().unwrap();
        i.background = Some("C:\\Users\\x.png".into());
        assert!(i.validate().is_err());
        i.background = Some("bg.png".into());
        i.validate().unwrap();
        i.env.insert("A=B".into(), "x".into());
        assert!(i.validate().is_err());
        i.env.clear();
        i.jvm_args = vec!["-XX:+UseG1GC".into()];
        i.validate().unwrap();
        i.jvm_args = vec!["bad\nline".into()];
        assert!(i.validate().is_err());
        i.jvm_args = vec!["-Dx=1".into(); MAX_JVM_ARGS + 1];
        assert!(i.validate().is_err());
        i.jvm_args.clear();
        i.linked_game_dir = Some("relative/.minecraft".into());
        assert!(i.validate().is_err());
        i.linked_game_dir = None;
        for (qp, ok) in [
            (QuickPlayTarget::World { name: "Meine Welt".into() }, true),
            (QuickPlayTarget::World { name: "../x".into() }, false),
            (QuickPlayTarget::Server { address: "[2001:db8::1]:25565".into() }, true),
            (QuickPlayTarget::Server { address: "a b".into() }, false),
            (QuickPlayTarget::Realm { id: "123".into() }, true),
            (QuickPlayTarget::World { name: "--demo".into() }, false),
        ] {
            i.quick_play = Some(qp.clone());
            assert_eq!(i.validate().is_ok(), ok, "{qp:?}");
        }
    }

    #[test]
    fn neueres_format_wird_abgelehnt() {
        let mut i = Instance::new("A", "1.21", 0);
        i.format = INSTANCE_FORMAT + 1;
        let err = Instance::from_json(&serde_json::to_string(&i).unwrap()).unwrap_err();
        assert!(err.to_string().contains("aktualisieren"));
    }

    #[test]
    fn ram_empfehlung_bleibt_vernuenftig() {
        assert_eq!(Memory::recommended(16 * 1024, 0).max_mb, 2048);
        assert_eq!(Memory::recommended(16 * 1024, 200).max_mb, 8192);
        // Kleiner Rechner: nie mehr als die Hälfte
        assert_eq!(Memory::recommended(4096, 200).max_mb, 2048);
        // Winziger Rechner: nie unter dem Minimum
        let m = Memory::recommended(512, 10);
        assert_eq!(m.max_mb, MIN_MEMORY_MB);
        assert!(m.min_mb <= m.max_mb);
    }
}
