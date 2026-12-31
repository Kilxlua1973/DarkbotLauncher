//! Runs the game: program and arguments as a list (no shell), working folder = game folder.
//! Every output line is masked (token) before it goes anywhere: live log, log file, analysis.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dbl_auth::launch::TokenMasker;
use dbl_download::Cancel;
use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use crate::args::LaunchCommand;
use crate::crash::{analyze, Finding};
use crate::{LaunchError, LaunchResult};

/// A very long line is split (protects memory against a mod printing megabytes).
const MAX_LINE: u64 = 16 * 1024;
/// Lines kept for the crash analysis.
const TAIL: usize = 5000;
/// Crash report read at most this far.
const MAX_REPORT: u64 = 512 * 1024;
/// Log files kept per instance.
pub const KEEP_LOGS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stream {
    Out,
    Err,
    /// Lines from the launcher itself (start command, crash report).
    Launcher,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogLine {
    pub stream: Stream,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameExit {
    /// `None`: ended by a signal (e.g. stopped).
    pub code: Option<i32>,
    pub secs: u64,
    pub stopped_by_user: bool,
    pub findings: Vec<Finding>,
    pub log_file: PathBuf,
}

/// The log file. A write error (disk full, file locked) stops only the file, never the game.
struct LogFile {
    file: tokio::fs::File,
    buf: Vec<u8>,
    broken: bool,
}

impl LogFile {
    fn add(&mut self, l: &LogLine) {
        if !self.broken {
            self.buf.extend_from_slice(l.text.as_bytes());
            self.buf.push(b'\n');
        }
    }

    async fn flush_if_big(&mut self) {
        if self.buf.len() > 64 * 1024 {
            self.write().await;
        }
    }

    async fn write(&mut self) {
        if !self.broken && self.file.write_all(&self.buf).await.is_err() {
            self.broken = true;
        }
        self.buf.clear();
    }

    async fn finish(&mut self) {
        self.write().await;
        let _ = self.file.flush().await;
    }
}

/// `logs/game/<instance>/<time>.log`; only the newest [`KEEP_LOGS`] stay.
pub fn new_log_file(logs_dir: &Path, instance: &uuid::Uuid, now: i64) -> PathBuf {
    let dir = logs_dir.join("game").join(instance.to_string());
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut logs: Vec<PathBuf> =
            rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "log")).collect();
        logs.sort();
        let drop_n = (logs.len() + 1).saturating_sub(KEEP_LOGS);
        for old in logs.iter().take(drop_n) {
            let _ = std::fs::remove_file(old);
        }
    }
    // Names sort by time (fixed width), two starts in the same second get their own file.
    let mut n = 0;
    loop {
        let path = dir.join(format!("{now:012}-{n:02}.log"));
        if !path.exists() || n >= 99 {
            return path;
        }
        n += 1;
    }
}

/// Splits masked text into pieces of at most [`MAX_LINE`] bytes (at character boundaries).
fn pieces(text: &str) -> Vec<String> {
    let max = MAX_LINE as usize;
    let mut out = Vec::new();
    let mut rest = text;
    while rest.len() > max {
        let mut cut = max;
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        out.push(rest[..cut].to_string());
        rest = &rest[cut..];
    }
    out.push(rest.to_string());
    out
}

/// Reads lines and masks them BEFORE splitting a long line: a secret is never cut in two
/// (then neither half would be masked). Of a line without end, everything but the last
/// `longest secret` bytes is passed on; a secret starting there is completed by the next read.
async fn read_lines<R: AsyncRead + Unpin>(r: R, stream: Stream, tx: mpsc::Sender<LogLine>, masker: TokenMasker) {
    let mut reader = BufReader::new(r);
    let mut pending: Vec<u8> = Vec::new();
    let send_all = |text: &str| {
        let parts = pieces(text);
        let tx = tx.clone();
        async move {
            for text in parts {
                if tx.send(LogLine { stream, text }).await.is_err() {
                    return false;
                }
            }
            true
        }
    };
    loop {
        // Asked every time: with another account in the game there can be a longer one.
        let keep = masker.longest().max(1);
        // A read error ends the stream like its end.
        let n = (&mut reader).take(MAX_LINE).read_until(b'\n', &mut pending).await.unwrap_or_default();
        let line_done = n == 0 || pending.ends_with(b"\n");
        if line_done {
            if !pending.is_empty() {
                let text = String::from_utf8_lossy(&pending);
                let masked = masker.mask(text.trim_end_matches(['\r', '\n']));
                pending.clear();
                if !send_all(&masked).await {
                    return;
                }
            }
            if n == 0 {
                return;
            }
        } else if pending.len() >= MAX_LINE as usize + keep {
            // Mask the whole buffer first: a secret crossing the cut lies fully inside it.
            let masked = masker.mask(&String::from_utf8_lossy(&pending));
            let mut cut = masked.len().saturating_sub(keep);
            while !masked.is_char_boundary(cut) {
                cut -= 1;
            }
            let (head, tail) = masked.split_at(cut);
            // Many secrets in a row can shrink the text below `keep`: nothing to send then.
            let ok = head.is_empty() || send_all(head).await;
            pending = tail.as_bytes().to_vec();
            if !ok {
                return;
            }
        }
    }
}

