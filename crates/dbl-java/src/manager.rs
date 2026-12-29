//! "Make sure Java X is ready": installed runtime → Mojang → Adoptium.
//!
//! Layout below the data folder:
//! ```text
//! java/mojang/<platform>/<component>/        Mojang runtime (+ .dbl-runtime.json)
//! java/adoptium/<major>-<os>-<arch>/         Temurin from Adoptium (+ .dbl-runtime.json)
//! cache/java/                                index, manifests, downloaded archives
//! ```

use std::path::{Path, PathBuf};

use dbl_core::paths::DataDirs;
use dbl_download::{Cancel, Downloader, Options, Os, Progress, Task};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::platform::{adoptium_platform, component_for_major, java_binary_names, mojang_platform};
use crate::{adoptium, archive, mojang, probe, JavaError, JavaResult};

const MARKER: &str = ".dbl-runtime.json";

/// What a Minecraft version asks for (from `javaVersion` in its version file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaRequirement {
    /// Mojang component, e.g. `java-runtime-epsilon`; `None` → derived from the major version.
    pub component: Option<String>,
    pub major: u32,
}

impl JavaRequirement {
    /// Very old versions have no `javaVersion`: they run on Java 8.
    pub fn from_version_json(java: Option<&dbl_download::version::JavaVersion>) -> Self {
        match java {
            Some(j) => Self { component: Some(j.component.clone()), major: j.major_version },
            None => Self { component: None, major: 8 },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuntimeSource {
    Mojang { component: String },
    Adoptium,
    System,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaRuntime {
    pub major: u32,
    pub version: String,
    pub source: RuntimeSource,
    /// The `java` binary (for checks).
    pub java: PathBuf,
    /// Windows: `javaw.exe` (starts the game without a console window).
    pub javaw: Option<PathBuf>,
}

impl JavaRuntime {
    /// The binary to start the game with.
    pub fn launch_binary(&self) -> &Path {
        self.javaw.as_deref().unwrap_or(&self.java)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Marker {
    format: u32,
    major: u32,
    version: String,
    source: RuntimeSource,
    /// Path of the java binary relative to the runtime folder.
    java: PathBuf,
    javaw: Option<PathBuf>,
}

#[derive(Clone)]
pub struct JavaManager {
    mojang_http: Client,
    adoptium_http: Client,
    dirs: DataDirs,
    os: Os,
    index_url: String,
    adoptium_api: String,
    official_only: bool,
}

impl JavaManager {
    pub fn new(dirs: DataDirs) -> JavaResult<Self> {
        Ok(Self {
            mojang_http: Downloader::default_client(true)?,
            adoptium_http: Downloader::client_for_hosts(adoptium::HOSTS)?,
            dirs,
            os: Os::current(),
            index_url: mojang::INDEX_URL.into(),
            adoptium_api: adoptium::API.into(),
            official_only: true,
        })
    }

    /// Everything from a local mock server (tests only, feature `test-util`).
    #[cfg(any(test, feature = "test-util"))]
    pub fn for_tests(dirs: DataDirs, base: &str, os: Os) -> JavaResult<Self> {
        let http = Downloader::default_client(false)?;
        Ok(Self {
            mojang_http: http.clone(),
            adoptium_http: http,
            dirs,
            os,
            index_url: format!("{}/java/all.json", base.trim_end_matches('/')),
            adoptium_api: format!("{}/adoptium", base.trim_end_matches('/')),
            official_only: false,
        })
    }

    /// The same manager for another system, e.g. Intel Java on Apple Silicon (Rosetta) for
    /// Minecraft versions without ARM libraries.
    pub fn for_os(&self, os: Os) -> Self {
        Self { os, ..self.clone() }
    }

    fn java_root(&self) -> PathBuf {
        self.dirs.java()
    }

    fn cache(&self) -> PathBuf {
        self.dirs.cache().join("java")
    }

    fn mojang_dir(&self, platform: &str, component: &str) -> JavaResult<PathBuf> {
        let ok = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !ok(platform) || !ok(component) {
            return Err(JavaError::Unsafe(format!("ungültiger Name: {platform}/{component}")));
        }
        Ok(self.java_root().join("mojang").join(platform).join(component))
    }

    fn adoptium_dir(&self, major: u32, os: &str, arch: &str) -> PathBuf {
        self.java_root().join("adoptium").join(format!("{major}-{os}-{arch}"))
    }

    /// Runtimes installed by this launcher (no network).
    pub fn installed(&self) -> Vec<JavaRuntime> {
        let mut out = Vec::new();
        for kind in ["mojang", "adoptium"] {
            let base = self.java_root().join(kind);
            let dirs: Vec<PathBuf> = if kind == "mojang" {
                read_dirs(&base).into_iter().flat_map(|p| read_dirs(&p)).collect()
            } else {
                read_dirs(&base)
            };
            out.extend(dirs.iter().filter_map(|d| read_marker(d)));
        }
        out.sort_by_key(|r| std::cmp::Reverse(r.major));
        out
    }

    /// Makes sure a matching Java exists and returns it.
    ///
    /// With `verify` (what "Install / Repair" uses) a Mojang runtime is checked file by file and
    /// repaired, an Adoptium runtime is run once; Mojang is preferred whenever it has the runtime.
    /// Without `verify` an installed runtime is used straight away, without network.
    pub async fn ensure(
        &self,
        req: &JavaRequirement,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
        verify: bool,
    ) -> JavaResult<JavaRuntime> {
        let first = req.component.clone().unwrap_or_else(|| component_for_major(req.major).to_string());
        let mut choices = vec![(first, req.major)];
        // Java 16 (Minecraft 1.17) is missing in places (e.g. Apple Silicon); 17 runs it as well.
        if req.major == 16 {
            choices.push(("java-runtime-gamma".to_string(), 17));
        }
        // The next choice is tried when this one is not available or only failed for network
        // reasons (e.g. offline, but Java 17 is installed already). The first real error is reported.
        let mut first_err = None;
        for (component, major) in &choices {
            match self.ensure_one(component, *major, opts.clone(), progress.clone(), cancel.clone(), verify).await {
                Ok(rt) => return Ok(rt),
                Err(e) if matches!(e.code(), "JAVA_UNAVAILABLE" | "NETWORK_OFFLINE" | "JAVA_DOWNLOAD_FAILED") => {
                    if first_err.as_ref().is_none_or(|f: &JavaError| f.code() == "JAVA_UNAVAILABLE") {
                        first_err = Some(e);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Err(first_err.unwrap_or(JavaError::Unavailable { major: req.major }))
    }

    async fn ensure_one(
        &self,
        component: &str,
        major: u32,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
        verify: bool,
    ) -> JavaResult<JavaRuntime> {
        let platform = mojang_platform(&self.os);
        let mojang_dir = match platform {
            Some(p) => Some(self.mojang_dir(p, component)?),
            None => None,
        };
        if !verify {
            if let Some(rt) = mojang_dir.as_deref().and_then(read_marker) {
                return Ok(rt);
            }
            if let Some(rt) = self.installed_adoptium(major, false).await {
                return Ok(rt);
            }
        }

        if let Some(p) = platform {
            match self.index(&cancel).await {
                Ok(index) => {
                    if let Some(entry) = mojang::find(&index, p, component) {
                        let rt = self.install_mojang((p, component), entry, major, opts, progress, cancel).await?;
                        // An earlier Adoptium fallback for this version is no longer needed.
                        for (o, a) in self.adoptium_candidates(major) {
                            let _ = std::fs::remove_dir_all(self.adoptium_dir(major, o, a));
                        }
                        return Ok(rt);
                    }
                }
                Err(e) if e.code() == "CANCELLED" => return Err(e),
                // No list from Mojang (offline, no saved copy): an installed runtime is better than
                // nothing; otherwise try Adoptium, but report Mojang's error if that fails the same way.
                Err(mojang_err) => {
                    if let Some(rt) = mojang_dir.as_deref().and_then(read_marker) {
                        return Ok(rt);
                    }
                    return match self.adoptium(major, verify, opts, progress, cancel).await {
                        Err(e) if matches!(e.code(), "NETWORK_OFFLINE" | "JAVA_UNAVAILABLE") => Err(mojang_err),
                        other => other,
                    };
                }
            }
        }
        self.adoptium(major, verify, opts, progress, cancel).await
    }

    /// An Adoptium runtime already installed for this major version (with `verify`: run once).
    async fn installed_adoptium(&self, major: u32, verify: bool) -> Option<JavaRuntime> {
        for (o, a) in self.adoptium_candidates(major) {
            if let Some(rt) = read_marker(&self.adoptium_dir(major, o, a)) {
                if !verify || probe::probe(&rt.java).await.is_ok_and(|i| i.major == rt.major) {
                    return Some(rt);
                }
            }
        }
        None
    }

    async fn adoptium(
        &self,
        major: u32,
        verify: bool,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
    ) -> JavaResult<JavaRuntime> {
        if let Some(rt) = self.installed_adoptium(major, verify).await {
            return Ok(rt);
        }
        self.install_adoptium(major, opts, progress, cancel).await
    }

    /// Adoptium platforms to try, native first.
    /// - Java 8 has no Apple Silicon build: then the Intel one (runs through Rosetta).
    /// - Windows on ARM runs x64 programs too: used where there is no ARM build (Java 8, 16, 17).
    fn adoptium_candidates(&self, major: u32) -> Vec<(&'static str, &'static str)> {
        let Some(native) = adoptium_platform(&self.os) else { return Vec::new() };
        let mut v = vec![native];
        if native == ("mac", "aarch64") && major <= 8 {
            v.push(("mac", "x64"));
        }
        if native == ("windows", "aarch64") {
            v.push(("windows", "x64"));
        }
        v
    }

    /// A small JSON answer (at most 32 MB), cancellable.
    async fn get_text(&self, http: &Client, url: &str, cancel: &Cancel) -> JavaResult<String> {
        tokio::select! {
            _ = cancel.cancelled() => Err(JavaError::Cancelled),
            r = fetch_text(http, url) => r,
        }
    }

    /// Mojang's runtime index; without internet the last saved copy.
    async fn index(&self, cancel: &Cancel) -> JavaResult<mojang::RuntimeIndex> {
        let cache = self.cache().join("all.json");
        match self
            .get_text(&self.mojang_http, &self.index_url, cancel)
            .await
            .and_then(|t| mojang::parse_index(&t).map(|i| (i, t)))
        {
            Ok((index, text)) => {
                let _ = std::fs::create_dir_all(self.cache());
                let _ = std::fs::write(&cache, text);
                Ok(index)
            }
            Err(e) if e.code() == "CANCELLED" => Err(e),
            Err(e) => match std::fs::read_to_string(&cache) {
                Ok(t) => mojang::parse_index(&t),
                Err(_) => Err(e),
            },
        }
    }

    async fn install_mojang(
        &self,
        (platform, component): (&str, &str),
        entry: &mojang::IndexEntry,
        major: u32,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
    ) -> JavaResult<JavaRuntime> {
        if self.official_only && !dbl_download::plan::is_official_url(&entry.manifest.url) {
            return Err(JavaError::Unsafe("Java-Liste zeigt auf keinen offiziellen Mojang-Server".into()));
        }
        let manifest_path = self.cache().join(format!("{platform}-{component}.json"));
        let sha1 =
            dbl_core::paths::normalize_sha1(&entry.manifest.sha1).map_err(|e| JavaError::Unsafe(e.to_string()))?;
        let (tx, _rx) = watch::channel(Progress::default());
        Downloader::new(self.mojang_http.clone())
            .run(
                vec![Task::new(&entry.manifest.url, &manifest_path, Some(sha1), Some(entry.manifest.size))],
                Options::default(),
                tx,
                cancel.clone(),
            )
            .await?;
        let manifest =
            mojang::parse_manifest(&std::fs::read_to_string(&manifest_path).map_err(|e| JavaError::io(&e))?)?;

        let root = self.mojang_dir(platform, component)?;
        // Until everything is in place, the old marker must not vouch for a half-repaired folder.
        let _ = std::fs::remove_file(root.join(MARKER));
        let plan = mojang::plan(&manifest, &root, self.official_only)?;
        mojang::clear_stray_links(&root, &plan)?;
        Downloader::new(self.mojang_http.clone()).run(plan.tasks.clone(), opts, progress, cancel).await?;
        let r = root.clone();
        tokio::task::spawn_blocking(move || mojang::finish(&r, &plan))
            .await
            .map_err(|e| JavaError::Io(e.to_string()))??;

        let source = RuntimeSource::Mojang { component: component.to_string() };
        self.finish_runtime(&root, source, major).await
    }

    async fn install_adoptium(
        &self,
        major: u32,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
    ) -> JavaResult<JavaRuntime> {
        for (os, arch) in self.adoptium_candidates(major) {
            for image in ["jre", "jdk"] {
                let url = adoptium::assets_url(&self.adoptium_api, major, os, arch, image);
                let releases = match self.get_text(&self.adoptium_http, &url, &cancel).await {
                    Ok(t) => adoptium::parse_releases(&t)?,
                    Err(JavaError::Http { status: 404, .. }) => continue,
                    Err(e) => return Err(e),
                };
                let Some(release) = releases.into_iter().next() else { continue };
                let pkg = &release.binary.package;
                if self.official_only && !adoptium::is_allowed_url(&pkg.link) {
                    return Err(JavaError::Unsafe("Adoptium-Link zeigt auf einen fremden Server".into()));
                }
                let archive_path = self.cache().join(&pkg.name);
                let task = Task::new(&pkg.link, &archive_path, None, Some(pkg.size)).with_sha256(&pkg.checksum);
                Downloader::new(self.adoptium_http.clone())
                    .run(vec![task], opts.clone(), progress.clone(), cancel.clone())
                    .await?;

                let final_dir = self.adoptium_dir(major, os, arch);
                let tmp = final_dir.with_extension("tmp");
                let (a, t, f) = (archive_path.clone(), tmp.clone(), final_dir.clone());
                tokio::task::spawn_blocking(move || -> JavaResult<()> {
                    let _ = std::fs::remove_dir_all(&t);
                    archive::unpack(&a, &t)?;
                    let _ = std::fs::remove_dir_all(&f);
                    std::fs::rename(&t, &f).map_err(|e| JavaError::io(&e))?;
                    let _ = std::fs::remove_file(&a); // archive no longer needed
                    Ok(())
                })
                .await
                .map_err(|e| JavaError::Io(e.to_string()))??;
                return self.finish_runtime(&final_dir, RuntimeSource::Adoptium, major).await;
            }
        }
        Err(JavaError::Unavailable { major })
    }

    /// Finds the binary, checks it runs and is the expected major version, writes the marker.
    /// The version shown is the one Java reports itself.
    async fn finish_runtime(&self, root: &Path, source: RuntimeSource, major: u32) -> JavaResult<JavaRuntime> {
        let (java_name, javaw_name) = java_binary_names(&self.os);
        let java = find_binary(root, java_name).ok_or_else(|| JavaError::Broken("kein java im Paket".into()))?;
        let javaw = javaw_name.and_then(|n| find_binary(root, n));
        // The binary must really be in this folder (not reached through a link to elsewhere).
        for b in std::iter::once(&java).chain(javaw.as_ref()) {
            if !really_inside(root, b) {
                return Err(JavaError::Unsafe(format!("Java liegt außerhalb des Ordners: {}", b.display())));
            }
        }
        let info = probe::probe(&java).await?;
        if info.major != major {
            return Err(JavaError::Broken(format!("Java {} statt {major} erhalten", info.major)));
        }
        let rel = |p: &Path| p.strip_prefix(root).map(Path::to_path_buf).unwrap_or_else(|_| p.to_path_buf());
        let marker = Marker {
            format: 1,
            major: info.major,
            version: info.version.clone(),
            source: source.clone(),
            java: rel(&java),
            javaw: javaw.as_deref().map(rel),
        };
        let json = serde_json::to_string_pretty(&marker).map_err(|e| JavaError::Io(e.to_string()))?;
        std::fs::write(root.join(MARKER), json).map_err(|e| JavaError::io(&e))?;
        Ok(JavaRuntime { major: info.major, version: info.version, source, java, javaw })
    }
}

fn read_dirs(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

/// A runtime folder with a valid marker whose binary still exists.
fn read_marker(root: &Path) -> Option<JavaRuntime> {
    let m: Marker = serde_json::from_str(&std::fs::read_to_string(root.join(MARKER)).ok()?).ok()?;
    let safe = |p: &Path| p.components().all(|c| matches!(c, std::path::Component::Normal(_)));
    if !safe(&m.java) || m.javaw.as_deref().is_some_and(|p| !safe(p)) {
        return None;
    }
    let java = root.join(&m.java);
    (java.is_file() && really_inside(root, &java)).then(|| JavaRuntime {
        major: m.major,
        version: m.version,
        source: m.source,
        java,
        javaw: m.javaw.map(|p| root.join(p)).filter(|p| p.is_file() && really_inside(root, p)),
    })
}

/// Is `path`, with all links resolved, inside `root`?
fn really_inside(root: &Path, path: &Path) -> bool {
    match (std::fs::canonicalize(root), std::fs::canonicalize(path)) {
        (Ok(r), Ok(p)) => p.starts_with(r),
        _ => false,
    }
}

async fn fetch_text(http: &Client, url: &str) -> JavaResult<String> {
    const MAX: usize = 32 * 1024 * 1024;
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    let net = |e: reqwest::Error| JavaError::Network { host: host.clone(), detail: e.to_string() };
    let mut resp = http.get(url).send().await.map_err(net)?;
    if !resp.status().is_success() {
        return Err(JavaError::Http { host: host.clone(), status: resp.status().as_u16() });
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(net)? {
        if body.len() + chunk.len() > MAX {
            return Err(JavaError::Parse { source_name: "Java-Liste", detail: "Antwort zu groß".into() });
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| JavaError::Parse { source_name: "Java-Liste", detail: "kein UTF-8".into() })
}

/// `…/bin/<name>` within a few levels (archives have a top folder, macOS `Contents/Home`).
fn find_binary(root: &Path, name: &str) -> Option<PathBuf> {
    fn walk(dir: &Path, name: &str, depth: u32, best: &mut Option<PathBuf>) {
        if depth > 5 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                walk(&p, name, depth + 1, best);
            } else if p.file_name().is_some_and(|n| n == name)
                && p.parent().and_then(Path::file_name).is_some_and(|d| d == "bin")
            {
                let shorter = best.as_ref().is_none_or(|b| p.components().count() < b.components().count());
                if shorter {
                    *best = Some(p);
                }
            }
        }
    }
    let mut best = None;
    walk(root, name, 0, &mut best);
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirement_from_version_file() {
        assert_eq!(JavaRequirement::from_version_json(None), JavaRequirement { component: None, major: 8 });
        let j = dbl_download::version::JavaVersion { component: "java-runtime-delta".into(), major_version: 21 };
        assert_eq!(JavaRequirement::from_version_json(Some(&j)).major, 21);
    }

    #[test]
    fn finds_the_shortest_bin_java() {
        let root = std::env::temp_dir().join(format!("dbl-findbin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("jdk-21/bin")).unwrap();
        std::fs::create_dir_all(root.join("jdk-21/lib/other/bin")).unwrap();
        std::fs::write(root.join("jdk-21/bin/java"), "").unwrap();
        std::fs::write(root.join("jdk-21/lib/other/bin/java"), "").unwrap();
        assert_eq!(find_binary(&root, "java"), Some(root.join("jdk-21/bin/java")));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
