//! Versionsdatei einer Minecraft-Version (z. B. `26.4.1.json`). Nur die Felder, die
//! Download und Start brauchen; unbekannte Felder werden ignoriert.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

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
    /// Whose client jar to use (a loader version runs its base version's jar).
    #[serde(default)]
    pub jar: Option<String>,
    #[serde(default)]
    pub loader_files: Vec<LoaderFile>,
}

impl VersionJson {
    /// Id of the version whose `versions/<id>/<id>.jar` is the game.
    pub fn jar_id(&self) -> &str {
        self.jar.as_deref().unwrap_or(&self.id)
    }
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
    /// Empty (Forge): the file cannot be loaded, it comes with the installer or is made by it.
    pub url: String,
}

/// A file below `libraries/` that a mod loader opens itself, without it being on the class path
/// (Forge, NeoForge). Not in the loader's own version file: the loader module adds the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoaderFile {
    /// Below `libraries/`.
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// None: only the loader's installer can make it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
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
    /// Checksum and size next to `url` (Fabric style).
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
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

/// A mod loader's version file: only what it adds to its base version (`inheritsFrom`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderProfile {
    pub id: String,
    pub inherits_from: String,
    pub main_class: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub arguments: Option<serde_json::Value>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    /// Forge gives an empty one: it has log settings of its own.
    #[serde(default)]
    pub logging: Option<Logging>,
    #[serde(default)]
    pub loader_files: Vec<LoaderFile>,
}

impl LoaderProfile {
    pub fn parse(json: &str) -> DownloadResult<Self> {
        serde_json::from_str(json)
            .map_err(|e| DownloadError::Parse { quelle: "Loader-Profil".into(), detail: e.to_string() })
    }
}

/// `group:artifact[:classifier]` – the same library in another version counts as the same.
/// `@jar` (NeoForge writes it out) is the normal case and says nothing.
fn library_key(name: &str) -> String {
    let p: Vec<&str> = name.strip_suffix("@jar").unwrap_or(name).split(':').collect();
    match p.as_slice() {
        [g, a, _] => format!("{g}:{a}"),
        [g, a, _, c] => format!("{g}:{a}:{c}"),
        _ => name.to_string(),
    }
}

/// Log4j before 2.15 can be attacked through chat messages (Log4Shell) unless its settings
/// forbid it, as those of Mojang do.
fn has_old_log4j(libraries: &[Library]) -> bool {
    libraries.iter().filter_map(|l| l.name.strip_prefix("org.apache.logging.log4j:log4j-core:")).any(|v| {
        let mut n = v.split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
        (n.next().unwrap_or(0), n.next().unwrap_or(0)) < (2, 15)
    })
}

