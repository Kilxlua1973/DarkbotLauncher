//! Der Download-Motor.
//!
//! - **parallel**: mehrere Dateien gleichzeitig (Einstellung „parallel“), eine gemeinsame
//!   HTTP-Verbindung pro Server wird wiederverwendet (HTTP/2, Keep-Alive)
//! - **sicher**: jede Datei wird beim Laden per SHA1 geprüft; erst danach wird sie von
//!   `name.part` in `name` umbenannt. Eine halbe oder kaputte Datei landet nie am Ziel.
//! - **fortsetzen**: Bricht ein Download ab, bleibt `name.part` liegen. Beim nächsten Mal
//!   wird per HTTP-Range nur der Rest geholt. Fertige, korrekte Dateien werden übersprungen.
//! - **Ersatzadressen**: Jede Aufgabe kann mehrere Adressen haben (z. B. offizielle
//!   Ersatz-Server); bei Fehlern wird die nächste versucht, danach neu versucht.
//! - **Geschwindigkeitslimit** (optional) über alle Downloads gemeinsam.
//! - **abbrechen** jederzeit; `.part`-Dateien bleiben zum Fortsetzen erhalten.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use serde::Serialize;
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;
use tokio::sync::{watch, Mutex, Notify, Semaphore};
use tokio::task::JoinSet;

use crate::error::host_of;
use crate::hash::{file_matches, to_hex};
use crate::{DownloadError, DownloadResult};

/// Eine Datei, die geladen werden soll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// Adressen in Reihenfolge der Bevorzugung (mindestens eine).
    pub urls: Vec<String>,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    /// Zusätzliche SHA256-Prüfung (Quellen außer Mojang, z. B. Adoptium).
    pub sha256: Option<String>,
    /// Zusätzliche SHA512-Prüfung (Modrinth).
    pub sha512: Option<String>,
    pub size: Option<u64>,
}

impl Task {
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>, sha1: Option<String>, size: Option<u64>) -> Self {
        Self { urls: vec![url.into()], dest: dest.into(), sha1, sha256: None, sha512: None, size }
    }

    pub fn with_sha256(mut self, sha256: impl Into<String>) -> Self {
        self.sha256 = Some(sha256.into());
        self
    }

    pub fn with_sha512(mut self, sha512: impl Into<String>) -> Self {
        self.sha512 = Some(sha512.into());
        self
    }
}

/// SHA1 immer, SHA256 und SHA512 nur wenn verlangt.
#[derive(Clone)]
struct Hashers {
    sha1: Sha1,
    sha256: Option<sha2::Sha256>,
    sha512: Option<sha2::Sha512>,
}

impl Hashers {
    fn for_task(task: &Task) -> Self {
        Self {
            sha1: Sha1::new(),
            sha256: task.sha256.as_ref().map(|_| sha2::Sha256::new()),
            sha512: task.sha512.as_ref().map(|_| sha2::Sha512::new()),
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.sha1.update(data);
        if let Some(h) = self.sha256.as_mut() {
            h.update(data);
        }
        if let Some(h) = self.sha512.as_mut() {
            h.update(data);
        }
    }

    fn matches(self, task: &Task) -> bool {
        let sha1_ok = task.sha1.as_ref().is_none_or(|e| to_hex(&self.sha1.finalize()).eq_ignore_ascii_case(e));
        let sha256_ok = match (&task.sha256, self.sha256) {
            (Some(e), Some(h)) => to_hex(&h.finalize()).eq_ignore_ascii_case(e),
            (None, _) => true,
            (Some(_), None) => false,
        };
        let sha512_ok = match (&task.sha512, self.sha512) {
            (Some(e), Some(h)) => to_hex(&h.finalize()).eq_ignore_ascii_case(e),
            (None, _) => true,
            (Some(_), None) => false,
        };
        sha1_ok && sha256_ok && sha512_ok
    }
}

/// Hat die Datei `path` alle Prüfsummen der Aufgabe?
fn matches(task: &Task, path: &Path, size: Option<u64>) -> bool {
    file_matches(path, task.sha1.as_deref(), task.sha256.as_deref(), task.sha512.as_deref(), size)
}

#[derive(Debug, Clone)]
pub struct Options {
    /// Gleichzeitige Downloads (1–32).
    pub parallel: usize,
    /// Höchstens so viele Byte pro Sekunde (alle Downloads zusammen), `None` = unbegrenzt.
    pub speed_limit: Option<u64>,
    /// Weitere Versuche pro Datei nach einem vorübergehenden Fehler.
    pub retries: u32,
    /// Wartezeit vor einem neuen Versuch (wächst mit jedem Versuch).
    pub retry_delay: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self { parallel: 8, speed_limit: None, retries: 3, retry_delay: Duration::from_millis(500) }
    }
}

