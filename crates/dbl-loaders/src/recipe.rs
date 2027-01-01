//! What a Forge or NeoForge installer says has to be done.
//!
//! There are two formats. New ones (Minecraft 1.12.2 and later) bring a version file, a list of
//! libraries and steps, small Java programs that make further files, above all the patched
//! game. Old ones (up to 1.12.2) only bring a version file and Forge itself.
//!
//! The installer jar comes from the official Maven and matched its checksum. All names in it are
//! checked nevertheless before they become paths, and nothing is unpacked without a limit.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

use dbl_download::hash::{file_is_valid, sha1_file};
use dbl_download::plan::safe_relative;
use dbl_download::version::{maven_path, VersionJson};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use zip::result::ZipError;
use zip::ZipArchive;

use crate::{compare_versions, is_sha1, part_of, LoaderError, LoaderResult};

const MAX_JSON: u64 = 8 * 1024 * 1024;
/// The largest files in an installer have about 10 MB.
const MAX_FILE: u64 = 128 * 1024 * 1024;

/// Where a library comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Source {
    Url {
        url: String,
        sha1: String,
        size: Option<u64>,
    },
    /// Old installers often name no checksum: the addresses to try, and the checksums that are
    /// allowed if any are given.
    Unknown {
        urls: Vec<String>,
        sha1: Vec<String>,
    },
    /// A file in the installer.
    Inside {
        entry: String,
        sha1: Option<String>,
    },
    /// The result of a step.
    Made {
        sha1: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lib {
    pub name: String,
    /// Below `libraries/`, with `/`.
    pub path: String,
    pub source: Source,
    /// In the version file, not only in the list of the installer.
    pub listed: bool,
}

/// A Java program of the installer that makes files (it calls them processors).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Step {
    pub jar: String,
    #[serde(default)]
    pub classpath: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    /// File → SHA1, both with replacements.
    #[serde(default, deserialize_with = "map_or_nothing")]
    pub outputs: HashMap<String, String>,
    #[serde(default)]
    sides: Option<Vec<String>>,
}

