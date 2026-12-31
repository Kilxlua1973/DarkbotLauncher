//! Aufbau des Datenordners `.darkbot-launcher/`.
//!
//! ```text
//! .darkbot-launcher/
//!   launcher.db        SQLite: Spielzeit, Hash-Verzeichnis, Cache (keine Zugangsdaten!)
//!   settings.json      Einstellungen
//!   accounts.json      Kontoliste (UUID, Name, Skin; Tokens nur in der Keychain)
//!   darkbot.json       DarkBot-Konto (Name, DarkBot-ID, Gerätekennung; Token nur in der Keychain)
//!   store/ab/abcd…     jede Datei (Mod, Library) genau einmal, abgelegt unter ihrem SHA1
//!   assets/            Mojang-Assets (indexes/, objects/), einmal für alle Instanzen
//!   versions/          Client-JARs und Versions-JSON
//!   libraries/         Java-Bibliotheken (Maven-Struktur), einmal für alle Instanzen
//!   java/              heruntergeladene Java-Laufzeiten
//!   instances/<id>/    je Instanz: instance.json + .minecraft (Mods als Hardlink aus store/)
//!   themes/ logs/ cache/ backups/
//! ```
//!
//! Hier wird nur gerechnet, nichts angelegt. Das Anlegen macht später das instances-Modul.

use std::path::{Path, PathBuf};

use crate::brand::DATA_DIR_NAME;
use crate::{CoreError, CoreResult};

/// Alle Pfade des Launchers, abgeleitet aus einem Basisordner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDirs {
    pub root: PathBuf,
}

impl DataDirs {
    /// Normalfall: `<home>/.darkbot-launcher`.
    pub fn in_home(home: &Path) -> Self {
        Self { root: home.join(DATA_DIR_NAME) }
    }

    /// Portabler Modus: Datenordner liegt neben der ausführbaren Datei.
    pub fn portable(exe_dir: &Path) -> Self {
        Self { root: exe_dir.join(DATA_DIR_NAME) }
    }

    /// Entscheidet zwischen portabel und Home. Portabel ist aktiv, wenn neben der
    /// ausführbaren Datei eine Datei `portable.txt` liegt (der Aufrufer prüft das).
    pub fn resolve(home: &Path, exe_dir: &Path, portable_marker_exists: bool) -> Self {
        if portable_marker_exists {
            Self::portable(exe_dir)
        } else {
            Self::in_home(home)
        }
    }

    pub fn database(&self) -> PathBuf {
        self.root.join("launcher.db")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    /// Kontoliste (nur Metadaten, Tokens liegen in der Keychain).
    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }
    /// Angemeldetes DarkBot-Konto (nur Metadaten, das Erneuerungstoken liegt in der Keychain).
    pub fn darkbot_file(&self) -> PathBuf {
        self.root.join("darkbot.json")
    }
    pub fn store(&self) -> PathBuf {
        self.root.join("store")
    }
    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    /// Java-Bibliotheken (Maven-Struktur), einmal für alle Instanzen.
    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn java(&self) -> PathBuf {
        self.root.join("java")
    }
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn themes(&self) -> PathBuf {
        self.root.join("themes")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }

    /// Ordner einer Instanz. Die ID ist eine UUID, damit kein Name den Pfad verlassen kann.
    pub fn instance_dir(&self, id: &uuid::Uuid) -> PathBuf {
        self.instances().join(id.to_string())
    }

    /// Ablageort einer Datei im gemeinsamen Speicher: `store/<erste 2 Zeichen>/<sha1>`.
    /// Der Hash wird streng geprüft (40 Hex-Zeichen), damit kein `../` hineinkommt.
    pub fn store_object(&self, sha1: &str) -> CoreResult<PathBuf> {
        let sha1 = normalize_sha1(sha1)?;
        Ok(self.store().join(&sha1[..2]).join(&sha1))
    }
}

/// Reiner Dateiname ohne Ordner, Laufwerk, URL oder Versteckt-Präfix, z. B. `bg.png`.
/// Für alles, was aus Themes oder Instanzen als Datei im eigenen Ordner gelesen wird:
/// so kann eine geteilte Datei nie `/etc/…`, `C:\…`, `../` oder `https://…` einbinden.
pub fn is_safe_file_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.starts_with('.')
        && !s.contains("..")
        && s.chars().all(|c| c.is_alphanumeric() || "._- ".contains(c))
}

/// Kennung aus Kleinbuchstaben, Ziffern und `-` (Theme-IDs u. ä.), höchstens 48 Zeichen.
pub fn is_safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 48 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Prüft einen SHA1-Hash und gibt ihn in Kleinbuchstaben zurück.
pub fn normalize_sha1(sha1: &str) -> CoreResult<String> {
    if sha1.len() == 40 && sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(sha1.to_ascii_lowercase())
    } else {
        Err(CoreError::ungueltig("sha1", "erwartet 40 Hex-Zeichen"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_und_portabel() {
        let home = Path::new("/home/max");
        let exe = Path::new("/opt/dbl");
        assert_eq!(DataDirs::resolve(home, exe, false).root, PathBuf::from("/home/max/.darkbot-launcher"));
        assert_eq!(DataDirs::resolve(home, exe, true).root, PathBuf::from("/opt/dbl/.darkbot-launcher"));
    }

    #[test]
    fn store_pfad_aus_sha1() {
        let d = DataDirs::in_home(Path::new("/h"));
        let p = d.store_object("A94A8FE5CCB19BA61C4C0873D391E987982FBBD3").unwrap();
        assert_eq!(p, PathBuf::from("/h/.darkbot-launcher/store/a9/a94a8fe5ccb19ba61c4c0873d391e987982fbbd3"));
    }

    #[test]
    fn store_lehnt_unsinnige_hashes_ab() {
        let d = DataDirs::in_home(Path::new("/h"));
        assert!(d.store_object("../../etc/passwd").is_err());
        assert!(d.store_object("abc").is_err());
        assert!(d.store_object(&"g".repeat(40)).is_err());
    }

    #[test]
    fn sichere_dateinamen() {
        assert!(is_safe_file_name("hintergrund.png") && is_safe_file_name("mein bild-2.gif"));
        for bad in
            ["", ".", "..", ".versteckt", "../x.png", "/etc/passwd", "C:\\x.png", "c:x", "https://x.y/a.png", "a/b.png"]
        {
            assert!(!is_safe_file_name(bad), "{bad}");
        }
        assert!(is_safe_id("darkbot") && !is_safe_id("Dark Bot") && !is_safe_id(""));
    }

    #[test]
    fn instanzordner_nutzt_uuid() {
        let d = DataDirs::in_home(Path::new("/h"));
        let id = uuid::Uuid::nil();
        assert!(d.instance_dir(&id).ends_with("instances/00000000-0000-0000-0000-000000000000"));
    }
}
