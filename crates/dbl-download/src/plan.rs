//! Aus einer Versionsdatei die Liste der zu ladenden Dateien machen.
//!
//! Sicherheit: Die Pfade kommen aus dem Netz. Jeder Pfad wird geprüft, damit nichts
//! außerhalb des Datenordners landet (`../`, absolute Pfade, Laufwerke), und alle Adressen
//! müssen offizielle Mojang-Server über HTTPS sein.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use dbl_core::paths::{is_safe_file_name, normalize_sha1, DataDirs};

use crate::assets::AssetIndex;
use crate::engine::Task;
use crate::rules::{allowed, Os};
use crate::version::{maven_path, Artifact, Library, VersionJson};
use crate::{DownloadError, DownloadResult};

/// Offizielle Mojang-Server (nur dorthin dürfen Spieldatei-Downloads gehen).
const OFFICIAL_HOSTS: [&str; 2] = [".mojang.com", ".minecraft.net"];

/// Welche Adressen erlaubt sind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlPolicy {
    /// Nur offizielle Mojang-Server über HTTPS (immer im Launcher).
    Official,
    /// Jede Adresse: NUR für Tests mit einem lokalen Testserver.
    AnyForTests,
}

/// Was für eine Version zu laden ist.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct InstallPlan {
    pub tasks: Vec<Task>,
    /// Native Bibliotheken alter Versionen (werden beim Start entpackt).
    pub natives: Vec<PathBuf>,
}

impl InstallPlan {
    pub fn total_bytes(&self) -> u64 {
        self.tasks.iter().filter_map(|t| t.size).sum()
    }
}

/// Ist die Adresse ein offizieller Mojang-Server über HTTPS?
pub fn is_official_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https" && u.host_str().is_some_and(|h| OFFICIAL_HOSTS.iter().any(|suffix| h.ends_with(suffix)))
    })
}

fn checked(url: &str, policy: UrlPolicy) -> DownloadResult<String> {
    if policy == UrlPolicy::AnyForTests || is_official_url(url) {
        Ok(url.to_string())
    } else {
        Err(DownloadError::Unsafe(format!("Adresse ist kein offizieller Mojang-Server: {url}")))
    }
}

/// Relativer Pfad ohne `..`, ohne Laufwerk, ohne absoluten Anfang.
pub fn safe_relative(path: &str) -> DownloadResult<PathBuf> {
    let p = Path::new(path);
    let ok = !path.is_empty()
        && !path.contains('\\')
        && !path.contains(':')
        && p.components().all(|c| matches!(c, Component::Normal(_)));
    if ok {
        Ok(p.to_path_buf())
    } else {
        Err(DownloadError::Unsafe(format!("ungültiger Pfad: {path}")))
    }
}

/// Versions- oder Index-ID, die als Ordner-/Dateiname benutzt wird.
pub fn safe_id(id: &str) -> DownloadResult<&str> {
    if is_safe_file_name(id) {
        Ok(id)
    } else {
        Err(DownloadError::Unsafe(format!("ungültige ID: {id}")))
    }
}

fn artifact_task(a: &Artifact, dest: PathBuf, policy: UrlPolicy) -> DownloadResult<Task> {
    let sha1 =
        normalize_sha1(&a.sha1).map_err(|_| DownloadError::Unsafe(format!("ungültige Prüfsumme bei {}", a.url)))?;
    Ok(Task::new(checked(&a.url, policy)?, dest, Some(sha1), Some(a.size)))
}

/// Datei einer Bibliothek: entweder mit Pfad aus `downloads`, sonst aus dem Maven-Namen.
fn library_artifact_path(lib: &Library, a: &Artifact) -> DownloadResult<PathBuf> {
    match &a.path {
        Some(p) => safe_relative(p),
        None => maven_path(&lib.name)
            .ok_or_else(|| DownloadError::Unsafe(format!("ungültiger Bibliotheksname: {}", lib.name)))
            .and_then(|p| safe_relative(&p)),
    }
}

