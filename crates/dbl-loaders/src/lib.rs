//! `dbl-loaders`: mod loaders. Fabric and Quilt publish a version list and, per Minecraft and
//! loader version, a "profile": a version file that `inheritsFrom` the Minecraft version and
//! adds the loader's libraries (Maven coordinates + repository).
//!
//! The profile is saved as `versions/<id>/<id>.json`; the download module then installs the
//! base version and the libraries (see `Installer::install_profile`). Every library needs a
//! SHA1: missing ones are taken from the repository's `.sha1` file before saving.
//!
//! Forge and NeoForge publish an installer instead (see [`LoaderClient::prepare`] and
//! [`LoaderClient::run_installer`]); what comes out is a version file of the same kind.
//!
//! Only the loaders' official servers are used (HTTPS, no redirects).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod install;
mod lists;
mod recipe;
mod steps;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use dbl_core::paths::DataDirs;
use dbl_download::plan::{is_allowed_url, safe_id, safe_relative};
use dbl_download::version::{maven_path, LoaderProfile};
use dbl_download::{Cancel, DownloadError};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

pub use install::LoaderInstaller;
use lists::{parse_forge, parse_neoforge, ForgeList, Kept, NeoForgeList};
use recipe::Servers;

const FABRIC_META: &str = "https://meta.fabricmc.net";
const QUILT_META: &str = "https://meta.quiltmc.org";
const FORGE_FILES: &str = "https://files.minecraftforge.net";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net";
const MOJANG_MAVEN: &str = "https://libraries.minecraft.net";
const MAX_ANSWER: usize = 4 * 1024 * 1024;

/// `fabric`, `quilt`, `forge`, `neo-forge`, as in the instance files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoaderKind {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl LoaderKind {
    /// Forge and NeoForge come as an installer that has to run
    /// ([`LoaderClient::run_installer`]), the others only as a version file
    /// ([`LoaderClient::install_profile`]).
    pub fn has_installer(self) -> bool {
        matches!(self, Self::Forge | Self::NeoForge)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    pub version: String,
    /// No pre-release part (`-beta.1`, `-pre`). Fabric's own `stable` flag marks only its
    /// newest release, so it is not used.
    pub stable: bool,
    /// The one Forge itself recommends for this Minecraft version (not for every one there is).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub recommended: bool,
}

/// Pre-release part of a version (`0.20.0-beta.9` → `beta.9`), build part (`+build.214`) ignored.
fn split_version(v: &str) -> (&str, Option<&str>) {
    let v = v.split_once('+').map_or(v, |(a, _)| a);
    match v.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (v, None),
    }
}

/// Semantic version order: `0.30.2` > `0.30.0` > `0.30.0-beta.2` > `0.30.0-beta.1` > `0.29.9`.
/// The loader servers do not all sort their lists (Quilt does not).
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn numbers(core: &str) -> Vec<u64> {
        core.split('.').map(|p| p.parse().unwrap_or(0)).collect()
    }
    fn ident(a: &str, b: &str) -> Ordering {
        match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        }
    }
    let ((ca, pa), (cb, pb)) = (split_version(a), split_version(b));
    let (mut na, mut nb) = (numbers(ca), numbers(cb));
    let len = na.len().max(nb.len());
    na.resize(len, 0);
    nb.resize(len, 0);
    na.cmp(&nb).then_with(|| match (pa, pb) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            let (xs, ys): (Vec<&str>, Vec<&str>) = (x.split('.').collect(), y.split('.').collect());
            xs.iter().zip(&ys).map(|(p, q)| ident(p, q)).find(|o| o.is_ne()).unwrap_or_else(|| xs.len().cmp(&ys.len()))
        }
    })
}

#[derive(Debug, Error)]
pub enum LoaderError {
    #[error("Keine Verbindung zu {host}.")]
    Network { host: String, detail: String },
    #[error("{host} hat mit HTTP {status} geantwortet.")]
    Http { host: String, status: u16 },
    #[error("Die Antwort des Modloader-Servers ist unverständlich: {0}")]
    Parse(String),
    #[error("Unsichere Angabe abgelehnt: {0}")]
    Unsafe(String),
    #[error("Diese Loader-Version gibt es für Minecraft {minecraft} nicht.")]
    NotAvailable { minecraft: String },
    #[error("Datei-Fehler: {0}")]
    Io(String),
    /// A step of an installer failed, or its result is not the right one.
    #[error("Der Modloader ließ sich nicht einrichten ({step}: {detail}).")]
    Install { step: String, detail: String },
    #[error("Abgebrochen.")]
    Cancelled,
}

