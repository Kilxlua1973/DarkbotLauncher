//! Forge and NeoForge: gets their installer and does what it would do. The installer itself is
//! never started; only the steps it brings along are (see `steps`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dbl_core::paths::DataDirs;
use dbl_download::hash::file_is_valid;
use dbl_download::plan::{is_official_url, safe_id, safe_relative};
use dbl_download::version::{Library, LoaderFile, LoaderProfile, VersionJson};
use dbl_download::{Cancel, DownloadError, Downloader, Options, Progress, Report, Task};
use serde_json::Value;
use tokio::sync::watch;

use crate::lists::neoforge_minecraft;
use crate::recipe::{self, InstallerJar, Lib, Recipe, Source};
use crate::steps::{self, Game, Places, Results};
use crate::{
    is_sha1, minecraft_ok, plain, profile_id, write_atomic, LoaderClient, LoaderError, LoaderKind, LoaderResult,
};

/// The installer of a Forge or NeoForge version that has to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderInstaller {
    /// The version id it is saved under.
    id: String,
    minecraft: String,
    url: String,
    sha1: Option<String>,
    sha256: Option<String>,
}

/// Runs something with files off the async threads.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> LoaderResult<T> + Send + 'static) -> LoaderResult<T> {
    tokio::task::spawn_blocking(work).await.map_err(|e| LoaderError::Io(e.to_string()))?
}

/// For downloads that are part of a step: its progress stays.
fn quiet() -> watch::Sender<Progress> {
    watch::channel(Progress::default()).0
}

fn version_file(dirs: &DataDirs, id: &str) -> PathBuf {
    dirs.versions().join(id).join(format!("{id}.json"))
}

/// Saved by [`LoaderClient::run_installer`], for this version, and all files are there and right
/// that only the installer can bring back.
fn is_complete(dirs: &DataDirs, id: &str, minecraft: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(version_file(dirs, id)) else { return false };
    let (Ok(profile), Ok(raw)) = (LoaderProfile::parse(&text), serde_json::from_str::<Value>(&text)) else {
        return false;
    };
    // Without this list it is the file of another program: what else is needed is not known.
    if raw.get("loaderFiles").is_none() || profile.id != id || profile.inherits_from != minecraft {
        return false;
    }
    let right = |path: &str, sha1: Option<&str>| {
        safe_relative(path).is_ok_and(|rel| steps::is_right(&dirs.libraries().join(rel), sha1))
    };
    let library = |l: &Library| match l.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
        Some(a) if a.url.is_empty() => a.path.as_deref().is_some_and(|p| right(p, Some(&a.sha1))),
        Some(a) => is_sha1(&a.sha1),
        None => false,
    };
    profile.libraries.iter().all(library)
        && profile.loader_files.iter().filter(|f| f.url.is_none()).all(|f| right(&f.path, f.sha1.as_deref()))
}

/// Held while an installer runs: two launchers do not do that at the same time.
struct Turn {
    _lock: Option<std::fs::File>,
}

impl Turn {
    async fn wait(folder: &Path, cancel: &Cancel) -> LoaderResult<Self> {
        std::fs::create_dir_all(folder)?;
        let lock = std::fs::File::create(folder.join("lock"))?;
        loop {
            match fs4::FileExt::try_lock(&lock) {
                Ok(()) => return Ok(Self { _lock: Some(lock) }),
                Err(fs4::TryLockError::WouldBlock) => {}
                // Files cannot be locked here: go on without.
                Err(_) => return Ok(Self { _lock: None }),
            }
            tokio::select! {
                () = cancel.cancelled() => return Err(LoaderError::Cancelled),
                () = tokio::time::sleep(Duration::from_millis(300)) => {}
            }
        }
    }
}

/// An empty folder that is gone again at the end.
struct WorkFolder(PathBuf);

