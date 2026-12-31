//! Globale Einstellungen (`settings.json`). Unbekannte oder fehlende Felder bekommen
//! Standardwerte, damit alte Dateien nach einem Update weiter funktionieren.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: Language,
    /// ID eines eingebauten oder installierten Themes.
    pub theme: String,
    /// Eigene Akzentfarbe als `#RRGGBB`. `None` = die Farben des Themes.
    pub accent_color: Option<String>,
    pub appearance: Appearance,
    pub updates: UpdateSettings,
    pub downloads: DownloadSettings,
    pub launch_behavior: LaunchBehavior,
    /// Nutzungsstatistik: nur mit ausdrücklicher Zustimmung (Opt-in), Standard aus.
    pub telemetry_opt_in: bool,
    pub discord_rich_presence: bool,
    pub accessibility: Accessibility,
    /// Frei belegbare Tastenkürzel: Aktion → Kürzel (z. B. `palette` → `Ctrl+K`).
    pub shortcuts: BTreeMap<String, String>,
    pub show_old_versions: bool,
    pub show_snapshots: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let mut shortcuts = BTreeMap::new();
        shortcuts.insert("palette".into(), "Ctrl+K".into());
        Self {
            language: Language::De,
            theme: "darkbot".into(),
            accent_color: None,
            appearance: Appearance::default(),
            updates: UpdateSettings::default(),
            downloads: DownloadSettings::default(),
            launch_behavior: LaunchBehavior::KeepOpen,
            telemetry_opt_in: false,
            discord_rich_presence: true,
            accessibility: Accessibility::default(),
            shortcuts,
            show_old_versions: false,
            show_snapshots: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    De,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchBehavior {
    #[default]
    KeepOpen,
    Minimize,
    Tray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateMode {
    /// Im Hintergrund laden und installieren, sobald kein Spiel läuft (Standard).
    #[default]
    AutoInstall,
    NotifyOnly,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateSettings {
    pub channel: UpdateChannel,
    pub mode: UpdateMode,
    /// Prüfabstand in Minuten (laut Auftrag 30).
    pub check_interval_min: u32,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { channel: UpdateChannel::Stable, mode: UpdateMode::AutoInstall, check_interval_min: 30 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DownloadSettings {
    pub parallel: u8,
    /// KB/s, `None` = unbegrenzt.
    pub speed_limit_kbps: Option<u32>,
    pub use_mirrors: bool,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self { parallel: 8, speed_limit_kbps: None, use_mirrors: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Accessibility {
    pub high_contrast: bool,
    /// 1.0 = normal, erlaubt 0.8 bis 1.6.
    pub font_scale: f32,
    pub reduced_motion: bool,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self { high_contrast: false, font_scale: 1.0, reduced_motion: false }
    }
}

/// Aussehen über Theme und Akzentfarbe hinaus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub font: Font,
    /// Name einer Schrift dieses Computers, gilt bei `font = own`.
    pub own_font: String,
    /// Eigenes Bild der Startseite: Dateiname im Ordner `background`, leer = das mitgelieferte.
    pub background: String,
    pub effect: Effect,
    /// Bewegt sich die Spielfigur?
    pub figure_moves: bool,
    /// Stehen in der Seitenleiste Namen neben den Bildchen?
    pub sidebar_labels: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            font: Font::Pixel,
            own_font: String::new(),
            background: String::new(),
            effect: Effect::Sparks,
            figure_moves: true,
            sidebar_labels: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    /// Pixelschrift für Überschriften und Knöpfe, der Rest gut lesbar.
    #[default]
    Pixel,
    System,
    Mono,
    Own,
}

/// Was auf der Startseite fliegt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    None,
    #[default]
    Sparks,
    Snow,
}

impl Settings {
    pub fn from_json(text: &str) -> CoreResult<Self> {
        let s: Settings = serde_json::from_str(text)
            .map_err(|e| CoreError::Format { was: "Einstellungs-JSON", grund: e.to_string() })?;
        s.validate()?;
        Ok(s)
    }

    pub fn validate(&self) -> CoreResult<()> {
        if !(1..=32).contains(&self.downloads.parallel) {
            return Err(CoreError::ungueltig("downloads.parallel", "1 bis 32"));
        }
        if !(0.8..=1.6).contains(&self.accessibility.font_scale) {
            return Err(CoreError::ungueltig("accessibility.fontScale", "0.8 bis 1.6"));
        }
        if !(5..=1440).contains(&self.updates.check_interval_min) {
            return Err(CoreError::ungueltig("updates.checkIntervalMin", "5 bis 1440 Minuten"));
        }
        if !crate::paths::is_safe_id(&self.theme) {
            return Err(CoreError::ungueltig("theme", "unbekannte Theme-ID"));
        }
        if self.accent_color.as_ref().is_some_and(|c| c.len() != 7 || !crate::theme::is_hex_color(c)) {
            return Err(CoreError::ungueltig("accentColor", "#RRGGBB"));
        }
        // Der Name landet im Stil der Oberfläche: nur, was in Schriftnamen vorkommt.
        let own_font = &self.appearance.own_font;
        if own_font.chars().count() > 64 || own_font.chars().any(|c| !(c.is_alphanumeric() || c == ' ' || c == '-')) {
            return Err(CoreError::ungueltig("appearance.ownFont", "Name einer Schrift"));
        }
        let background = &self.appearance.background;
        if background.len() > 64 || !background.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.') {
            return Err(CoreError::ungueltig("appearance.background", "unbekanntes Bild"));
        }
        if self.shortcuts.len() > 200
            || self.shortcuts.iter().any(|(k, v)| !crate::paths::is_safe_id(k) || v.is_empty() || v.len() > 32)
        {
            return Err(CoreError::ungueltig("shortcuts", "ungültiges Tastenkürzel"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aussehen() {
        let s =
            Settings::from_json(r#"{"appearance":{"font":"own","ownFont":"Noto Sans JP","effect":"snow"}}"#).unwrap();
        assert_eq!((s.appearance.font, s.appearance.effect), (Font::Own, Effect::Snow));
        // Was nicht dasteht, bleibt beim Standard.
        assert!(s.appearance.figure_moves && s.appearance.sidebar_labels && s.appearance.background.is_empty());
        for bad in [
            r#"{"appearance":{"ownFont":"x\"; } body { color: red"}}"#,
            r#"{"appearance":{"background":"../../x.png"}}"#,
            r#"{"appearance":{"font":"comic"}}"#,
        ] {
            assert!(Settings::from_json(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn standardwerte_wie_im_auftrag() {
        let s = Settings::default();
        assert_eq!(s.theme, "darkbot");
        assert_eq!(s.updates.mode, UpdateMode::AutoInstall);
        assert_eq!(s.updates.check_interval_min, 30);
        assert!(!s.telemetry_opt_in, "Statistik nur mit Zustimmung");
        s.validate().unwrap();
    }

    #[test]
    fn alte_oder_leere_datei_bekommt_standardwerte() {
        let s = Settings::from_json("{}").unwrap();
        assert_eq!(s, Settings::default());
        let s = Settings::from_json(r#"{"language":"en","updates":{"channel":"beta"}}"#).unwrap();
        assert_eq!(s.language, Language::En);
        assert_eq!(s.updates.channel, UpdateChannel::Beta);
        assert_eq!(s.updates.mode, UpdateMode::AutoInstall);
    }

    #[test]
    fn unsinnige_werte_werden_abgelehnt() {
        assert!(Settings::from_json(r#"{"downloads":{"parallel":0}}"#).is_err());
        assert!(Settings::from_json(r#"{"accessibility":{"fontScale":5.0}}"#).is_err());
        assert!(Settings::from_json(r#"{"theme":"../x"}"#).is_err());
        assert!(Settings::from_json(r#"{"shortcuts":{"palette":""}}"#).is_err());
    }

    #[test]
    fn eigene_akzentfarbe() {
        assert_eq!(
            Settings::from_json(r##"{"accentColor":"#ec4899"}"##).unwrap().accent_color.as_deref(),
            Some("#ec4899")
        );
        assert_eq!(Settings::from_json(r#"{"accentColor":null}"#).unwrap().accent_color, None);
        for kaputt in ["", "#fff", "ec4899", "#ec48999", "#ec4899ff", "#ec489g", "red", "#éc489"] {
            let json = serde_json::json!({ "accentColor": kaputt }).to_string();
            assert!(Settings::from_json(&json).is_err(), "{kaputt}");
        }
    }
}