impl Step {
    /// `installertools DOWNLOAD_MOJMAPS`, `binarypatcher`
    pub(crate) fn label(&self) -> String {
        let program = self.jar.split(':').nth(1).unwrap_or(&self.jar);
        match self.args.iter().position(|a| a == "--task").and_then(|i| self.args.get(i + 1)) {
            Some(task) => format!("{program} {task}"),
            None => program.to_string(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Recipe {
    /// The version file that will be saved, still without its libraries.
    pub version: Map<String, Value>,
    pub libs: Vec<Lib>,
    pub steps: Vec<Step>,
    /// Values for the arguments of the steps: `[library]`, `'text'` or `/file in the installer`.
    pub data: HashMap<String, String>,
}

/// The opened installer jar.
pub(crate) struct InstallerJar {
    zip: ZipArchive<BufReader<File>>,
}

impl InstallerJar {
    pub(crate) fn open(path: &Path) -> LoaderResult<Self> {
        let file = File::open(path)?;
        let zip = ZipArchive::new(BufReader::new(file)).map_err(broken)?;
        Ok(Self { zip })
    }

    fn has(&self, entry: &str) -> bool {
        self.zip.index_for_name(entry).is_some()
    }

    /// A text file; None if it is not there.
    pub(crate) fn text(&mut self, entry: &str) -> LoaderResult<Option<String>> {
        let file = match self.zip.by_name(entry) {
            Ok(f) => f,
            Err(ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(broken(e)),
        };
        let mut text = String::new();
        let read = file.take(MAX_JSON + 1).read_to_string(&mut text)?;
        if read as u64 > MAX_JSON {
            return Err(LoaderError::Unsafe(format!("{entry} ist zu groß")));
        }
        Ok(Some(text))
    }

    /// Unpacks one file to `dest`, through a file next to it: never half there. A right one that
    /// is there already stays.
    pub(crate) fn unpack(&mut self, entry: &str, dest: &Path, sha1: Option<&str>) -> LoaderResult<()> {
        if sha1.is_some() && file_is_valid(dest, sha1, None) {
            return Ok(());
        }
        let file = match self.zip.by_name(entry) {
            Ok(f) => f,
            Err(ZipError::FileNotFound) => return Err(LoaderError::Parse(format!("{entry} fehlt im Installer"))),
            Err(e) => return Err(broken(e)),
        };
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let part = part_of(dest);
        let mut out = File::create(&part)?;
        let result = (|| {
            if std::io::copy(&mut file.take(MAX_FILE + 1), &mut out)? > MAX_FILE {
                return Err(LoaderError::Unsafe(format!("{entry} ist zu groß")));
            }
            out.flush()?;
            out.sync_all()?;
            if sha1.is_some() && !file_is_valid(&part, sha1, None) {
                return Err(LoaderError::Parse(format!("{entry} ist beschädigt")));
            }
            Ok(())
        })();
        drop(out);
        if result.is_err() {
            let _ = std::fs::remove_file(&part);
            return result;
        }
        Ok(std::fs::rename(&part, dest)?)
    }
}

/// Can every file in the jar be unpacked (zip has a checksum for each)?
pub(crate) fn is_whole_jar(path: &Path) -> bool {
    let read = || -> LoaderResult<bool> {
        let mut jar = InstallerJar::open(path)?;
        for i in 0..jar.zip.len() {
            std::io::copy(&mut jar.zip.by_index(i).map_err(broken)?, &mut std::io::sink())?;
        }
        Ok(!jar.zip.is_empty())
    };
    path.extension().is_some_and(|e| e == "jar") && read().unwrap_or(false)
}

fn broken(e: ZipError) -> LoaderError {
    LoaderError::Parse(format!("Installer nicht lesbar: {e}"))
}

/// `{…}`, and nothing for the empty list some installers have in its place.
fn map_or_nothing<'de, D, T>(d: D) -> Result<HashMap<String, T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    match Value::deserialize(d)? {
        Value::Null => Ok(HashMap::new()),
        Value::Array(a) if a.is_empty() => Ok(HashMap::new()),
        other => serde_json::from_value(other).map_err(serde::de::Error::custom),
    }
}

/// Path of a library below `libraries/` from its Maven name.
pub(crate) fn library_path(name: &str) -> LoaderResult<String> {
    maven_path(name)
        .filter(|p| safe_relative(p).is_ok() && !p.contains("//"))
        .ok_or_else(|| LoaderError::Unsafe(format!("Bibliothek: {name}")))
}

fn parse<T: serde::de::DeserializeOwned>(value: Value) -> LoaderResult<T> {
    serde_json::from_value(value).map_err(|e| LoaderError::Parse(e.to_string()))
}

/// Reads `install_profile.json` and the version file. `base`: the version file of Minecraft.
pub(crate) fn read(
    jar: &mut InstallerJar,
    id: &str,
    minecraft: &str,
    base: &VersionJson,
    servers: &Servers,
) -> LoaderResult<Recipe> {
    let text = jar.text("install_profile.json")?;
    let text = text.ok_or_else(|| LoaderError::Parse("kein Installer: install_profile.json fehlt".into()))?;
    let profile: Map<String, Value> = serde_json::from_str(&text).map_err(|e| LoaderError::Parse(e.to_string()))?;
    let mut recipe = if profile.contains_key("versionInfo") {
        read_old(profile, minecraft, base, servers)?
    } else {
        read_new(jar, profile, minecraft, servers)?
    };
    recipe.version.insert("id".into(), id.into());
    recipe.version.insert("inheritsFrom".into(), minecraft.into());
    for lib in &recipe.libs {
        safe_relative(&lib.path).map_err(|_| LoaderError::Unsafe(format!("Bibliothek: {}", lib.name)))?;
        let urls = match &lib.source {
            Source::Url { url, .. } => std::slice::from_ref(url),
            Source::Unknown { urls, .. } => urls.as_slice(),
            _ => &[],
        };
        if !urls.iter().all(|u| servers.allows(u)) {
            let what = format!("Bibliothek nicht von einem offiziellen Server: {}", lib.name);
            return Err(LoaderError::Unsafe(what));
        }
    }
    Ok(recipe)
}

fn other_version() -> LoaderError {
    LoaderError::Unsafe("Installer gehört zu einer anderen Version".into())
}

fn read_new(
    jar: &mut InstallerJar,
    profile: Map<String, Value>,
    minecraft: &str,
    servers: &Servers,
) -> LoaderResult<Recipe> {
    #[derive(Deserialize)]
    struct Profile {
        spec: Value,
        minecraft: String,
        json: String,
        #[serde(default)]
        libraries: Vec<NewLib>,
        #[serde(default)]
        processors: Vec<Step>,
        #[serde(default, deserialize_with = "map_or_nothing")]
        data: HashMap<String, Sides>,
    }
    #[derive(Deserialize)]
    struct Sides {
        client: String,
    }
    let p: Profile = parse(Value::Object(profile))?;
    // Some NeoForge versions write the number as text.
    let spec = p.spec.as_u64().or_else(|| p.spec.as_str()?.parse().ok());
    if !matches!(spec, Some(0 | 1)) {
        return Err(LoaderError::Parse(format!("unbekanntes Installer-Format {}", p.spec)));
    }
    let entry = p.json.trim_start_matches('/');
    let text = jar.text(entry)?.ok_or_else(|| LoaderError::Parse(format!("{entry} fehlt im Installer")))?;
    let mut version: Map<String, Value> = serde_json::from_str(&text).map_err(|e| LoaderError::Parse(e.to_string()))?;
    if p.minecraft != minecraft || version.get("inheritsFrom").and_then(Value::as_str) != Some(minecraft) {
        return Err(other_version());
    }
    let listed: Vec<NewLib> = parse(version.remove("libraries").unwrap_or_else(|| json!([])))?;
    let steps: Vec<Step> = p
        .processors
        .into_iter()
        .filter(|s| s.sides.as_ref().is_none_or(|sides| sides.iter().any(|s| s == "client")))
        .collect();
    let mut libs: Vec<Lib> = Vec::new();
    // The installer's own list is for its steps (and for what they give the game).
    let own = if steps.is_empty() { Vec::new() } else { p.libraries };
    for (lib, listed) in listed.into_iter().map(|l| (l, true)).chain(own.into_iter().map(|l| (l, false))) {
        let lib = lib.checked(jar, listed, servers)?;
        match libs.iter().find(|l| l.path == lib.path) {
            None => libs.push(lib),
            Some(same) if same.source == lib.source => {}
            Some(_) => return Err(LoaderError::Parse(format!("widersprüchliche Angaben zu {}", lib.name))),
        }
    }
    name_library_folder(&mut version);
    let data = p.data.into_iter().map(|(k, v)| (k, v.client)).collect();
    Ok(Recipe { version, libs, steps, data })
}

/// Forge from Minecraft 1.20.3 on no longer says where the libraries are. Its first versions then
/// look for them in the folder of the game, where only the official launcher has them.
fn name_library_folder(version: &mut Map<String, Value>) {
    let jvm = version.get_mut("arguments").and_then(|a| a.get_mut("jvm")).and_then(Value::as_array_mut);
    if let Some(jvm) = jvm {
        if !jvm.iter().filter_map(Value::as_str).any(|a| a.starts_with("-DlibraryDirectory=")) {
            jvm.push("-DlibraryDirectory=${library_directory}".into());
        }
    }
}

#[derive(Deserialize)]
struct NewLib {
    name: String,
    downloads: NewDownloads,
}

#[derive(Deserialize)]
struct NewDownloads {
    artifact: NewArtifact,
}

#[derive(Deserialize)]
struct NewArtifact {
    path: String,
    sha1: String,
    size: u64,
    #[serde(default)]
    url: Option<String>,
}

impl NewLib {
    fn checked(self, jar: &InstallerJar, listed: bool, servers: &Servers) -> LoaderResult<Lib> {
        let NewArtifact { path, sha1, size, url } = self.downloads.artifact;
        let sha1 = sha1.to_ascii_lowercase();
        if !is_sha1(&sha1) {
            return Err(LoaderError::Parse(format!("keine Prüfsumme für {}", self.name)));
        }
        let entry = format!("maven/{path}");
        let source = match url.filter(|u| !u.is_empty()) {
            Some(url) => Source::Url { url: servers.current(&url), sha1, size: Some(size) },
            None if jar.has(&entry) => Source::Inside { entry, sha1: Some(sha1) },
            None => Source::Made { sha1 },
        };
        Ok(Lib { name: self.name, path, source, listed })
    }
}

/// The Mavens an old installer means.
#[derive(Debug, Clone)]
pub(crate) struct Servers {
    pub forge: String,
    pub mojang: String,
    /// Only official addresses (always, except in tests).
    pub official: bool,
}

impl Servers {
    fn allows(&self, url: &str) -> bool {
        !self.official || dbl_download::plan::is_allowed_url(url)
    }

    /// The Maven of Forge used to be below `files.minecraftforge.net/maven/`, without https.
    fn current(&self, url: &str) -> String {
        let bare = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")).unwrap_or(url);
        match bare.strip_prefix("files.minecraftforge.net/maven") {
            Some(rest) => format!("{}/{}", self.forge, rest.trim_start_matches('/')),
            None => url.to_string(),
        }
    }
}

fn read_old(
    profile: Map<String, Value>,
    minecraft: &str,
    base: &VersionJson,
    servers: &Servers,
) -> LoaderResult<Recipe> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Profile {
        install: Install,
        version_info: Map<String, Value>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Install {
        /// Maven name of Forge itself
        path: String,
        /// Its jar in the installer
        file_path: String,
        minecraft: String,
    }
    #[derive(Deserialize)]
    struct OldLib {
        name: String,
        url: Option<String>,
        #[serde(default)]
        checksums: Vec<String>,
        clientreq: Option<bool>,
        serverreq: Option<bool>,
        natives: Option<Value>,
    }
    let Profile { install, version_info: mut version } = parse(Value::Object(profile))?;
    let inherits = version.get("inheritsFrom").and_then(Value::as_str).map(str::to_string);
    if install.minecraft != minecraft || inherits.as_deref().is_some_and(|v| v != minecraft) {
        return Err(other_version());
    }
    let mut libs: Vec<Lib> = Vec::new();
    for lib in parse::<Vec<OldLib>>(version.remove("libraries").unwrap_or_else(|| json!([])))? {
        // The first ones do not build on the version file of Minecraft but repeat it. What is
        // Minecraft's own stays out, unless Forge wants a newer version of it.
        let marked = lib.url.is_some() || lib.clientreq.is_some() || lib.serverreq.is_some();
        if inherits.is_none() && !marked && (lib.natives.is_some() || minecraft_has(base, &lib.name)) {
            continue;
        }
        let path = library_path(&lib.name)?;
        if libs.iter().any(|l| l.path == path) {
            continue;
        }
        let source = if lib.name == install.path {
            Source::Inside { entry: install.file_path.clone(), sha1: None }
        } else {
            let at = |maven: &str| format!("{}/{path}", maven.trim_end_matches('/'));
            let urls = match &lib.url {
                Some(url) => vec![at(&servers.current(url))],
                None => vec![at(&servers.mojang), at(&servers.forge)],
            };
            let sha1 = lib.checksums.into_iter().filter(|s| is_sha1(s)).map(|s| s.to_ascii_lowercase()).collect();
            Source::Unknown { urls, sha1 }
        };
        libs.push(Lib { name: lib.name, path, source, listed: true });
    }
    if !libs.iter().any(|l| l.name == install.path) {
        return Err(LoaderError::Parse(format!("{} fehlt in der Versionsdatei", install.path)));
    }
    Ok(Recipe { version, libs, steps: Vec::new(), data: HashMap::new() })
}

/// Has Minecraft this library in the same or a newer version?
fn minecraft_has(base: &VersionJson, name: &str) -> bool {
    let split = |name: &str| {
        let mut p = name.splitn(3, ':').map(str::to_string);
        Some((p.next()?, p.next()?, p.next()?))
    };
    let Some((group, artifact, version)) = split(name) else { return false };
    base.libraries
        .iter()
        .filter_map(|l| split(&l.name))
        .any(|(g, a, v)| g == group && a == artifact && compare_versions(&v, &version).is_ge())
}

impl Recipe {
    /// SHA1 of a library that a step makes, from the version file.
    pub(crate) fn made(&self, path: &str) -> Option<&str> {
        self.libs.iter().find(|l| l.path == path).and_then(|l| match &l.source {
            Source::Made { sha1 } => Some(sha1.as_str()),
            _ => None,
        })
    }

    /// The entry of a library in the saved version file, once the file is there.
    pub(crate) fn saved_library(lib: &Lib, file: &Path) -> LoaderResult<Value> {
        let (url, sha1) = match &lib.source {
            Source::Url { url, sha1, .. } => (url.as_str(), Some(sha1.clone())),
            Source::Unknown { urls, .. } => (urls.first().map_or("", String::as_str), None),
            Source::Inside { sha1, .. } => ("", sha1.clone()),
            Source::Made { sha1 } => ("", Some(sha1.clone())),
        };
        let sha1 = match sha1 {
            Some(s) => s,
            None => sha1_file(file)?,
        };
        let size = std::fs::metadata(file)?.len();
        Ok(json!({
            "name": lib.name,
            "downloads": { "artifact": { "path": lib.path, "url": url, "sha1": sha1, "size": size } }
        }))
    }

    /// Files in the installer that the steps read: key → place below `dir`.
    pub(crate) fn files_for_steps(&self, dir: &Path) -> LoaderResult<Vec<(String, String, PathBuf)>> {
        let mut out = Vec::new();
        for (key, value) in &self.data {
            if !value.is_empty() && is_library(value).is_none() && literal(value).is_none() {
                let entry = value.trim_start_matches('/');
                let rel =
                    safe_relative(entry).map_err(|_| LoaderError::Unsafe(format!("Datei im Installer: {value}")))?;
                out.push((key.clone(), entry.to_string(), dir.join(rel)));
            }
        }
        Ok(out)
    }
}

/// `[group:name:version:classifier@ext]`
pub(crate) fn is_library(value: &str) -> Option<&str> {
    value.strip_prefix('[')?.strip_suffix(']')
}

/// `'text'`
pub(crate) fn literal(value: &str) -> Option<&str> {
    value.strip_prefix('\'')?.strip_suffix('\'')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libraries_only_from_official_servers() {
        let jar = std::env::temp_dir().join(format!("dbl-recipe-{}.jar", std::process::id()));
        let address = |url: &str| {
            let lib = json!({ "name": "a:b:1", "downloads": { "artifact": {
                "path": "a/b/1/b-1.jar", "url": url, "sha1": "0".repeat(40), "size": 1
            }}});
            let version = json!({
                "id": "x", "inheritsFrom": "1.21.1", "type": "release", "mainClass": "a.B", "libraries": [lib]
            });
            let profile = json!({ "spec": 1, "minecraft": "1.21.1", "json": "/version.json", "libraries": [] });
            let mut zip = zip::ZipWriter::new(File::create(&jar).unwrap());
            for (name, text) in [("install_profile.json", profile), ("version.json", version)] {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(text.to_string().as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            let file = json!({ "sha1": "0".repeat(40), "size": 1, "url": "https://piston-data.mojang.com/c" });
            let base = json!({
                "id": "1.21.1", "type": "release", "mainClass": "m", "assets": "1", "libraries": [],
                "assetIndex": { "id": "1", "sha1": "0".repeat(40), "size": 1, "url": "https://piston-meta.mojang.com/i" },
                "downloads": { "client": file }
            });
            let base = VersionJson::parse(&base.to_string()).unwrap();
            let servers = Servers {
                forge: "https://maven.minecraftforge.net".into(),
                mojang: "https://libraries.minecraft.net".into(),
                official: true,
            };
            read(&mut InstallerJar::open(&jar).unwrap(), "x", "1.21.1", &base, &servers).map(|r| r.libs.len())
        };
        assert_eq!(address("https://maven.neoforged.net/releases/a/b/1/b-1.jar").unwrap(), 1);
        for bad in
            ["https://example.com/b-1.jar", "http://maven.neoforged.net/releases/a/b/1/b-1.jar", "file:///etc/passwd"]
        {
            assert_eq!(address(bad).unwrap_err().code(), "LOADER_UNSAFE", "{bad}");
        }
        std::fs::remove_file(&jar).unwrap();
    }
}
