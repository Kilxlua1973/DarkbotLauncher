//! „Version X installieren“: Versionsliste → Versionsdatei → Asset-Index → alle Dateien.

use std::path::{Path, PathBuf};

use dbl_core::paths::{normalize_sha1, DataDirs};
use reqwest::Client;
use tokio::sync::watch;

use crate::assets::{AssetIndex, RESOURCES_URL};
use crate::engine::{Cancel, Downloader, Options, Progress, Report, Task};
use crate::manifest::{VersionManifest, MANIFEST_URL};
use crate::plan::{plan_assets, plan_version, safe_id, UrlPolicy};
use crate::version::{merge, JavaVersion, LoaderProfile, VersionJson};
use crate::{DownloadError, DownloadResult, Os};

/// Ergebnis einer Installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallSummary {
    pub version: String,
    /// Welche Java-Version das Spiel braucht (für das Java-Modul).
    pub java: Option<JavaVersion>,
    pub downloaded: usize,
    pub skipped: usize,
    pub bytes: u64,
    /// Native Bibliotheken alter Versionen; das Start-Modul entpackt sie vor dem Spielstart.
    pub natives: Vec<std::path::PathBuf>,
    /// Ordner mit Assets unter ihren Namen (alte Versionen bis 1.7, Index „legacy“/„pre-1.6“).
    /// Bei `map_to_resources` kopiert das Start-Modul ihn nach `resources/` im Spielordner.
    pub virtual_assets: Option<std::path::PathBuf>,
}

pub struct Installer {
    http: Client,
    dirs: DataDirs,
    os: Os,
    manifest_url: String,
    resources_url: String,
    policy: UrlPolicy,
}

impl Installer {
    /// Installer mit den offiziellen Mojang-Adressen.
    pub fn new(http: Client, dirs: DataDirs) -> Self {
        Self {
            http,
            dirs,
            os: Os::current(),
            manifest_url: MANIFEST_URL.into(),
            resources_url: RESOURCES_URL.into(),
            policy: UrlPolicy::Official,
        }
    }

    /// Nur für Tests: alles von einem lokalen Testserver laden.
    pub fn for_tests(http: Client, dirs: DataDirs, base: &str, os: Os) -> Self {
        let b = base.trim_end_matches('/');
        Self {
            http,
            dirs,
            os,
            manifest_url: format!("{b}/manifest.json"),
            resources_url: format!("{b}/resources"),
            policy: UrlPolicy::AnyForTests,
        }
    }

    fn manifest_cache(&self) -> std::path::PathBuf {
        self.dirs.cache().join("version_manifest_v2.json")
    }

    /// Versionsliste. Ohne Internet (oder bei unbrauchbarer Antwort, z. B. eine WLAN-
    /// Anmeldeseite statt der Liste): die zuletzt geladene Liste aus dem Zwischenspeicher.
    pub async fn manifest(&self) -> DownloadResult<VersionManifest> {
        let fresh = match self.fetch_text(&self.manifest_url).await {
            Ok(text) => VersionManifest::parse(&text).map(|m| (m, text)),
            Err(e) => Err(e),
        };
        match fresh {
            Ok((m, text)) => {
                // Zwischenspeichern ist nur ein Bonus: ein Fehler dabei stoppt nichts.
                let _ = write_atomic(&self.manifest_cache(), text.as_bytes()).await;
                Ok(m)
            }
            Err(e) => match tokio::fs::read_to_string(self.manifest_cache()).await {
                Ok(cached) => VersionManifest::parse(&cached),
                Err(_) => Err(e),
            },
        }
    }

