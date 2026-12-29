//! Name, IDs und Markenfarben. Eine einzige Quelle, damit Fenstertitel, Tray, Installer,
//! Über-Seite und Discord Rich Presence überall gleich heißen.

/// Anzeigename, überall einheitlich.
pub const APP_NAME: &str = "Darkbot Launcher";
/// App-ID (Tauri `identifier`, Keychain-Dienstname, Desktop-Datei).
pub const APP_ID: &str = "de.darkbot.launcher";
/// Name des Datenordners im Home-Verzeichnis (bzw. neben der .exe im portablen Modus).
pub const DATA_DIR_NAME: &str = ".darkbot-launcher";
/// Version aus Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Kontakt für den User-Agent. Modrinth verlangt, dass ein Launcher sich eindeutig ausweist
/// und erreichbar ist, falls er Probleme macht. Beim Bauen setzbar über `DBL_CONTACT`
/// Standard ist die Webseite dark-bot.eu.
pub const CONTACT: &str = match option_env!("DBL_CONTACT") {
    Some(c) => c,
    None => "dark-bot.eu",
};

/// Rechtlicher Hinweis für die Über-Seite.
pub const LEGAL_NOTICE_DE: &str =
    "Kein offizielles Minecraft-Produkt. Nicht von Mojang oder Microsoft genehmigt oder mit ihnen verbunden.";

/// Markenfarben (#RRGGBB).
pub mod colors {
    pub const VIOLETT: &str = "#7C3AED";
    pub const LICHT: &str = "#A78BFA";
    pub const DUNKELVIOLETT: &str = "#5B21B6";
    pub const AKZENT: &str = "#22D3EE";
    pub const HINTERGRUND: &str = "#130F20";
    pub const FAST_SCHWARZ: &str = "#0A0812";
}

/// User-Agent für die Anmeldung bei Microsoft, Xbox und Minecraft: `DarkbotLauncher/<version>`.
pub fn user_agent_login() -> String {
    format!("DarkbotLauncher/{VERSION}")
}

/// User-Agent für alle übrigen API-Anfragen: `DarkbotLauncher/<version> (<kontakt>)`.
pub fn user_agent() -> String {
    user_agent_with(VERSION, CONTACT)
}

/// Wie [`user_agent`], aber mit frei wählbarer Version und Kontakt (für Tests).
pub fn user_agent_with(version: &str, contact: &str) -> String {
    format!("DarkbotLauncher/{version} ({contact})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_hat_das_von_modrinth_verlangte_format() {
        assert_eq!(
            user_agent_with("1.2.3", "github.com/beispiel/darkbot-launcher"),
            "DarkbotLauncher/1.2.3 (github.com/beispiel/darkbot-launcher)"
        );
        assert!(user_agent().starts_with(&format!("DarkbotLauncher/{VERSION} (")));
        assert_eq!(user_agent_login(), format!("DarkbotLauncher/{VERSION}"));
    }

    #[test]
    fn ids_sind_einheitlich() {
        assert_eq!(APP_NAME, "Darkbot Launcher");
        assert_eq!(APP_ID, "de.darkbot.launcher");
        assert_eq!(DATA_DIR_NAME, ".darkbot-launcher");
    }
}