/// The loader's version on top of its base version, like the official launcher does it:
/// the loader's main class, its libraries first (a library both list, in any version, is
/// taken from the loader), JVM and game arguments appended. Very old base versions (only
/// `minecraftArguments`) keep their arguments.
pub fn merge(base: &VersionJson, loader: &LoaderProfile) -> VersionJson {
    let mut v = base.clone();
    v.jar = Some(base.jar_id().to_string());
    v.id = loader.id.clone();
    v.main_class = loader.main_class.clone();
    if !loader.kind.is_empty() {
        v.kind = loader.kind.clone();
    }
    let own: std::collections::HashSet<String> = loader.libraries.iter().map(|l| library_key(&l.name)).collect();
    v.libraries = loader
        .libraries
        .iter()
        .cloned()
        .chain(base.libraries.iter().filter(|l| !own.contains(&library_key(&l.name))).cloned())
        .collect();
    if let (Some(serde_json::Value::Object(b)), Some(serde_json::Value::Object(l))) =
        (&base.arguments, &loader.arguments)
    {
        let mut merged = b.clone();
        for key in ["jvm", "game"] {
            let mut list = b.get(key).and_then(|x| x.as_array()).cloned().unwrap_or_default();
            list.extend(l.get(key).and_then(|x| x.as_array()).cloned().unwrap_or_default());
            merged.insert(key.to_string(), serde_json::Value::Array(list));
        }
        v.arguments = Some(serde_json::Value::Object(merged));
    }
    if base.arguments.is_none() {
        if let Some(a) = &loader.minecraft_arguments {
            v.minecraft_arguments = Some(a.clone());
        }
    }
    if loader.logging.is_some() && !has_old_log4j(&v.libraries) {
        v.logging = loader.logging.clone();
    }
    v.loader_files = loader.loader_files.clone();
    v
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

    fn base(arguments: bool) -> VersionJson {
        let mut v = serde_json::json!({
            "id": "1.21.4", "type": "release", "mainClass": "net.minecraft.client.main.Main",
            "downloads": { "client": { "sha1": "0", "size": 1, "url": "https://x/c.jar" } },
            "assetIndex": { "id": "19", "sha1": "0", "size": 1, "totalSize": 1, "url": "https://x/i.json" },
            "assets": "19",
            "libraries": [
                { "name": "org.ow2.asm:asm:9.6" },
                { "name": "org.lwjgl:lwjgl:3.3.3" },
                { "name": "org.lwjgl:lwjgl:3.3.3:natives-linux" }
            ]
        });
        if arguments {
            v["arguments"] = serde_json::json!({ "game": ["--username"], "jvm": ["-cp"] });
        } else {
            v["minecraftArguments"] = serde_json::json!("--username ${auth_player_name}");
        }
        serde_json::from_value(v).unwrap()
    }

    fn fabric() -> LoaderProfile {
        LoaderProfile::parse(
            r#"{ "id": "fabric-loader-0.17.2-1.21.4", "inheritsFrom": "1.21.4", "type": "release",
                 "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                 "arguments": { "game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "] },
                 "libraries": [
                    { "name": "org.ow2.asm:asm:9.9", "url": "https://maven.fabricmc.net/", "sha1": "a" },
                    { "name": "net.fabricmc:fabric-loader:0.17.2", "url": "https://maven.fabricmc.net/" }
                 ] }"#,
        )
        .unwrap()
    }

    #[test]
    fn loader_on_top_of_base() {
        let v = merge(&base(true), &fabric());
        assert_eq!(v.id, "fabric-loader-0.17.2-1.21.4");
        assert_eq!(v.jar_id(), "1.21.4");
        assert_eq!(v.main_class, "net.fabricmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(v.asset_index.id, "19");
        let names: Vec<&str> = v.libraries.iter().map(|l| l.name.as_str()).collect();
        // The loader's asm replaces the base's asm; natives stay next to the plain lwjgl.
        assert_eq!(
            names,
            [
                "org.ow2.asm:asm:9.9",
                "net.fabricmc:fabric-loader:0.17.2",
                "org.lwjgl:lwjgl:3.3.3",
                "org.lwjgl:lwjgl:3.3.3:natives-linux"
            ]
        );
        let args = v.arguments.unwrap();
        assert_eq!(args["jvm"], serde_json::json!(["-cp", "-DFabricMcEmu= net.minecraft.client.main.Main "]));
        assert_eq!(args["game"], serde_json::json!(["--username"]));
        assert!(v.minecraft_arguments.is_none());
    }

    #[test]
    fn a_library_with_the_extension_written_out_is_the_same_one() {
        let mut loader = fabric();
        loader.libraries[0].name = "org.ow2.asm:asm:9.9@jar".into();
        loader.libraries[1].name = "org.lwjgl:lwjgl:3.3.4:natives-linux@jar".into();
        let v = merge(&base(true), &loader);
        let names: Vec<&str> = v.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            ["org.ow2.asm:asm:9.9@jar", "org.lwjgl:lwjgl:3.3.4:natives-linux@jar", "org.lwjgl:lwjgl:3.3.3"]
        );
    }

    /// Forge writes `"logging": {}` to use its own log settings (`logs/debug.log`).
    #[test]
    fn own_log_settings_of_a_loader_only_with_a_safe_log4j() {
        let logging = r#"{ "client": { "argument": "-Dlog4j.configurationFile=${path}",
            "file": { "id": "client-1.12.xml", "sha1": "0", "size": 1, "url": "https://x/l.xml" } } }"#;
        let with = |log4j: &str, own: bool| {
            let mut b = base(true);
            b.logging = Some(serde_json::from_str(logging).unwrap());
            b.libraries[0].name = format!("org.apache.logging.log4j:log4j-core:{log4j}");
            let mut l = fabric();
            l.logging = own.then_some(Logging { client: None });
            merge(&b, &l).logging.unwrap().client.is_some()
        };
        assert!(with("2.19.0", false), "nothing said: the settings of Minecraft");
        assert!(!with("2.19.0", true) && !with("2.15.0", true));
        for old in ["2.0-beta9", "2.8.1", "2.11.2", "2.14.1"] {
            assert!(with(old, true), "{old} keeps Mojang's protection");
        }
    }

    #[test]
    fn old_base_keeps_its_arguments() {
        let v = merge(&base(false), &fabric());
        assert!(v.arguments.is_none());
        assert_eq!(v.minecraft_arguments.as_deref(), Some("--username ${auth_player_name}"));
        assert_eq!(v.jar_id(), "1.21.4");
        // A version without `jar` runs its own jar.
        assert_eq!(base(true).jar_id(), "1.21.4");
    }
}
