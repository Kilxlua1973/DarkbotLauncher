//! Versionsdatei einer Minecraft-Version (z. B. `26.4.1.json`). Nur die Felder, die
//! Download und Start brauchen; unbekannte Felder werden ignoriert.

use std::collections::HashMap;

use serde::Deserialize;

use crate::rules::Rule;
use crate::{DownloadError, DownloadResult};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub main_class: String,
    pub downloads: Downloads,
    pub asset_index: AssetIndexRef,
    #[serde(default)]
    pub assets: String,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub logging: Option<Logging>,
    /// Neue Versionen (ab 1.13): Start-Argumente als Liste mit Regeln.
    #[serde(default)]
    pub arguments: Option<serde_json::Value>,
    /// Alte Versionen: Start-Argumente als ein Text.
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Downloads {
    pub client: Artifact,
}

/// Eine Datei mit Prüfsumme, Größe und Adresse.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    #[serde(default)]
    pub total_size: u64,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    /// Mojangs Laufzeit-Name, z. B. `java-runtime-epsilon` oder `jre-legacy`.
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Alte Versionen: OS → Klassifikator der nativen Bibliothek (`natives-windows-${arch}`).
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    /// Basisadresse eines Maven-Repos, falls keine `downloads` angegeben sind.
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

impl VersionJson {
    pub fn parse(json: &str) -> DownloadResult<Self> {
        serde_json::from_str(json)
            .map_err(|e| DownloadError::Parse { quelle: "Versionsdatei".into(), detail: e.to_string() })
    }
}

/// Maven-Koordinate `gruppe:name:version[:klassifikator]` → relativer Pfad
/// `gruppe/als/ordner/name/version/name-version[-klassifikator].jar`.
pub fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    let (group, artifact, version, classifier) = match parts.as_slice() {
        [g, a, v] => (*g, *a, *v, None),
        [g, a, v, c] => (*g, *a, *v, Some(*c)),
        _ => return None,
    };
    if [group, artifact, version].iter().any(|p| p.is_empty()) {
        return None;
    }
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Some(format!("{}/{artifact}/{version}/{file}", group.replace('.', "/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_pfade() {
        assert_eq!(maven_path("org.lwjgl:lwjgl:3.3.3").as_deref(), Some("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"));
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3:natives-linux").as_deref(),
            Some("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar")
        );
        assert_eq!(maven_path("de.x:y:1.0@zip").as_deref(), Some("de/x/y/1.0/y-1.0.zip"));
        assert_eq!(maven_path("kaputt"), None);
        assert_eq!(maven_path("a::1"), None);
    }
}