/// Fortschritt für die Oberfläche.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub total_files: usize,
    pub done_files: usize,
    pub failed_files: usize,
    pub total_bytes: u64,
    pub done_bytes: u64,
}

/// Ergebnis eines Laufs.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub downloaded: usize,
    pub skipped: usize,
    pub bytes: u64,
}

/// Abbrechen-Schalter, von außen setzbar (z. B. Knopf in der Oberfläche).
/// Wartende Netzwerk-Aufrufe werden sofort beendet, nicht erst nach dem nächsten Datenblock.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<(AtomicBool, Notify)>);

impl Cancel {
    pub fn cancel(&self) {
        self.0 .0.store(true, Ordering::SeqCst);
        self.0 .1.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.0 .0.load(Ordering::SeqCst)
    }

    /// Endet, sobald abgebrochen wurde.
    pub async fn cancelled(&self) {
        loop {
            let notified = self.0 .1.notified();
            tokio::pin!(notified);
            // Erst anmelden, dann prüfen: so geht kein Abbruch zwischen Prüfen und Warten verloren.
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }

    /// Führt `fut` aus, bricht aber mit [`DownloadError::Cancelled`] ab, sobald abgebrochen wird.
    async fn guard<T>(&self, fut: impl std::future::Future<Output = DownloadResult<T>>) -> DownloadResult<T> {
        tokio::select! {
            biased;
            () = self.cancelled() => Err(DownloadError::Cancelled),
            r = fut => r,
        }
    }
}

/// Gemeinsames Geschwindigkeitslimit („Token-Eimer“): jeder Download zieht Byte ab,
/// der Eimer füllt sich mit `rate` Byte pro Sekunde wieder auf.
struct RateLimiter {
    rate: f64,
    state: Mutex<(tokio::time::Instant, f64)>,
}

impl RateLimiter {
    fn new(rate: u64) -> Self {
        let rate = rate.max(1) as f64;
        Self { rate, state: Mutex::new((tokio::time::Instant::now(), rate)) }
    }

    async fn take(&self, bytes: usize) {
        let wait = {
            let mut s = self.state.lock().await;
            let now = tokio::time::Instant::now();
            let refill = now.duration_since(s.0).as_secs_f64() * self.rate;
            s.1 = (s.1 + refill).min(self.rate);
            s.0 = now;
            s.1 -= bytes as f64;
            if s.1 < 0.0 {
                Duration::from_secs_f64(-s.1 / self.rate)
            } else {
                Duration::ZERO
            }
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }
}

struct Shared {
    http: Client,
    opts: Options,
    cancel: Cancel,
    progress: watch::Sender<Progress>,
    limiter: Option<RateLimiter>,
}

/// Lädt Aufgaben herunter.
#[derive(Clone)]
pub struct Downloader {
    http: Client,
}

impl Downloader {
    pub fn new(http: Client) -> Self {
        Self { http }
    }

    /// HTTP-Client für Downloads: Launcher-User-Agent, Zeitlimit pro Lesevorgang statt für
    /// die ganze Datei (große Dateien dürfen lange laden, hängende Verbindungen nicht).
    /// `official_only`: nur HTTPS, und Weiterleitungen nur zu offiziellen Mojang-Servern.
    pub fn default_client(official_only: bool) -> DownloadResult<Client> {
        let redirects = if official_only {
            reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 10 {
                    attempt.error("zu viele Weiterleitungen")
                } else if crate::plan::is_allowed_url(attempt.url().as_str()) {
                    attempt.follow()
                } else {
                    attempt.error("Weiterleitung zu einem nicht offiziellen Server abgelehnt")
                }
            })
        } else {
            reqwest::redirect::Policy::limited(10)
        };
        Client::builder()
            .user_agent(dbl_core::brand::user_agent())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .https_only(official_only)
            .redirect(redirects)
            .build()
            .map_err(|e| DownloadError::Network { host: "HTTP-Client".into(), detail: e.to_string() })
    }