    async fn fetch_text(&self, url: &str) -> DownloadResult<String> {
        let host = crate::error::host_of(url);
        let resp = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| DownloadError::Network { host: host.clone(), detail: e.to_string() })?;
        if !resp.status().is_success() {
            return Err(DownloadError::Http { host, status: resp.status().as_u16() });
        }
        // Die Versionsliste ist ~1 MB; alles über 16 MB ist sicher keine Versionsliste.
        const MAX: u64 = 16 * 1024 * 1024;
        if resp.content_length().is_some_and(|n| n > MAX) {
            return Err(DownloadError::Parse { quelle: host, detail: "Antwort zu groß".into() });
        }
        let text =
            resp.text().await.map_err(|e| DownloadError::Network { host: host.clone(), detail: e.to_string() })?;
        if text.len() as u64 > MAX {
            return Err(DownloadError::Parse { quelle: host, detail: "Antwort zu groß".into() });
        }
        Ok(text)
    }

    /// Eine einzelne kleine Datei (Versionsdatei, Asset-Index) mit Prüfsumme laden und lesen.
    async fn fetch_verified(
        &self,
        url: &str,
        dest: &Path,
        sha1: &str,
        size: Option<u64>,
        cancel: &Cancel,
    ) -> DownloadResult<String> {
        let sha1 = normalize_sha1(sha1).map_err(|_| DownloadError::Unsafe("ungültige Prüfsumme".into()))?;
        if self.policy == UrlPolicy::Official && !crate::plan::is_allowed_url(url) {
            return Err(DownloadError::Unsafe(format!("Adresse ist kein offizieller Server: {url}")));
        }
        let (tx, _rx) = watch::channel(Progress::default());
        Downloader::new(self.http.clone())
            .run(vec![Task::new(url, dest, Some(sha1), size)], Options::default(), tx, cancel.clone())
            .await?;
        tokio::fs::read_to_string(dest).await.map_err(|e| DownloadError::io(dest, &e))
    }

    /// Installiert eine Version komplett. Bereits vorhandene, korrekte Dateien werden
    /// übersprungen; so dient derselbe Aufruf auch zum Reparieren einer Installation.
    pub async fn install(
        &self,
        version_id: &str,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
    ) -> DownloadResult<InstallSummary> {
        let manifest = self.manifest().await?;
        let entry = manifest.find(version_id).ok_or_else(|| DownloadError::UnknownVersion(version_id.into()))?;
        let id = safe_id(&entry.id)?;

        let version_path = self.dirs.versions().join(id).join(format!("{id}.json"));
        let version_text = self.fetch_verified(&entry.url, &version_path, &entry.sha1, None, &cancel).await?;
        let version = VersionJson::parse(&version_text)?;
        if version.id != entry.id {
            return Err(DownloadError::Unsafe("Versionsdatei gehört zu einer anderen Version".into()));
        }

        let ai = &version.asset_index;
        let index_path = self.dirs.assets().join("indexes").join(format!("{}.json", safe_id(&ai.id)?));
        let index_text = self.fetch_verified(&ai.url, &index_path, &ai.sha1, Some(ai.size), &cancel).await?;
        let index = AssetIndex::parse(&index_text)?;

        let mut plan = plan_version(&version, &self.dirs, &self.os, self.policy)?;
        plan.tasks.extend(plan_assets(&index, &self.dirs, &self.resources_url)?);

        let natives = std::mem::take(&mut plan.natives);
        let Report { downloaded, skipped, bytes } =
            Downloader::new(self.http.clone()).run(plan.tasks, opts, progress, cancel).await?;

        // Alte Versionen erwarten die Assets unter ihrem Namen statt unter dem Hash.
        let virtual_assets = if index.is_virtual || index.map_to_resources {
            let target = self.dirs.assets().join("virtual").join(safe_id(&ai.id)?);
            let (objects, t, idx) = (self.dirs.assets().join("objects"), target.clone(), index.clone());
            tokio::task::spawn_blocking(move || link_virtual_assets(&idx, &objects, &t))
                .await
                .map_err(|e| DownloadError::Io { pfad: target.clone(), detail: e.to_string() })??;
            Some(target)
        } else {
            None
        };
        Ok(InstallSummary {
            version: entry.id.clone(),
            java: version.java_version,
            downloaded,
            skipped,
            bytes,
            natives,
            virtual_assets,
        })
    }
}

/// The version file of an installed version: a loader profile (`inheritsFrom`) merged with
/// its base version, otherwise the version file itself. Ids are checked against the folder.
pub fn read_merged(dirs: &DataDirs, id: &str) -> DownloadResult<VersionJson> {
    let read = |id: &str| -> DownloadResult<String> {
        let id = safe_id(id)?;
        let path = dirs.versions().join(id).join(format!("{id}.json"));
        std::fs::read_to_string(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DownloadError::UnknownVersion(id.to_string()),
            _ => DownloadError::io(&path, &e),
        })
    };
    let text = read(id)?;
    let raw: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| DownloadError::Parse { quelle: "Versionsdatei".into(), detail: e.to_string() })?;
    if raw.get("inheritsFrom").is_some() {
        let profile = LoaderProfile::parse(&text)?;
        let base_text = read(&profile.inherits_from)?;
        // One level only: a base that itself inherits is not a plain Minecraft version.
        if base_text.contains("\"inheritsFrom\"") {
            return Err(DownloadError::Unsafe("verschachtelte Versionen werden nicht unterstützt".into()));
        }
        let base = VersionJson::parse(&base_text)?;
        if profile.id != id || base.id != profile.inherits_from {
            return Err(DownloadError::Unsafe("Versionsdatei gehört zu einer anderen Version".into()));
        }
        Ok(merge(&base, &profile))
    } else {
        let v = VersionJson::parse(&text)?;
        if v.id != id {
            return Err(DownloadError::Unsafe("Versionsdatei gehört zu einer anderen Version".into()));
        }
        Ok(v)
    }
}

