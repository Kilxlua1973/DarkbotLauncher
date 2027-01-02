//! Modpacks in Modrinth's format (`.mrpack`): a zip with a list of files and the pack's own settings.
//! Nothing in it may write outside of the new profile, and nothing is loaded from other servers than
//! the four the format allows.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use dbl_core::instance::Loader;
use dbl_download::Task;
use serde::Deserialize;
use zip::ZipArchive;

use crate::{clean, names, ContentError, ContentResult};

const INDEX: &str = "modrinth.index.json";
/// Servers files may come from: the ones the format names.
pub const HOSTS: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];
/// To these GitHub and GitLab forward downloads.
pub const REDIRECTS: &[&str] = &["cdn.modrinth.com", "github.com", "githubusercontent.com", "gitlab.com"];

const MAX_FILES: usize = 5_000;
const MAX_ENTRIES: usize = 100_000;
const MAX_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// One entry of the zip may unpack to this many times its size (plus 1 MB).
const MAX_RATIO: u64 = 200;

pub fn is_allowed(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && u.host_str().is_some_and(|h| HOSTS.contains(&h))
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    format_version: u32,
    game: String,
    #[serde(default)]
    version_id: String,
    name: String,
    #[serde(default)]
    summary: Option<String>,
    files: Vec<IndexFile>,
    dependencies: std::collections::HashMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexFile {
    path: String,
    hashes: IndexHashes,
    #[serde(default)]
    env: Option<Env>,
    downloads: Vec<String>,
    #[serde(default)]
    file_size: Option<u64>,
}

#[derive(Deserialize)]
struct IndexHashes {
    #[serde(default)]
    sha1: Option<String>,
    sha512: String,
}

#[derive(Deserialize)]
struct Env {
    #[serde(default)]
    client: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFile {
    /// Below the game folder.
    pub path: PathBuf,
    pub urls: Vec<String>,
    pub sha1: Option<String>,
    pub sha512: String,
    pub size: Option<u64>,
}

/// A checked modpack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    pub name: String,
    pub version: String,
    pub summary: Option<String>,
    pub minecraft: String,
    pub loader: Loader,
    pub files: Vec<PackFile>,
    /// Space its files need, as far as the pack tells.
    pub bytes: u64,
}

fn bad(why: impl std::fmt::Display) -> ContentError {
    ContentError::BadPack(why.to_string())
}

fn open(path: &Path) -> ContentResult<ZipArchive<BufReader<File>>> {
    ZipArchive::new(BufReader::new(File::open(path)?)).map_err(bad)
}

/// Is this file a modpack (and not, for example, a profile exported here)?
pub fn is_pack(path: &Path) -> bool {
    open(path).is_ok_and(|mut z| z.by_name(INDEX).is_ok())
}

/// Reads and checks a modpack. Nothing is written yet.
pub fn read(path: &Path) -> ContentResult<Pack> {
    let mut zip = open(path)?;
    if zip.len() > MAX_ENTRIES {
        return Err(bad("zu viele Dateien"));
    }
    let mut unpacked: u64 = 0;
    for i in 0..zip.len() {
        let e = zip.by_index_raw(i).map_err(bad)?;
        if e.size() > e.compressed_size().saturating_mul(MAX_RATIO).saturating_add(1024 * 1024) {
            return Err(bad("verdächtig stark gepackt"));
        }
        unpacked = unpacked.saturating_add(e.size());
    }
    let mut text = Vec::new();
    zip.by_name(INDEX)
        .map_err(|_| bad("die Liste der Dateien fehlt"))?
        .take(32 * 1024 * 1024)
        .read_to_end(&mut text)?;
    let index: Index = serde_json::from_slice(&text).map_err(bad)?;
    if index.format_version != 1 || index.game != "minecraft" {
        return Err(bad("dieses Format kennt der Launcher nicht"));
    }
    let minecraft = index.dependencies.get("minecraft").cloned().ok_or_else(|| bad("die Minecraft-Version fehlt"))?;
    let mut loaders = index.dependencies.iter().filter_map(|(key, version)| {
        let version = version.clone();
        match key.as_str() {
            "fabric-loader" => Some(Loader::Fabric { version }),
            "quilt-loader" => Some(Loader::Quilt { version }),
            "forge" => Some(Loader::Forge { version }),
            "neoforge" | "neo-forge" => Some(Loader::NeoForge { version }),
            _ => None,
        }
    });
    let loader = loaders.next().unwrap_or(Loader::Vanilla);
    if loaders.next().is_some() {
        return Err(bad("es verlangt zwei Modloader"));
    }
    if index.files.len() > MAX_FILES {
        return Err(bad("zu viele Dateien"));
    }
    let mut files = Vec::new();
    let mut seen: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for f in index.files {
        if f.env.as_ref().and_then(|e| e.client.as_deref()) == Some("unsupported") {
            continue;
        }
        let path = names::inside(&f.path).ok_or_else(|| bad(format!("unsicherer Pfad „{}“", clean(&f.path, 80))))?;
        let hex = |h: &str, n: usize| h.len() == n && h.bytes().all(|b| b.is_ascii_hexdigit());
        if !hex(&f.hashes.sha512, 128) || f.hashes.sha1.as_deref().is_some_and(|h| !hex(h, 40)) {
            return Err(bad(format!("ohne Prüfsumme: „{}“", clean(&f.path, 80))));
        }
        if f.downloads.is_empty() || !f.downloads.iter().all(|u| is_allowed(u)) {
            return Err(bad(format!("„{}“ kommt nicht von einer erlaubten Quelle", clean(&f.path, 80))));
        }
        // Some packs list the same file twice: once is enough. Two different files for one place would be
        // loaded into each other.
        if let Some(before) = seen.insert(f.path.to_lowercase(), f.hashes.sha512.to_lowercase()) {
            if before == f.hashes.sha512.to_lowercase() {
                continue;
            }
            return Err(bad(format!("„{}“ steht zweimal mit verschiedenem Inhalt darin", clean(&f.path, 80))));
        }
        unpacked = unpacked.saturating_add(f.file_size.unwrap_or(0));
        files.push(PackFile {
            path,
            urls: f.downloads,
            sha1: f.hashes.sha1,
            sha512: f.hashes.sha512,
            size: f.file_size,
        });
    }
    if unpacked > MAX_BYTES {
        return Err(bad("zu groß"));
    }
    Ok(Pack {
        name: Some(clean(&index.name, 64)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Modpack".into()),
        version: clean(&index.version_id, 60),
        summary: index.summary.map(|s| clean(&s, 300)).filter(|s| !s.is_empty()),
        minecraft,
        loader,
        files,
        bytes: unpacked,
    })
}

impl Pack {
    /// The downloads into a new game folder.
    pub fn tasks(&self, game_dir: &Path) -> Vec<Task> {
        self.files
            .iter()
            .map(|f| {
                let mut t = Task::new(String::new(), game_dir.join(&f.path), f.sha1.clone(), f.size)
                    .with_sha512(f.sha512.clone());
                t.urls.clone_from(&f.urls);
                t
            })
            .collect()
    }
}

/// Writes the pack's own files (settings, resource packs …) into the new game folder: first the
/// general ones, then those for players, which may replace them.
pub fn unpack(path: &Path, game_dir: &Path) -> ContentResult<usize> {
    let mut zip = open(path)?;
    let mut written = 0;
    let mut bytes: u64 = 0;
    for folder in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let entry = zip.by_index(i).map_err(bad)?;
            let name = entry.name().map_err(bad)?.into_owned();
            let Some(rel) = name.strip_prefix(folder).filter(|r| !r.is_empty()) else { continue };
            // Links are never created: they could lead anywhere.
            if entry.unix_mode().is_some_and(|m| m & 0o170_000 == 0o120_000) {
                continue;
            }
            let rel = names::inside(rel.trim_end_matches('/'))
                .ok_or_else(|| bad(format!("unsicherer Pfad „{}“", clean(&name, 80))))?;
            let out = game_dir.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out)?;
                continue;
            }
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let left = MAX_BYTES.saturating_sub(bytes);
            bytes += std::io::copy(&mut entry.take(left + 1), &mut File::create(&out)?).map_err(bad)?;
            if bytes > MAX_BYTES {
                return Err(bad("zu groß"));
            }
            written += 1;
        }
    }
    Ok(written)
}