    /// HTTPS-Client, der Weiterleitungen nur zu den genannten Hosts (oder deren Unterdomains)
    /// folgt, z. B. Adoptium → GitHub-Downloads.
    pub fn client_for_hosts(hosts: &'static [&'static str]) -> DownloadResult<Client> {
        let allowed = move |url: &url::Url| {
            url.scheme() == "https"
                && url.host_str().is_some_and(|h| hosts.iter().any(|a| h == *a || h.ends_with(&format!(".{a}"))))
        };
        let redirects = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 10 {
                attempt.error("zu viele Weiterleitungen")
            } else if allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("Weiterleitung zu einem nicht erlaubten Server abgelehnt")
            }
        });
        Client::builder()
            .user_agent(dbl_core::brand::user_agent())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .https_only(true)
            .redirect(redirects)
            .build()
            .map_err(|e| DownloadError::Network { host: "HTTP-Client".into(), detail: e.to_string() })
    }

    /// Lädt alle Aufgaben. `progress` bekommt laufend den Stand. Liefert erst ein Ergebnis,
    /// wenn alle fertig sind; schlägt mindestens eine fehl, gibt es [`DownloadError::Failed`].
    pub async fn run(
        &self,
        tasks: Vec<Task>,
        opts: Options,
        progress: watch::Sender<Progress>,
        cancel: Cancel,
    ) -> DownloadResult<Report> {
        let total_bytes = tasks.iter().filter_map(|t| t.size).sum();
        progress.send_modify(|p| {
            *p = Progress { total_files: tasks.len(), total_bytes, ..Progress::default() };
        });
        let gesamt = tasks.len();
        let parallel = opts.parallel.clamp(1, 32);
        let shared = Arc::new(Shared {
            http: self.http.clone(),
            limiter: opts.speed_limit.map(RateLimiter::new),
            opts,
            cancel: cancel.clone(),
            progress,
        });
        let sem = Arc::new(Semaphore::new(parallel));
        let mut set = JoinSet::new();
        for task in tasks {
            let (shared, sem) = (shared.clone(), sem.clone());
            set.spawn(async move {
                let _permit = sem.acquire_owned().await.map_err(|_| DownloadError::Cancelled)?;
                if shared.cancel.is_cancelled() {
                    return Err(DownloadError::Cancelled);
                }
                let r = run_task(&shared, &task).await;
                shared.progress.send_modify(|p| match &r {
                    Ok(_) => p.done_files += 1,
                    Err(_) => p.failed_files += 1,
                });
                r
            });
        }

        let mut report = Report::default();
        let mut errors: Vec<DownloadError> = Vec::new();
        while let Some(joined) = set.join_next().await {
            match joined {
                Ok(Ok(Outcome::Downloaded(bytes))) => {
                    report.downloaded += 1;
                    report.bytes += bytes;
                }
                Ok(Ok(Outcome::Skipped)) => report.skipped += 1,
                Ok(Err(e)) => errors.push(e),
                Err(e) => errors.push(DownloadError::Io { pfad: PathBuf::new(), detail: e.to_string() }),
            }
        }
        if cancel.is_cancelled() {
            return Err(DownloadError::Cancelled);
        }
        match errors.into_iter().next() {
            None => Ok(report),
            Some(first) => Err(DownloadError::Failed {
                fehler: gesamt - report.downloaded - report.skipped,
                gesamt,
                erste: Box::new(first),
            }),
        }
    }
}

enum Outcome {
    Downloaded(u64),
    Skipped,
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}