impl Installer {
    /// Installs a mod loader version whose profile is already saved in `versions/<id>/`
    /// (see the loader module): first its base version (complete, with assets), then the
    /// loader's libraries. Files already there are only checked.
    pub async fn install_profile(
        &self,
        id: &str,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
    ) -> DownloadResult<InstallSummary> {
        let base_id = self.profile_base(id).await?;
        let base = self.install(&base_id, opts.clone(), progress.clone(), cancel.clone()).await?;
        self.install_profile_libraries(id, base, opts, progress, cancel).await
    }

    /// The base version (`inheritsFrom`) of a saved loader profile.
    pub async fn profile_base(&self, id: &str) -> DownloadResult<String> {
        let id = safe_id(id)?;
        let path = self.dirs.versions().join(id).join(format!("{id}.json"));
        let text = tokio::fs::read_to_string(&path).await.map_err(|e| DownloadError::io(&path, &e))?;
        Ok(LoaderProfile::parse(&text)?.inherits_from)
    }

    /// Second half of [`Self::install_profile`]: the loader's own libraries, after `base` (the
    /// finished install of its base version). Separate, so a caller can tell an error here (a
    /// loader file) from one of the base version.
    pub async fn install_profile_libraries(
        &self,
        id: &str,
        base: InstallSummary,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
    ) -> DownloadResult<InstallSummary> {
        let base_id = self.profile_base(id).await?;
        let merged = read_merged(&self.dirs, id)?;
        // Only what the base install has not just checked (the loader's own libraries). Same
        // file AND same checksum: a loader entry with another checksum is still checked.
        let base_files: std::collections::HashSet<(PathBuf, Option<String>)> =
            plan_version(&read_merged(&self.dirs, &base_id)?, &self.dirs, &self.os, self.policy)?
                .tasks
                .into_iter()
                .map(|t| (t.dest, t.sha1))
                .collect();
        let mut tasks = plan_version(&merged, &self.dirs, &self.os, self.policy)?.tasks;
        tasks.retain(|t| !base_files.contains(&(t.dest.clone(), t.sha1.clone())));
        let Report { downloaded, skipped, bytes } =
            Downloader::new(self.http.clone()).run(tasks, opts, progress, cancel).await?;
        Ok(InstallSummary {
            version: merged.id,
            java: base.java,
            downloaded: base.downloaded + downloaded,
            skipped: base.skipped + skipped,
            bytes: base.bytes + bytes,
            natives: base.natives,
            virtual_assets: base.virtual_assets,
        })
    }
}

/// Legt jede Asset-Datei zusätzlich unter ihrem Namen ab (`virtual/<id>/<name>`).
/// Bevorzugt als Hardlink (kein zusätzlicher Speicher), sonst als Kopie.
pub fn link_virtual_assets(index: &AssetIndex, objects: &Path, target: &Path) -> DownloadResult<()> {
    for (name, obj) in &index.objects {
        let rel = crate::plan::safe_relative(name)?;
        let hash = normalize_sha1(&obj.hash)
            .map_err(|_| DownloadError::Unsafe(format!("ungültiger Asset-Hash: {}", obj.hash)))?;
        let src = objects.join(&hash[..2]).join(&hash);
        let dest = target.join(rel);
        if crate::hash::file_is_valid(&dest, Some(&hash), Some(obj.size)) {
            continue;
        }
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(|e| DownloadError::io(dir, &e))?;
        }
        let _ = std::fs::remove_file(&dest);
        if std::fs::hard_link(&src, &dest).is_err() {
            std::fs::copy(&src, &dest).map_err(|e| DownloadError::io(&dest, &e))?;
        }
    }
    Ok(())
}

/// Datei sicher schreiben (Hilfsdatei + Umbenennen).
async fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    tokio::fs::write(&tmp, data).await?;
    tokio::fs::rename(&tmp, path).await
}