impl From<std::io::Error> for LoaderError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<DownloadError> for LoaderError {
    fn from(e: DownloadError) -> Self {
        match e.root() {
            DownloadError::Network { host, detail } => Self::Network { host: host.clone(), detail: detail.clone() },
            DownloadError::Http { host, status } => Self::Http { host: host.clone(), status: *status },
            DownloadError::Cancelled => Self::Cancelled,
            DownloadError::Io { .. } => Self::Io(e.to_string()),
            DownloadError::Unsafe(what) => Self::Unsafe(what.clone()),
            _ => Self::Parse(e.to_string()),
        }
    }
}

impl LoaderError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Network { .. } => "network",
            Self::Http { .. } | Self::Parse(_) => "LOADER_FAILED",
            // Disk full, no rights …: the same text as other file errors before a start.
            Self::Io(_) => "LAUNCH_IO",
            Self::Unsafe(_) => "LOADER_UNSAFE",
            Self::NotAvailable { .. } => "LOADER_NOT_AVAILABLE",
            Self::Install { .. } => "LOADER_INSTALL_FAILED",
            Self::Cancelled => "cancelled",
        }
    }
}

pub type LoaderResult<T> = Result<T, LoaderError>;

/// Version strings that become parts of addresses and folder names.
fn plain(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && !v.contains("..")
        && v.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && v.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// A Minecraft version as instances allow it (also old ones like `1.14 Pre-Release 5`).
fn minecraft_ok(v: &str) -> bool {
    v.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && v.len() <= 64
        && !v.contains("..")
        && v.chars().all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c))
}

/// How each meta server says "not there": Fabric 400, Quilt 404. Any other answer (Fabric's
/// 404 means an unknown address) stays an error.
fn not_found(kind: LoaderKind, status: u16) -> bool {
    match kind {
        LoaderKind::Fabric => status == 400,
        _ => status == 404,
    }
}

/// `fabric-loader-0.20.1-1.21.4`, `quilt-loader-0.20.0-beta.9-1.21.4`, `1.20.1-forge-47.4.32`,
/// `neoforge-21.1.269` (the names the loaders use themselves).
pub fn profile_id(kind: LoaderKind, minecraft: &str, loader: &str) -> String {
    match kind {
        LoaderKind::Fabric => format!("fabric-loader-{loader}-{minecraft}"),
        LoaderKind::Quilt => format!("quilt-loader-{loader}-{minecraft}"),
        LoaderKind::Forge => format!("{minecraft}-forge-{loader}"),
        // The Minecraft version is part of the number.
        LoaderKind::NeoForge => format!("neoforge-{loader}"),
    }
}

pub struct LoaderClient {
    /// Small answers.
    http: Client,
    /// Whole files: they may take their time as long as something comes.
    files: Client,
    fabric: String,
    quilt: String,
    forge_files: String,
    neoforge: String,
    servers: Servers,
    forge_builds: Kept<ForgeList>,
    neoforge_versions: Kept<NeoForgeList>,
}