impl WorkFolder {
    /// Below `folder`, with a name of its own: a step of a launcher that was killed may still run
    /// and write into the old one.
    fn new(folder: &Path) -> LoaderResult<Self> {
        for old in std::fs::read_dir(folder)?.flatten() {
            if old.file_name().to_string_lossy().starts_with("work") {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
        let path = folder.join(format!("work-{}", std::process::id()));
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for WorkFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a run has at hand.
struct Run<'a> {
    client: &'a LoaderClient,
    dirs: &'a DataDirs,
    opts: Options,
    progress: watch::Sender<Progress>,
    cancel: &'a Cancel,
    done: Report,
}

impl LoaderClient {
    /// Forge and NeoForge: what is to do for this version. None: it is installed, and everything
    /// is there that only the installer could bring back (works without internet). Otherwise the
    /// installer has to run, after Minecraft itself is installed (see [`Self::run_installer`]).
    pub async fn prepare(
        &self,
        dirs: &DataDirs,
        kind: LoaderKind,
        minecraft: &str,
        loader: &str,
        cancel: &Cancel,
    ) -> LoaderResult<Option<LoaderInstaller>> {
        if !minecraft_ok(minecraft) || !plain(loader) {
            return Err(LoaderError::Unsafe(format!("Version: {minecraft} / {loader}")));
        }
        let id = profile_id(kind, minecraft, loader);
        let id = safe_id(&id).map_err(|e| LoaderError::Unsafe(e.to_string()))?.to_string();
        let (d, i, m) = (dirs.clone(), id.clone(), minecraft.to_string());
        if blocking(move || Ok(is_complete(&d, &i, &m))).await? {
            return Ok(None);
        }
        let not_available = || LoaderError::NotAvailable { minecraft: minecraft.to_string() };
        let (folder, name) = match kind {
            LoaderKind::Forge => {
                let list = self.forge_list(cancel).await?;
                let build = list.get(minecraft).into_iter().flatten().find(|b| b.shown.version == loader);
                let version = &build.ok_or_else(not_available)?.maven;
                (format!("{}/net/minecraftforge/forge/{version}", self.servers.forge), format!("forge-{version}"))
            }
            LoaderKind::NeoForge if neoforge_minecraft(loader).as_deref() == Some(minecraft) => {
                (format!("{}/releases/net/neoforged/neoforge/{loader}", self.neoforge), format!("neoforge-{loader}"))
            }
            _ => return Err(not_available()),
        };
        let url = format!("{folder}/{name}-installer.jar");
        let sha256 = self.checksum(&url, "sha256", 64, cancel).await?;
        let sha1 = self.checksum(&url, "sha1", 40, cancel).await?;
        if sha256.is_none() && sha1.is_none() {
            return Err(not_available());
        }
        Ok(Some(LoaderInstaller { id, minecraft: minecraft.to_string(), url, sha1, sha256 }))
    }

    /// The checksum next to a file in a Maven; None if there is none.
    async fn checksum(&self, url: &str, kind: &str, len: usize, cancel: &Cancel) -> LoaderResult<Option<String>> {
        let text = match self.get(&format!("{url}.{kind}"), cancel).await {
            Err(LoaderError::Http { status: 404, .. }) => return Ok(None),
            other => other?,
        };
        // `<hash>` or `<hash>  <file>`
        let hash = text.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
        if hash.len() == len && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(Some(hash))
        } else {
            Err(LoaderError::Parse(format!("keine Prüfsumme für {url}")))
        }
    }

    /// Does what the installer of a Forge or NeoForge version would do: loads its libraries,
    /// runs its steps with `java` and saves the version file, that one last. Minecraft itself has
    /// to be installed before. What the steps say is in `logs/loader/<id>.log`.
    ///
    /// `progress` counts bytes while files are loaded, then steps (`total_bytes` is 0).
    pub async fn run_installer(
        &self,
        dirs: &DataDirs,
        installer: &LoaderInstaller,
        java: &Path,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: &Cancel,
    ) -> LoaderResult<Report> {
        let folder = dirs.cache().join("loaders");
        let _turn = Turn::wait(&folder, cancel).await?;
        // Another launcher may have done it in the meantime.
        let (d, i) = (dirs.clone(), installer.clone());
        if blocking(move || Ok(is_complete(&d, &i.id, &i.minecraft))).await? {
            return Ok(Report::default());
        }
        let below = folder.clone();
        let work = blocking(move || WorkFolder::new(&below)).await?;
        let mut run = Run { client: self, dirs, opts, progress, cancel, done: Report::default() };
        run.install(installer, java, &folder, &work.0).await?;
        Ok(run.done)
    }
}

impl Run<'_> {
    fn check_cancel(&self) -> LoaderResult<()> {
        if self.cancel.is_cancelled() {
            return Err(LoaderError::Cancelled);
        }
        Ok(())
    }

    async fn load(&mut self, tasks: Vec<Task>) -> LoaderResult<()> {
        let load = Downloader::new(self.client.files.clone());
        let r = load.run(tasks, self.opts.clone(), self.progress.clone(), self.cancel.clone()).await?;
        self.done.downloaded += r.downloaded;
        self.done.skipped += r.skipped;
        self.done.bytes += r.bytes;
        Ok(())
    }

    async fn install(
        &mut self,
        installer: &LoaderInstaller,
        java: &Path,
        folder: &Path,
        work: &Path,
    ) -> LoaderResult<()> {
        let LoaderInstaller { id, minecraft, url, sha1, sha256 } = installer;
        // Left there after an error, so the next try does not load it again.
        let jar = folder.join("installer.jar");
        let mut task = Task::new(url, &jar, sha1.clone(), None);
        if let Some(s) = sha256 {
            task = task.with_sha256(s);
        }
        self.load(vec![task]).await?;

        let base = self.base_version(minecraft).await?;
        let (path, name, mc) = (jar.clone(), id.clone(), minecraft.clone());
        let (servers, b) = (self.client.servers.clone(), base.clone());
        let mut recipe =
            blocking(move || recipe::read(&mut InstallerJar::open(&path)?, &name, &mc, &b, &servers)).await?;
        self.libraries(&mut recipe, &jar).await?;
        let realms = base.libraries.iter().find(|l| l.name.starts_with("com.mojang:realms:"));
        let realms = realms.map(|l| recipe::library_path(&l.name)).transpose()?;
        let made = self.steps(&recipe, realms, installer, java, &jar, work).await?;
        self.check_cancel()?;

        let (dirs, id) = (self.dirs.clone(), id.clone());
        blocking(move || save(&dirs, &id, recipe, made)).await?;
        let _ = tokio::fs::remove_file(&jar).await;
        Ok(())
    }

    /// The version file of Minecraft, installed before.
    async fn base_version(&self, minecraft: &str) -> LoaderResult<VersionJson> {
        let text = tokio::fs::read_to_string(version_file(self.dirs, minecraft)).await?;
        VersionJson::parse(&text).map_err(|e| LoaderError::Parse(e.to_string()))
    }

    /// Loads or unpacks every library that is not the result of a step.
    async fn libraries(&mut self, recipe: &mut Recipe, jar: &Path) -> LoaderResult<()> {
        let folder = self.dirs.libraries();
        let mut tasks = Vec::new();
        let mut inside = Vec::new();
        for lib in &mut recipe.libs {
            let dest = folder.join(&lib.path);
            if let Source::Unknown { urls, sha1 } = &lib.source {
                lib.source = self.find(&lib.name, urls, sha1, &dest).await?;
            }
            match &lib.source {
                Source::Url { url, sha1, size } => tasks.push(Task::new(url, dest, Some(sha1.clone()), *size)),
                Source::Inside { entry, sha1 } => inside.push((entry.clone(), dest, sha1.clone())),
                _ => {}
            }
        }
        self.load(tasks).await?;
        let jar = jar.to_path_buf();
        blocking(move || {
            let mut jar = InstallerJar::open(&jar)?;
            inside.iter().try_for_each(|(entry, dest, sha1)| jar.unpack(entry, dest, sha1.as_deref()))
        })
        .await
    }

    /// Address and checksum of a library for which an old installer does not name both.
    async fn find(&self, name: &str, urls: &[String], allowed: &[String], dest: &Path) -> LoaderResult<Source> {
        let gone = || LoaderError::Parse(format!("{name} gibt es nicht mehr"));
        let mut url = urls.first().ok_or_else(gone)?;
        let mut sums = allowed.to_vec();
        for u in urls {
            if let Some(sha1) = self.client.checksum(u, "sha1", 40, self.cancel).await? {
                url = u;
                // What the installer says counts more than what the server says.
                if allowed.is_empty() || allowed.contains(&sha1) {
                    sums = vec![sha1];
                }
                break;
            }
        }
        let (last, others) = sums.split_last().ok_or_else(gone)?;
        // More than one: some are of the same file packed in another way. Trying it out helps.
        for sha1 in others {
            let task = Task::new(url, dest, Some(sha1.clone()), None);
            let load = Downloader::new(self.client.files.clone());
            match load.run(vec![task], self.opts.clone(), quiet(), self.cancel.clone()).await {
                Ok(_) => return Ok(Source::Url { url: url.clone(), sha1: sha1.clone(), size: None }),
                Err(e) if matches!(e.root(), DownloadError::HashMismatch { .. }) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(Source::Url { url: url.clone(), sha1: last.clone(), size: None })
    }

    /// Runs the steps and moves their results to `libraries/`.
    async fn steps(
        &mut self,
        recipe: &Recipe,
        realms: Option<String>,
        installer: &LoaderInstaller,
        java: &Path,
        jar: &Path,
        work: &Path,
    ) -> LoaderResult<Results> {
        let minecraft = &installer.minecraft;
        let client_jar = self.dirs.versions().join(minecraft).join(format!("{minecraft}.jar"));
        let files = recipe.files_for_steps(&work.join("data"))?;
        let (from, unpack) = (jar.to_path_buf(), files.clone());
        blocking(move || {
            let mut jar = InstallerJar::open(&from)?;
            unpack.iter().try_for_each(|(_, entry, dest)| jar.unpack(entry, dest, None))
        })
        .await?;

        let given: HashSet<String> =
            recipe.libs.iter().filter(|l| !matches!(l.source, Source::Made { .. })).map(|l| l.path.clone()).collect();
        let mut places = Places { libraries: self.dirs.libraries(), work: work.to_path_buf(), given, realms };
        let game = Game { minecraft, client_jar: &client_jar, installer: jar };
        let values = steps::values(recipe, &files, &places, &game)?;
        let (planned, mut results) = steps::plan(recipe, &mut places, &values)?;
        // Once more: results of earlier runs are given now.
        let values = steps::values(recipe, &files, &places, &game)?;

        let total_files = planned.len();
        let log = self.dirs.logs().join("loader").join(format!("{}.log", installer.id));
        if let (Some(dir), true) = (log.parent(), total_files > 0) {
            tokio::fs::create_dir_all(dir).await?;
            tokio::fs::write(&log, format!("{}\n", installer.url)).await?;
        }
        for (done_files, step) in planned.iter().enumerate() {
            self.check_cancel()?;
            self.progress.send_replace(Progress { total_files, done_files, ..Progress::default() });
            let args = steps::arguments(step.step, &places, &values)?;
            if !self.mappings(&args, minecraft).await? {
                steps::run(java, step.step, &args, &places, &log, self.cancel).await?;
            }
            steps::check_results(step, &places, &mut results)?;
        }
        if total_files > 0 {
            self.progress.send_replace(Progress { total_files, done_files: total_files, ..Progress::default() });
        }
        self.check_cancel()?;
        blocking(move || {
            steps::keep_results(&places, &mut results)?;
            Ok(results)
        })
        .await
    }

    /// A step that only loads Mojang's list of class names: done here, with checksum. False if it
    /// is another step or the version file does not name the list.
    async fn mappings(&self, args: &[String], minecraft: &str) -> LoaderResult<bool> {
        let Some(dest) = steps::plain_mappings(args, minecraft) else { return Ok(false) };
        let text = tokio::fs::read_to_string(version_file(self.dirs, minecraft)).await?;
        let version: Value = serde_json::from_str(&text).map_err(|e| LoaderError::Parse(e.to_string()))?;
        let list = version.get("downloads").and_then(|d| d.get("client_mappings"));
        let field = |name: &str| list.and_then(|l| l.get(name)).and_then(Value::as_str);
        let (Some(url), Some(sha1)) = (field("url"), field("sha1").filter(|s| is_sha1(s))) else { return Ok(false) };
        if self.client.servers.official && !is_official_url(url) {
            return Ok(false);
        }
        let task = Task::new(url, dest, Some(sha1.to_ascii_lowercase()), None);
        let load = Downloader::new(self.client.files.clone());
        load.run(vec![task], self.opts.clone(), quiet(), self.cancel.clone()).await?;
        Ok(true)
    }
}

/// Writes the version file, with everything that has to be there for a start.
fn save(dirs: &DataDirs, id: &str, mut recipe: Recipe, made: Results) -> LoaderResult<()> {
    for lib in &mut recipe.libs {
        if let (Source::Made { sha1 }, Some(real)) =
            (&mut lib.source, made.get(&lib.path).and_then(|p| p.sha1.as_ref()))
        {
            sha1.clone_from(real);
        }
    }
    let libraries = dirs.libraries();
    let missing = |lib: &Lib| LoaderError::Install { step: lib.name.clone(), detail: format!("{} fehlt", lib.path) };
    let mut listed = Vec::new();
    let mut files: Vec<LoaderFile> = Vec::new();
    for lib in &recipe.libs {
        let file = libraries.join(&lib.path);
        if let Source::Made { sha1 } = &lib.source {
            if !file_is_valid(&file, Some(sha1), None) {
                return Err(missing(lib));
            }
        }
        if lib.listed {
            listed.push(Recipe::saved_library(lib, &file)?);
        } else {
            let (url, sha1, size) = match &lib.source {
                Source::Url { url, sha1, size } => (Some(url.clone()), Some(sha1.clone()), *size),
                Source::Inside { sha1, .. } => (None, sha1.clone(), None),
                Source::Made { sha1 } => (None, Some(sha1.clone()), None),
                Source::Unknown { .. } => return Err(missing(lib)),
            };
            files.push(LoaderFile { path: lib.path.clone(), sha1, size, url });
        }
    }
    let mut made: Vec<_> = made.into_iter().map(|(path, product)| (path, product.sha1)).collect();
    made.retain(|(path, _)| recipe.libs.iter().all(|l| l.path != *path));
    made.sort();
    files.extend(made.into_iter().map(|(path, sha1)| LoaderFile { path, sha1, size: None, url: None }));

    let mut version = recipe.version;
    version.insert("libraries".into(), listed.into());
    let files = serde_json::to_value(files).map_err(|e| LoaderError::Parse(e.to_string()))?;
    version.insert("loaderFiles".into(), files);
    let version = Value::Object(version);
    LoaderProfile::parse(&version.to_string()).map_err(|e| LoaderError::Parse(e.to_string()))?;
    let json = serde_json::to_string_pretty(&version).map_err(|e| LoaderError::Parse(e.to_string()))?;
    Ok(write_atomic(&version_file(dirs, id), json.as_bytes())?)
}
