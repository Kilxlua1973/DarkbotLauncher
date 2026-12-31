//! Themes. Ein Theme ist eine `.json`-Datei: so lassen sich Themes teilen und im Store
//! anbieten. Jede Farbe wird zu einer CSS-Variable `--dbl-<name>`; die Oberfläche wechselt
//! dadurch sofort, ohne Neustart.
//!
//! Die eingebauten Themes liegen in `resources/themes/*.json` und werden von Rust
//! (Prüfung, Import) und von der Oberfläche (Anzeige) aus derselben Datei gelesen.

use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

pub const THEME_FORMAT: u32 = 1;

/// IDs der eingebauten Themes. `system` ist kein eigenes JSON: es folgt dem Betriebssystem
/// und nutzt `darkbot` (dunkel) bzw. `hell` (hell).
pub const BUILTIN_IDS: [&str; 9] = ["darkbot", "violett", "hell", "system", "amoled", "nether", "end", "ozean", "wald"];

/// Eingebaute Theme-Dateien (ohne `system`), zur Laufzeit ohne Dateizugriff verfügbar.
pub const BUILTIN_JSON: [(&str, &str); 8] = [
    ("darkbot", include_str!("../../../resources/themes/darkbot.json")),
    ("violett", include_str!("../../../resources/themes/violett.json")),
    ("hell", include_str!("../../../resources/themes/hell.json")),
    ("amoled", include_str!("../../../resources/themes/amoled.json")),
    ("nether", include_str!("../../../resources/themes/nether.json")),
    ("end", include_str!("../../../resources/themes/end.json")),
    ("ozean", include_str!("../../../resources/themes/ozean.json")),
    ("wald", include_str!("../../../resources/themes/wald.json")),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Theme {
    pub format: u32,
    pub id: String,
    pub name: LocalizedName,
    pub author: String,
    pub base: Base,
    pub colors: Colors,
    #[serde(default)]
    pub background: Background,
    #[serde(default)]
    pub glass: bool,
    /// Eckenrundung in px.
    pub radius: u8,
    pub font: Font,
    pub layout: Layout,
    #[serde(default = "yes")]
    pub animations: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizedName {
    pub de: String,
    pub en: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    Dark,
    Light,
}

/// Alle Farbrollen. Neue Rollen hier UND in `apps/launcher/src/theme/tokens.ts` ergänzen;
/// ein Test auf beiden Seiten prüft, dass die eingebauten Themes vollständig sind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Colors {
    pub background: String,
    pub surface: String,
    pub surface_hover: String,
    pub border: String,
    pub text: String,
    pub text_muted: String,
    pub primary: String,
    pub primary_hover: String,
    pub primary_text: String,
    pub accent: String,
    pub danger: String,
    pub success: String,
    pub warning: String,
}

impl Colors {
    /// (Rollenname in kebab-case, Farbwert)
    pub fn entries(&self) -> [(&'static str, &str); 13] {
        [
            ("background", &self.background),
            ("surface", &self.surface),
            ("surface-hover", &self.surface_hover),
            ("border", &self.border),
            ("text", &self.text),
            ("text-muted", &self.text_muted),
            ("primary", &self.primary),
            ("primary-hover", &self.primary_hover),
            ("primary-text", &self.primary_text),
            ("accent", &self.accent),
            ("danger", &self.danger),
            ("success", &self.success),
            ("warning", &self.warning),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Background {
    #[default]
    None,
    Image {
        src: String,
        blur: u8,
        dim: f32,
    },
    Gif {
        src: String,
        blur: u8,
        dim: f32,
    },
    Video {
        src: String,
        blur: u8,
        dim: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Font {
    pub family: String,
    /// Grundgröße in px.
    pub size: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Layout {
    pub sidebar: SidebarPosition,
    pub variant: LayoutVariant,
    #[serde(default)]
    pub compact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidebarPosition {
    Left,
    Right,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutVariant {
    Classic,
    Minimal,
}

/// `#RRGGBB` oder `#RRGGBBAA`.
pub fn is_hex_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else { return false };
    (hex.len() == 6 || hex.len() == 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Theme {
    /// Liest und prüft ein Theme (eingebaut, importiert oder aus dem Store).
    pub fn from_json(text: &str) -> CoreResult<Self> {
        let t: Theme =
            serde_json::from_str(text).map_err(|e| CoreError::Format { was: "Theme", grund: e.to_string() })?;
        t.validate()?;
        Ok(t)
    }

    pub fn validate(&self) -> CoreResult<()> {
        if self.format > THEME_FORMAT {
            return Err(CoreError::Format {
                was: "Theme",
                grund: "neueres Format, bitte Launcher aktualisieren".into(),
            });
        }
        if !crate::paths::is_safe_id(&self.id) {
            return Err(CoreError::ungueltig("id", "nur a-z, 0-9 und -, höchstens 48 Zeichen"));
        }
        for (name, value) in self.colors.entries() {
            if !is_hex_color(value) {
                return Err(CoreError::ungueltig("colors", format!("„{name}“ ist keine Farbe wie #7C3AED")));
            }
        }
        if self.radius > 32 {
            return Err(CoreError::ungueltig("radius", "0 bis 32 px"));
        }
        if !(10..=24).contains(&self.font.size) {
            return Err(CoreError::ungueltig("font.size", "10 bis 24 px"));
        }
        // Schriftname landet in CSS: nur harmlose Zeichen zulassen.
        if self.font.family.is_empty() || !self.font.family.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-')
        {
            return Err(CoreError::ungueltig("font.family", "nur Buchstaben, Ziffern, Leerzeichen und -"));
        }
        if let Background::Image { src, blur, dim }
        | Background::Gif { src, blur, dim }
        | Background::Video { src, blur, dim } = &self.background
        {
            // Nur Dateien im eigenen Theme-Ordner: keine absoluten Pfade, keine fremden URLs
            // (die würden lokale Dateien einbinden oder die IP an fremde Server verraten).
            if !crate::paths::is_safe_file_name(src) {
                return Err(CoreError::ungueltig("background.src", "nur ein Dateiname im Theme-Ordner"));
            }
            if *blur > 40 || !(0.0..=0.95).contains(dim) {
                return Err(CoreError::ungueltig("background", "Unschärfe 0–40, Abdunkeln 0–0.95"));
            }
        }
        Ok(())
    }

    /// CSS-Variablen dieses Themes, z. B. `("--dbl-primary", "#7C3AED")`.
    pub fn css_variables(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> =
            self.colors.entries().iter().map(|(k, val)| (format!("--dbl-{k}"), (*val).to_string())).collect();
        v.push(("--dbl-radius".into(), format!("{}px", self.radius)));
        v.push(("--dbl-font-size".into(), format!("{}px", self.font.size)));
        v
    }
}

/// Alle eingebauten Themes, geprüft.
pub fn builtin_themes() -> CoreResult<Vec<Theme>> {
    BUILTIN_JSON.iter().map(|(_, json)| Theme::from_json(json)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_eingebauten_themes_sind_gueltig() {
        let themes = builtin_themes().unwrap();
        assert_eq!(themes.len(), 8);
        for (t, (id, _)) in themes.iter().zip(BUILTIN_JSON.iter()) {
            assert_eq!(&t.id, id, "Dateiname und id passen nicht");
            assert!(BUILTIN_IDS.contains(&t.id.as_str()));
        }
    }

    #[test]
    fn darkbot_nutzt_die_markenfarben() {
        let t = Theme::from_json(BUILTIN_JSON[0].1).unwrap();
        assert_eq!(t.colors.background, crate::brand::colors::HINTERGRUND);
        assert_eq!(t.colors.primary, crate::brand::colors::ROT);
        assert_eq!(t.colors.accent, crate::brand::colors::AKZENT);
        assert_eq!(t.base, Base::Dark);
    }

    #[test]
    fn css_variablen() {
        let t = Theme::from_json(BUILTIN_JSON[0].1).unwrap();
        let vars = t.css_variables();
        assert!(vars.contains(&("--dbl-primary".into(), "#A5122A".into())));
        assert!(vars.iter().any(|(k, _)| k == "--dbl-radius"));
    }

    #[test]
    fn boese_themes_werden_abgelehnt() {
        let mut t = Theme::from_json(BUILTIN_JSON[0].1).unwrap();
        t.colors.primary = "red; background:url(x)".into();
        assert!(t.validate().is_err());
        let mut t = Theme::from_json(BUILTIN_JSON[0].1).unwrap();
        t.font.family = "Inter;}*{display:none".into();
        assert!(t.validate().is_err());
        let mut t = Theme::from_json(BUILTIN_JSON[0].1).unwrap();
        for src in ["../../secret.png", "/etc/passwd", "C:\\x.png", "https://tracker.example/p.gif"] {
            t.background = Background::Image { src: src.into(), blur: 0, dim: 0.0 };
            assert!(t.validate().is_err(), "{src}");
        }
        t.background = Background::Image { src: "nacht.png".into(), blur: 8, dim: 0.4 };
        t.validate().unwrap();
        // Unbekannte Felder (Tippfehler, Fremdformate) fallen auf
        assert!(Theme::from_json(&BUILTIN_JSON[0].1.replacen("\"glass\"", "\"glas\"", 1)).is_err());
    }

    #[test]
    fn hexfarben() {
        assert!(is_hex_color("#7C3AED") && is_hex_color("#7c3aed80"));
        assert!(!is_hex_color("7C3AED") && !is_hex_color("#7C3") && !is_hex_color("#GGGGGG"));
    }
}