fn file_label(dest: &Path) -> String {
    dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

async fn run_task(shared: &Shared, task: &Task) -> DownloadResult<Outcome> {
    // Schon da und korrekt? Dann nichts tun. (Prüfen in eigenem Thread: große Dateien.)
    let t = task.clone();
    let valid = tokio::task::spawn_blocking(move || matches(&t, &t.dest, t.size)).await.unwrap_or(false);
    if valid {
        let bytes = task.size.unwrap_or(0);
        shared.progress.send_modify(|p| p.done_bytes += bytes);
        return Ok(Outcome::Skipped);
    }
    if task.urls.is_empty() {
        return Err(DownloadError::Unsafe(format!("keine Adresse für {}", file_label(&task.dest))));
    }

    let mut last = None;
    for attempt in 0..=shared.opts.retries {
        if attempt > 0 {
            let pause = shared.opts.retry_delay * attempt;
            shared
                .cancel
                .guard(async {
                    tokio::time::sleep(pause).await;
                    Ok(())
                })
                .await?;
        }
        for url in &task.urls {
            if shared.cancel.is_cancelled() {
                return Err(DownloadError::Cancelled);
            }
            match download_one(shared, task, url).await {
                Ok(bytes) => return Ok(Outcome::Downloaded(bytes)),
                Err(e) if e.is_retryable() => last = Some(e),
                Err(e) => return Err(e),
            }
        }
    }
    Err(last.unwrap_or(DownloadError::Cancelled))
}

/// Eine Adresse, ein Versuch. Scheitert er, wird der in diesem Versuch gezählte Fortschritt
/// wieder abgezogen (sonst würde die Anzeige bei Wiederholungen über 100 % laufen).
async fn download_one(shared: &Shared, task: &Task, url: &str) -> DownloadResult<u64> {
    let mut counted = 0u64;
    let r = download_inner(shared, task, url, &mut counted).await;
    if r.is_err() && counted > 0 {
        shared.progress.send_modify(|p| p.done_bytes = p.done_bytes.saturating_sub(counted));
    }
    r
}

async fn download_inner(shared: &Shared, task: &Task, url: &str, counted: &mut u64) -> DownloadResult<u64> {
    let part = part_path(&task.dest);
    if let Some(dir) = task.dest.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(|e| DownloadError::io(dir, &e))?;
    }
    let existing = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    // Größer als die erwartete Datei? Dann ist die .part-Datei Unsinn.
    let existing = if task.size.is_some_and(|s| existing > s) { 0 } else { existing };

    // .part schon vollständig (Absturz kurz vor dem Umbenennen)? Dann nur prüfen und übernehmen.
    if existing > 0 && task.size == Some(existing) {
        let (p, t) = (part.clone(), task.clone());
        let ok = tokio::task::spawn_blocking(move || matches(&t, &p, Some(existing))).await.unwrap_or(false);
        if ok {
            tokio::fs::rename(&part, &task.dest).await.map_err(|e| DownloadError::io(&task.dest, &e))?;
            *counted += existing;
            shared.progress.send_modify(|p| p.done_bytes += existing);
            return Ok(existing);
        }
        let _ = tokio::fs::remove_file(&part).await;
        return download_fresh(shared, task, url, counted).await;
    }
    if existing == 0 {
        return download_fresh(shared, task, url, counted).await;
    }

    let host = host_of(url);
    let req = shared.http.get(url).header(RANGE, format!("bytes={existing}-"));
    let resp = shared.cancel.guard(async { req.send().await.map_err(|e| send_error(&host, &e)) }).await?;
    let status = resp.status();
    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        // .part passt nicht (mehr) zur Datei auf dem Server: wegwerfen, nächster Versuch lädt neu.
        let _ = tokio::fs::remove_file(&part).await;
        return Err(DownloadError::RangeNotSatisfiable { datei: file_label(&task.dest) });
    }
    if !status.is_success() {
        return Err(DownloadError::Http { host, status: status.as_u16() });
    }
    // Fortsetzen nur, wenn der Server wirklich ab der richtigen Stelle liefert.
    let resume = status == StatusCode::PARTIAL_CONTENT
        && resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with(&format!("bytes {existing}-")));
    if !resume {
        // Server liefert die ganze Datei: von vorn schreiben.
        return stream_to_part(shared, task, resp, &part, Hashers::for_task(task), 0, false, counted, &host).await;
    }

    // Vorhandenen Teil blockweise in den Hash einrechnen (nicht die ganze Datei in den Speicher).
    let p = part.clone();
    let fresh = Hashers::for_task(task);
    let hasher = tokio::task::spawn_blocking(move || -> std::io::Result<Option<Hashers>> {
        use std::io::Read;
        let mut f = std::fs::File::open(&p)?;
        let mut h = fresh;
        let mut buf = vec![0u8; 64 * 1024];
        let mut left = existing;
        while left > 0 {
            let want = usize::try_from(left.min(buf.len() as u64)).unwrap_or(buf.len());
            let n = f.read(&mut buf[..want])?;
            if n == 0 {
                // Datei wurde inzwischen kürzer: nicht fortsetzen.
                return Ok(None);
            }
            h.update(&buf[..n]);
            left -= n as u64;
        }
        Ok(Some(h))
    })
    .await
    .map_err(|e| DownloadError::Io { pfad: part.clone(), detail: e.to_string() })?
    .map_err(|e| DownloadError::io(&part, &e))?;
    let Some(hasher) = hasher else {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(DownloadError::RangeNotSatisfiable { datei: file_label(&task.dest) });
    };
    *counted += existing;
    shared.progress.send_modify(|p| p.done_bytes += existing);
    stream_to_part(shared, task, resp, &part, hasher, existing, true, counted, &host).await
}