/// Aufgaben für Client-JAR, Bibliotheken und Logging-Konfiguration.
pub fn plan_version(v: &VersionJson, dirs: &DataDirs, os: &Os, policy: UrlPolicy) -> DownloadResult<InstallPlan> {
    let id = safe_id(&v.id)?;
    let mut plan = InstallPlan::default();
    plan.tasks.push(artifact_task(&v.downloads.client, dirs.versions().join(id).join(format!("{id}.jar")), policy)?);

    let no_features = HashMap::new();
    let libs = dirs.libraries();
    for lib in v.libraries.iter().filter(|l| allowed(&l.rules, os, &no_features)) {
        let Some(downloads) = &lib.downloads else {
            // Ohne Download-Angaben (bei Mojang selten): nichts zu laden.
            continue;
        };
        if let Some(a) = &downloads.artifact {
            plan.tasks.push(artifact_task(a, libs.join(library_artifact_path(lib, a)?), policy)?);
        }
        // Alte Versionen: native Bibliothek als „Klassifikator“ (z. B. natives-windows-64).
        if let Some(classifier) = lib.natives.as_ref().and_then(|n| n.get(os.name)) {
            let key = classifier.replace("${arch}", os.bits());
            if let Some(a) = downloads.classifiers.as_ref().and_then(|c| c.get(&key)) {
                let dest = libs.join(library_artifact_path(lib, a)?);
                plan.natives.push(dest.clone());
                plan.tasks.push(artifact_task(a, dest, policy)?);
            }
        }
    }

    if let Some(file) = v.logging.as_ref().and_then(|l| l.client.as_ref()).map(|c| &c.file) {
        let name = safe_id(&file.id)?;
        let sha1 =
            normalize_sha1(&file.sha1).map_err(|_| DownloadError::Unsafe("ungültige Prüfsumme (Logging)".into()))?;
        plan.tasks.push(Task::new(
            checked(&file.url, policy)?,
            dirs.assets().join("log_configs").join(name),
            Some(sha1),
            Some(file.size),
        ));
    }

    // Gleiche Datei nur einmal (manche Versionen listen eine Bibliothek doppelt).
    let mut seen = std::collections::HashSet::new();
    plan.tasks.retain(|t| seen.insert(t.dest.clone()));
    Ok(plan)
}

/// Aufgaben für alle Assets eines Index. Gleiche Dateien (gleicher Hash) nur einmal.
pub fn plan_assets(index: &AssetIndex, dirs: &DataDirs, resources_url: &str) -> DownloadResult<Vec<Task>> {
    let base = resources_url.trim_end_matches('/');
    let objects = dirs.assets().join("objects");
    let mut seen = std::collections::HashSet::new();
    let mut tasks = Vec::new();
    for obj in index.objects.values() {
        let hash = normalize_sha1(&obj.hash)
            .map_err(|_| DownloadError::Unsafe(format!("ungültiger Asset-Hash: {}", obj.hash)))?;
        if !seen.insert(hash.clone()) {
            continue;
        }
        let prefix = &hash[..2];
        tasks.push(Task::new(
            format!("{base}/{prefix}/{hash}"),
            objects.join(prefix).join(&hash),
            Some(hash.clone()),
            Some(obj.size),
        ));
    }
    Ok(tasks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_offizielle_server_ueber_https() {
        assert!(is_official_url("https://piston-data.mojang.com/v1/objects/abc/client.jar"));
        assert!(is_official_url("https://libraries.minecraft.net/org/x.jar"));
        assert!(is_official_url("https://resources.download.minecraft.net/ab/abc"));
        assert!(!is_official_url("http://piston-data.mojang.com/x"));
        assert!(!is_official_url("https://evil.example/x.jar"));
        assert!(!is_official_url("https://mojang.com.evil.example/x"));
        assert!(!is_official_url("https://evilmojang.com/x"));
    }

    #[test]
    fn pfade_aus_dem_netz_werden_geprueft() {
        assert!(safe_relative("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar").is_ok());
        for bad in ["../../evil.jar", "/etc/passwd", "a/../../b", "C:\\x.jar", "c:/x", ""] {
            assert!(safe_relative(bad).is_err(), "{bad}");
        }
        assert!(safe_id("1.14.2 Pre-Release 4").is_ok());
        assert!(safe_id("../x").is_err());
    }
}