impl LoaderClient {
    pub fn new() -> LoaderResult<Self> {
        let client = || {
            Client::builder()
                .user_agent(dbl_core::brand::user_agent())
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(10))
        };
        let failed = |e: reqwest::Error| LoaderError::Network { host: "HTTP-Client".into(), detail: e.to_string() };
        Ok(Self {
            http: client().timeout(Duration::from_secs(60)).build().map_err(failed)?,
            files: client().read_timeout(Duration::from_secs(30)).build().map_err(failed)?,
            fabric: FABRIC_META.into(),
            quilt: QUILT_META.into(),
            forge_files: FORGE_FILES.into(),
            neoforge: NEOFORGE_MAVEN.into(),
            servers: Servers { forge: FORGE_MAVEN.into(), mojang: MOJANG_MAVEN.into(), official: true },
            forge_builds: Kept::default(),
            neoforge_versions: Kept::default(),
        })
    }

    /// Local mock server (tests only, feature `test-util`).
    #[cfg(any(test, feature = "test-util"))]
    pub fn for_tests(base: &str) -> Self {
        let b = base.trim_end_matches('/');
        Self {
            http: Client::new(),
            files: Client::new(),
            fabric: format!("{b}/fabric"),
            quilt: format!("{b}/quilt"),
            forge_files: format!("{b}/forge-files"),
            neoforge: format!("{b}/neoforge"),
            servers: Servers { forge: format!("{b}/forge"), mojang: format!("{b}/mojang"), official: false },
            forge_builds: Kept::default(),
            neoforge_versions: Kept::default(),
        }
    }

    async fn get(&self, url: &str, cancel: &Cancel) -> LoaderResult<String> {
        let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
        let net = |e: reqwest::Error| LoaderError::Network { host: host.clone(), detail: e.to_string() };
        let fetch = async {
            let mut resp = self.http.get(url).send().await.map_err(net)?;
            if !resp.status().is_success() {
                return Err(LoaderError::Http { host: host.clone(), status: resp.status().as_u16() });
            }
            let mut body = Vec::new();
            while let Some(chunk) = resp.chunk().await.map_err(net)? {
                if body.len() + chunk.len() > MAX_ANSWER {
                    return Err(LoaderError::Parse("Antwort zu groß".into()));
                }
                body.extend_from_slice(&chunk);
            }
            String::from_utf8(body).map_err(|_| LoaderError::Parse("kein Text".into()))
        };
        tokio::select! {
            _ = cancel.cancelled() => Err(LoaderError::Cancelled),
            r = fetch => r,
        }
    }

    /// Address on the loader's meta server; every part is encoded (`1.14 Pre-Release 5`).
    fn endpoint(&self, kind: LoaderKind, parts: &[&str]) -> LoaderResult<String> {
        let (base, api) = match kind {
            LoaderKind::Fabric => (&self.fabric, "v2"),
            LoaderKind::Quilt => (&self.quilt, "v3"),
            _ => return Err(LoaderError::Parse("hat nur einen Installer".into())),
        };
        let mut url = url::Url::parse(base).map_err(|e| LoaderError::Parse(e.to_string()))?;
        url.path_segments_mut()
            .map_err(|()| LoaderError::Parse("Adresse".into()))?
            .pop_if_empty()
            .extend([api, "versions", "loader"])
            .extend(parts);
        Ok(url.into())
    }

    /// The Forge builds for all Minecraft versions.
    async fn forge_list(&self, cancel: &Cancel) -> LoaderResult<Arc<ForgeList>> {
        let folder = format!("{}/net/minecraftforge/forge", self.forge_files);
        let (list, promotions) = (format!("{folder}/maven-metadata.json"), format!("{folder}/promotions_slim.json"));
        let load = async {
            // Which one is recommended is not worth a long wait.
            let promotions = tokio::time::timeout(Duration::from_secs(10), self.get(&promotions, cancel));
            let (list, promotions) = tokio::join!(self.get(&list, cancel), promotions);
            parse_forge(&list?, promotions.ok().and_then(Result::ok).as_deref())
        };
        tokio::select! {
            () = cancel.cancelled() => Err(LoaderError::Cancelled),
            r = self.forge_builds.get(load) => r,
        }
    }

    /// The NeoForge versions for all Minecraft versions.
    async fn neoforge_list(&self, cancel: &Cancel) -> LoaderResult<Arc<NeoForgeList>> {
        let url = format!("{}/api/maven/versions/releases/net/neoforged/neoforge", self.neoforge);
        let load = async { parse_neoforge(&self.get(&url, cancel).await?) };
        tokio::select! {
            () = cancel.cancelled() => Err(LoaderError::Cancelled),
            r = self.neoforge_versions.get(load) => r,
        }
    }

    /// Loader versions for a Minecraft version, newest first (sorted here).
    pub async fn versions(
        &self,
        kind: LoaderKind,
        minecraft: &str,
        cancel: &Cancel,
    ) -> LoaderResult<Vec<LoaderVersion>> {
        if !minecraft_ok(minecraft) {
            return Err(LoaderError::Unsafe(format!("Version: {minecraft}")));
        }
        match kind {
            LoaderKind::Fabric | LoaderKind::Quilt => {}
            LoaderKind::Forge => {
                let list = self.forge_list(cancel).await?;
                return Ok(list.get(minecraft).into_iter().flatten().map(|b| b.shown.clone()).collect());
            }
            LoaderKind::NeoForge => {
                return Ok(self.neoforge_list(cancel).await?.get(minecraft).cloned().unwrap_or_default());
            }
        }
        let url = self.endpoint(kind, &[minecraft])?;
        let text = match self.get(&url, cancel).await {
            // No loader for this Minecraft version.
            Err(LoaderError::Http { status, .. }) if not_found(kind, status) => return Ok(Vec::new()),
            other => other?,
        };
        let list: Value = serde_json::from_str(&text).map_err(|e| LoaderError::Parse(e.to_string()))?;
        let mut out = Vec::new();
        for item in list.as_array().into_iter().flatten() {
            let Some(version) = item.get("loader").and_then(|l| l.get("version")).and_then(Value::as_str) else {
                continue;
            };
            if !plain(version) || out.iter().any(|v: &LoaderVersion| v.version == version) {
                continue;
            }
            let stable = split_version(version).1.is_none();
            out.push(LoaderVersion { version: version.to_string(), stable, recommended: false });
        }
        out.sort_by(|a, b| compare_versions(&b.version, &a.version));
        Ok(out)
    }

    /// Fabric and Quilt: saves the profile for `minecraft` + `loader` (with a SHA1 for every
    /// library) and returns its version id. Already saved: nothing is loaded (works without
    /// internet).
    pub async fn install_profile(
        &self,
        dirs: &DataDirs,
        kind: LoaderKind,
        minecraft: &str,
        loader: &str,
        cancel: &Cancel,
    ) -> LoaderResult<String> {
        if !minecraft_ok(minecraft) || !plain(loader) {
            return Err(LoaderError::Unsafe(format!("Version: {minecraft} / {loader}")));
        }
        let id = profile_id(kind, minecraft, loader);
        let id = safe_id(&id).map_err(|e| LoaderError::Unsafe(e.to_string()))?.to_string();
        let path = dirs.versions().join(&id).join(format!("{id}.json"));
        // Saved before and still complete: nothing is loaded (works without internet). A stale
        // or changed file (other version, a library without checksum, a foreign server) is
        // loaded again.
        if let Some(saved) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            if self.check(&saved, &id, minecraft).is_ok_and(|missing| missing.is_empty()) {
                return Ok(id);
            }
        }
        let url = self.endpoint(kind, &[minecraft, loader, "profile", "json"])?;
        let text = match self.get(&url, cancel).await {
            // This loader version does not exist for this Minecraft version.
            Err(LoaderError::Http { status, .. }) if not_found(kind, status) => {
                return Err(LoaderError::NotAvailable { minecraft: minecraft.to_string() })
            }
            other => other?,
        };
        let mut profile: Value = serde_json::from_str(&text).map_err(|e| LoaderError::Parse(e.to_string()))?;
        let missing = self.check(&profile, &id, minecraft)?;
        let libs = profile
            .get_mut("libraries")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| LoaderError::Parse("keine Bibliotheken".into()))?;
        for (i, file) in missing {
            let text = self.get(&format!("{file}.sha1"), cancel).await?;
            // `<hash>` or `<hash>  <file>`
            let sha1 = text.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
            if !is_sha1(&sha1) {
                return Err(LoaderError::Parse(format!("keine Prüfsumme für {file}")));
            }
            if let Some(obj) = libs.get_mut(i).and_then(Value::as_object_mut) {
                obj.insert("sha1".into(), Value::String(sha1));
            }
        }
        let json = serde_json::to_string_pretty(&profile).map_err(|e| LoaderError::Parse(e.to_string()))?;
        write_atomic(&path, json.as_bytes()).map_err(|e| LoaderError::Io(e.to_string()))?;
        Ok(id)
    }

    /// Deletes a saved profile, so the next install fetches it again (after a file of it
    /// arrived with a wrong checksum: the saved checksum itself may be wrong).
    pub fn forget_profile(dirs: &DataDirs, kind: LoaderKind, minecraft: &str, loader: &str) {
        let id = profile_id(kind, minecraft, loader);
        if let Ok(id) = safe_id(&id) {
            let _ = std::fs::remove_file(dirs.versions().join(id).join(format!("{id}.json")));
        }
    }

    /// Checks a profile (id, base version, every library: safe path, allowed server) and
    /// returns the libraries still without checksum: index and file address.
    fn check(&self, profile: &Value, id: &str, minecraft: &str) -> LoaderResult<Vec<(usize, String)>> {
        let parsed = LoaderProfile::parse(&profile.to_string()).map_err(|e| LoaderError::Parse(e.to_string()))?;
        if parsed.id != id || parsed.inherits_from != minecraft {
            return Err(LoaderError::Unsafe("Profil gehört zu einer anderen Version".into()));
        }
        let libs = profile
            .get("libraries")
            .and_then(Value::as_array)
            .ok_or_else(|| LoaderError::Parse("keine Bibliotheken".into()))?;
        let mut missing = Vec::new();
        for (i, lib) in libs.iter().enumerate() {
            let name = lib.get("name").and_then(Value::as_str).unwrap_or_default();
            let base = lib.get("url").and_then(Value::as_str).unwrap_or_default().trim_end_matches('/');
            let rel = maven_path(name)
                .filter(|r| safe_relative(r).is_ok())
                .ok_or_else(|| LoaderError::Unsafe(format!("Bibliothek: {name}")))?;
            let file = format!("{base}/{rel}");
            if self.servers.official && !is_allowed_url(&file) {
                return Err(LoaderError::Unsafe(format!("Bibliothek nicht von einem offiziellen Server: {name}")));
            }
            if !lib.get("sha1").and_then(Value::as_str).is_some_and(is_sha1) {
                missing.push((i, file));
            }
        }
        Ok(missing)
    }
}