/// Fehler beim Senden: Eine abgelehnte Weiterleitung (zu einem nicht offiziellen Server)
/// ist eine Sicherheitsablehnung, kein Netzproblem, und wird nicht wiederholt.
fn send_error(host: &str, e: &reqwest::Error) -> DownloadError {
    if e.is_redirect() {
        DownloadError::Unsafe(format!("Weiterleitung von {host} zu einem nicht offiziellen Server abgelehnt"))
    } else {
        DownloadError::Network { host: host.to_string(), detail: e.to_string() }
    }
}

/// Ganze Datei neu laden.
async fn download_fresh(shared: &Shared, task: &Task, url: &str, counted: &mut u64) -> DownloadResult<u64> {
    let part = part_path(&task.dest);
    let host = host_of(url);
    let req = shared.http.get(url);
    let resp = shared.cancel.guard(async { req.send().await.map_err(|e| send_error(&host, &e)) }).await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(DownloadError::Http { host, status: status.as_u16() });
    }
    stream_to_part(shared, task, resp, &part, Hashers::for_task(task), 0, false, counted, &host).await
}

/// Antwort in die `.part`-Datei schreiben, dabei Größe und SHA1 prüfen, am Ende umbenennen.
#[allow(clippy::too_many_arguments)]
async fn stream_to_part(
    shared: &Shared,
    task: &Task,
    mut resp: reqwest::Response,
    part: &Path,
    mut hasher: Hashers,
    already: u64,
    append: bool,
    counted: &mut u64,
    host: &str,
) -> DownloadResult<u64> {
    let mut file = if append {
        tokio::fs::OpenOptions::new().append(true).open(part).await
    } else {
        tokio::fs::File::create(part).await
    }
    .map_err(|e| DownloadError::io(part, &e))?;
    let mut written = already;

    loop {
        let next = shared
            .cancel
            .guard(async {
                resp.chunk().await.map_err(|e| DownloadError::Network { host: host.to_string(), detail: e.to_string() })
            })
            .await;
        let chunk = match next {
            Ok(Some(c)) => c,
            Ok(None) => break,
            // Abbruch oder Netzfehler: .part bleibt liegen, beim nächsten Mal wird fortgesetzt.
            Err(e) => {
                let _ = file.flush().await;
                return Err(e);
            }
        };
        if let Some(l) = &shared.limiter {
            shared
                .cancel
                .guard(async {
                    l.take(chunk.len()).await;
                    Ok(())
                })
                .await?;
        }
        written += chunk.len() as u64;
        if let Some(soll) = task.size.filter(|s| written > *s) {
            drop(file);
            let _ = tokio::fs::remove_file(part).await;
            return Err(DownloadError::SizeMismatch { datei: file_label(&task.dest), ist: written, soll });
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| DownloadError::io(part, &e))?;
        *counted += chunk.len() as u64;
        shared.progress.send_modify(|p| p.done_bytes += chunk.len() as u64);
    }
    file.flush().await.map_err(|e| DownloadError::io(part, &e))?;
    file.sync_all().await.map_err(|e| DownloadError::io(part, &e))?;
    drop(file);

    if let Some(soll) = task.size.filter(|s| written != *s) {
        let _ = tokio::fs::remove_file(part).await;
        return Err(DownloadError::SizeMismatch { datei: file_label(&task.dest), ist: written, soll });
    }
    if !hasher.matches(task) {
        let _ = tokio::fs::remove_file(part).await;
        return Err(DownloadError::HashMismatch { datei: file_label(&task.dest) });
    }
    tokio::fs::rename(part, &task.dest).await.map_err(|e| DownloadError::io(&task.dest, &e))?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_datei_heisst_wie_das_ziel() {
        assert_eq!(part_path(Path::new("/a/b/client.jar")), PathBuf::from("/a/b/client.jar.part"));
    }

    #[tokio::test]
    async fn geschwindigkeitslimit_bremst() {
        tokio::time::pause();
        let l = RateLimiter::new(1000);
        let start = tokio::time::Instant::now();
        l.take(1000).await; // voller Eimer: sofort
        l.take(2000).await; // 2000 Byte bei 1000 B/s: 2 s warten
        assert!(start.elapsed() >= Duration::from_secs(2));
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
