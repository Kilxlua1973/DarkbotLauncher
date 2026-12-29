//! Regeln in Mojangs Versionsdateien: „diese Bibliothek nur unter macOS“ usw.
//!
//! Auswertung wie beim offiziellen Launcher: Ohne Regeln ist alles erlaubt. Mit Regeln ist
//! zunächst nichts erlaubt, und die LETZTE passende Regel entscheidet (allow/disallow).

use std::collections::HashMap;

use serde::Deserialize;

/// Betriebssystem in Mojangs Schreibweise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Os {
    /// `windows`, `osx` oder `linux`
    pub name: &'static str,
    /// `x86_64`, `x86`, `arm64` …
    pub arch: &'static str,
}

impl Os {
    pub fn current() -> Self {
        let name = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "osx",
            _ => "linux",
        };
        let arch = match std::env::consts::ARCH {
            "x86" => "x86",
            "aarch64" => "arm64",
            "arm" => "arm32",
            other => other,
        };
        Self { name, arch }
    }

    /// Ersatz für `${arch}` in alten Native-Klassifikatoren (`natives-windows-${arch}`).
    pub fn bits(&self) -> &'static str {
        if self.arch == "x86" || self.arch == "arm32" {
            "32"
        } else {
            "64"
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Rule {
    pub action: Action,
    #[serde(default)]
    pub os: Option<OsRule>,
    /// Merkmale wie `is_demo_user` oder `has_custom_resolution` (nur bei Start-Argumenten).
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
    /// Versionsmuster (nur bei uralten macOS-Regeln wie `^10\.5\.\d$`).
    pub version: Option<String>,
}

impl Rule {
    fn matches(&self, os: &Os, features: &HashMap<String, bool>) -> bool {
        if let Some(r) = &self.os {
            if r.name.as_deref().is_some_and(|n| n != os.name) {
                return false;
            }
            if r.arch.as_deref().is_some_and(|a| a != os.arch) {
                return false;
            }
            // Regeln für bestimmte OS-Versionen betreffen nur uralte Systeme (macOS 10.5).
            // Wir prüfen die Version nicht und behandeln solche Regeln als „passt nicht“.
            if r.version.is_some() {
                return false;
            }
        }
        if let Some(wanted) = &self.features {
            return wanted.iter().all(|(k, v)| features.get(k).copied().unwrap_or(false) == *v);
        }
        true
    }
}

/// Ist etwas mit diesen Regeln auf diesem System erlaubt?
pub fn allowed(rules: &[Rule], os: &Os, features: &HashMap<String, bool>) -> bool {
    if rules.is_empty() {
        return true;
    }
    rules.iter().rev().find(|r| r.matches(os, features)).is_some_and(|r| r.action == Action::Allow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).unwrap()
    }
    const LINUX: Os = Os { name: "linux", arch: "x86_64" };
    const MAC: Os = Os { name: "osx", arch: "arm64" };

    #[test]
    fn regeln_wie_beim_offiziellen_launcher() {
        let none = HashMap::new();
        assert!(allowed(&[], &LINUX, &none));
        let only_mac = rules(r#"[{"action":"allow","os":{"name":"osx"}}]"#);
        assert!(allowed(&only_mac, &MAC, &none));
        assert!(!allowed(&only_mac, &LINUX, &none));
        let not_mac = rules(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#);
        assert!(allowed(&not_mac, &LINUX, &none));
        assert!(!allowed(&not_mac, &MAC, &none));
    }

    #[test]
    fn alte_macos_versionsregel_sperrt_kein_modernes_macos() {
        let r = rules(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx","version":"^10\\.5\\.\\d$"}}]"#);
        assert!(allowed(&r, &MAC, &HashMap::new()));
    }

    #[test]
    fn merkmale_fuer_argumente() {
        let r = rules(r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#);
        assert!(!allowed(&r, &LINUX, &HashMap::new()));
        let f = HashMap::from([("has_custom_resolution".to_string(), true)]);
        assert!(allowed(&r, &LINUX, &f));
    }

    #[test]
    fn aktuelles_system_ist_bekannt() {
        let os = Os::current();
        assert!(["windows", "osx", "linux"].contains(&os.name));
        assert!(!os.arch.is_empty());
        assert!(os.bits() == "32" || os.bits() == "64");
    }
}