fn is_sha1(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Where a file is written before it gets its name.
fn part_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = part_of(path);
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_plain_versions() {
        assert_eq!(profile_id(LoaderKind::Fabric, "1.21.4", "0.20.1"), "fabric-loader-0.20.1-1.21.4");
        assert_eq!(profile_id(LoaderKind::Quilt, "1.21.4", "0.20.0-beta.9"), "quilt-loader-0.20.0-beta.9-1.21.4");
        assert_eq!(profile_id(LoaderKind::Forge, "1.20.1", "47.4.32"), "1.20.1-forge-47.4.32");
        assert_eq!(profile_id(LoaderKind::NeoForge, "1.21.1", "21.1.269"), "neoforge-21.1.269");
        assert!(plain("0.17.5+mixin.0.8.7") && plain("1.21.5-pre1"));
        assert!(!plain("../x") && !plain("a/b") && !plain("") && !plain("1.21?x=1"));
        assert!(minecraft_ok("1.14 Pre-Release 5") && minecraft_ok("26.4.1") && minecraft_ok("25w14a"));
        assert!(!minecraft_ok("../x") && !minecraft_ok("1.21/x") && !minecraft_ok(" 1.21") && !minecraft_ok("1.21?x"));
    }

    #[test]
    fn addresses_are_encoded() {
        let c = LoaderClient::new().unwrap();
        assert_eq!(
            c.endpoint(LoaderKind::Fabric, &["1.14 Pre-Release 5"]).unwrap(),
            "https://meta.fabricmc.net/v2/versions/loader/1.14%20Pre-Release%205"
        );
        assert_eq!(
            c.endpoint(LoaderKind::Quilt, &["1.21.4", "0.30.0-beta.2", "profile", "json"]).unwrap(),
            "https://meta.quiltmc.org/v3/versions/loader/1.21.4/0.30.0-beta.2/profile/json"
        );
        let t = LoaderClient::for_tests("http://127.0.0.1:9/");
        assert_eq!(
            t.endpoint(LoaderKind::Fabric, &["1.21.4"]).unwrap(),
            "http://127.0.0.1:9/fabric/v2/versions/loader/1.21.4"
        );
        assert!(not_found(LoaderKind::Fabric, 400) && !not_found(LoaderKind::Fabric, 404));
        assert!(not_found(LoaderKind::Quilt, 404) && !not_found(LoaderKind::Quilt, 400));
    }

    #[test]
    fn versions_sort_like_semver() {
        let mut v = vec![
            "0.20.0-beta.9",
            "0.20.0-beta.10",
            "0.24.0",
            "0.20.0",
            "0.30.2",
            "0.30.0-beta.2",
            "0.30.0",
            "0.10.6+build.214",
            "0.9.3+build.207",
            "0.30.0-rc",
            "0.30.0-beta",
        ];
        v.sort_by(|a, b| compare_versions(b, a));
        assert_eq!(
            v,
            [
                "0.30.2",
                "0.30.0",
                "0.30.0-rc",
                "0.30.0-beta.2",
                "0.30.0-beta",
                "0.24.0",
                "0.20.0",
                "0.20.0-beta.10",
                "0.20.0-beta.9",
                "0.10.6+build.214",
                "0.9.3+build.207"
            ]
        );
        assert_eq!(compare_versions("1.0", "1.0.0"), std::cmp::Ordering::Equal);
    }
}