/// Crash reports present before the start (those are never this run's).
fn existing_reports(game_dir: &Path) -> std::collections::HashSet<std::ffi::OsString> {
    std::fs::read_dir(game_dir.join("crash-reports"))
        .map(|rd| rd.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default()
}

/// The newest NEW crash report written after `since` (`<game>/crash-reports/crash-*.txt`).
fn crash_report(
    game_dir: &Path,
    since: SystemTime,
    before: &std::collections::HashSet<std::ffi::OsString>,
) -> Option<(String, String)> {
    let dir = game_dir.join("crash-reports");
    let newest = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| !before.contains(&e.file_name()))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let t = m.modified().ok()?;
            (m.is_file() && t >= since).then_some((t, e.path()))
        })
        .max_by_key(|(t, _)| *t)?;
    let mut text = String::new();
    let f = std::fs::File::open(&newest.1).ok()?;
    std::io::Read::read_to_string(&mut std::io::Read::take(f, MAX_REPORT), &mut text).ok()?;
    let name = newest.1.file_name()?.to_string_lossy().into_owned();
    Some((name, text))
}

/// Starts the game and waits for its end. `on_line` gets every (masked) line live.
/// `stop` ends the game (kill); that is no crash.
pub async fn run(
    cmd: &LaunchCommand,
    masker: &TokenMasker,
    log_file: &Path,
    stop: Cancel,
    mut on_line: impl FnMut(LogLine) + Send,
) -> LaunchResult<GameExit> {
    if let Some(dir) = log_file.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(|e| LaunchError::io(&e))?;
    }
    let mut log = LogFile {
        file: tokio::fs::File::create(log_file).await.map_err(|e| LaunchError::io(&e))?,
        buf: Vec::new(),
        broken: false,
    };
    let first = LogLine { stream: Stream::Launcher, text: format!("Start: {}", cmd.display(masker)) };
    log.add(&first);
    on_line(first);

    let started = Instant::now();
    // Two seconds earlier: file systems with coarse times (FAT) still count the new report.
    let since = SystemTime::now().checked_sub(Duration::from_secs(2)).unwrap_or(UNIX_EPOCH);
    let reports_before = existing_reports(&cmd.cwd);
    let mut c = tokio::process::Command::new(&cmd.program);
    c.args(&cmd.args)
        .current_dir(&cmd.cwd)
        .envs(cmd.env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        // Closing the launcher must not kill a running game; "Stop" kills it explicitly.
        .kill_on_drop(false);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = dbl_core::program::start(|| c.spawn()).map_err(|e| LaunchError::Spawn(e.to_string()))?;

    let (tx, mut rx) = mpsc::channel::<LogLine>(1024);
    if let Some(out) = child.stdout.take() {
        tokio::spawn(read_lines(out, Stream::Out, tx.clone(), masker.clone()));
    }
    if let Some(err) = child.stderr.take() {
        tokio::spawn(read_lines(err, Stream::Err, tx.clone(), masker.clone()));
    }
    drop(tx);

    let mut tail: VecDeque<String> = VecDeque::with_capacity(TAIL);
    let mut keep_line = |l: LogLine, tail: &mut VecDeque<String>, log: &mut LogFile| {
        if tail.len() == TAIL {
            tail.pop_front();
        }
        tail.push_back(l.text.clone());
        log.add(&l);
        on_line(l);
    };
    let mut stopped = false;
    let mut pipes_open = true;
    // Wait for the PROCESS, not only for its pipes: a helper process started by the game can
    // keep them open after the game ended.
    let status = loop {
        let mut kill = false;
        tokio::select! {
            line = rx.recv(), if pipes_open => match line {
                Some(l) => {
                    keep_line(l, &mut tail, &mut log);
                    log.flush_if_big().await;
                }
                None => pipes_open = false,
            },
            status = child.wait() => break status,
            _ = stop.cancelled(), if !stopped => {
                stopped = true;
                kill = true;
            }
        }
        if kill {
            let _ = child.start_kill();
        }
    };
    let status = status.map_err(|e| LaunchError::Spawn(e.to_string()))?;
    // The last lines still in the pipes (at most two seconds).
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(l) = rx.recv().await {
            keep_line(l, &mut tail, &mut log);
        }
    })
    .await;
    let code = status.code();

    if !stopped && code != Some(0) {
        if let Some((name, text)) = crash_report(&cmd.cwd, since, &reports_before) {
            keep_line(
                LogLine { stream: Stream::Launcher, text: format!("---- Absturzbericht {name} ----") },
                &mut tail,
                &mut log,
            );
            for l in text.lines() {
                keep_line(LogLine { stream: Stream::Launcher, text: masker.mask(l) }, &mut tail, &mut log);
            }
        }
    }
    let lines: Vec<String> = tail.into_iter().collect();
    let findings = analyze(&lines, code, stopped);
    let end = match code {
        Some(c) => format!("Spiel beendet (Code {c})."),
        None if stopped => "Spiel wurde beendet.".to_string(),
        None => "Spiel wurde vom System beendet.".to_string(),
    };
    let end = LogLine { stream: Stream::Launcher, text: end };
    log.add(&end);
    on_line(end);
    log.finish().await;

    Ok(GameExit {
        code,
        secs: started.elapsed().as_secs(),
        stopped_by_user: stopped,
        findings,
        log_file: log_file.to_path_buf(),
    })
}
