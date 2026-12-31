//! Runs the steps of a Forge or NeoForge installer: small Java programs that, for example,
//! rename the classes of the game and patch them.
//!
//! Everything a step makes lands in a folder of this run first. Only when all steps are done
//! and their results are right are the files moved to `libraries/`, so nothing half gets there.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use dbl_download::hash::{file_is_valid, sha1_file};
use dbl_download::plan::safe_relative;
use dbl_download::Cancel;

use crate::recipe::{is_library, library_path, literal, InstallerJar, Recipe, Source, Step};
use crate::{part_of, write_atomic, LoaderError, LoaderResult};

/// Slow computers need some minutes for the largest step.
const LIMIT: Duration = Duration::from_secs(20 * 60);

/// Where the files of the steps are.
pub(crate) struct Places {
    /// `libraries/` of the launcher.
    pub libraries: PathBuf,
    /// The folder of this run.
    pub work: PathBuf,
    /// Files in `libraries/` that the steps only read (paths below it).
    pub given: HashSet<String>,
    /// Mojang's realms library (path below `libraries/`), for [`makes_realms`].
    pub realms: Option<String>,
}

impl Places {
    /// Results of this run.
    pub(crate) fn made(&self) -> PathBuf {
        self.work.join("libraries")
    }

    fn file(&self, path: &str) -> PathBuf {
        if self.given.contains(path) {
            self.libraries.join(path)
        } else {
            self.made().join(path)
        }
    }

    fn library(&self, name: &str) -> LoaderResult<String> {
        Ok(text(&self.file(&library_path(name)?)))
    }
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// Fills in `{KEY}`, takes `'…'` and a character after `\` as they are. One pass, like the
/// installers do it: what was filled in is not searched again.
pub(crate) fn fill_in(pattern: &str, values: &HashMap<String, String>) -> LoaderResult<String> {
    let bad = || LoaderError::Parse(format!("Angabe im Installer: {pattern}"));
    let mut out = String::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        let end = match c {
            '\\' => {
                out.push(chars.next().ok_or_else(bad)?);
                continue;
            }
            '{' => '}',
            '\'' => '\'',
            _ => {
                out.push(c);
                continue;
            }
        };
        let mut inner = String::new();
        loop {
            match chars.next().ok_or_else(bad)? {
                '\\' => inner.push(chars.next().ok_or_else(bad)?),
                c if c == end => break,
                c => inner.push(c),
            }
        }
        if end == '}' {
            out.push_str(values.get(&inner).ok_or_else(bad)?);
        } else {
            out.push_str(&inner);
        }
    }
    Ok(out)
}

/// What a step needs besides its own data.
pub(crate) struct Game<'a> {
    pub minecraft: &'a str,
    pub client_jar: &'a Path,
    pub installer: &'a Path,
}

/// The values for the steps. `files`: data that lies in the installer, already unpacked.
pub(crate) fn values(
    recipe: &Recipe,
    files: &[(String, String, PathBuf)],
    places: &Places,
    game: &Game<'_>,
) -> LoaderResult<HashMap<String, String>> {
    let mut out = HashMap::new();
    for (key, value) in &recipe.data {
        let value = match (is_library(value), literal(value)) {
            (Some(name), _) => places.library(name)?,
            (_, Some(text)) => text.to_string(),
            _ => files.iter().find(|(k, ..)| k == key).map(|(.., p)| text(p)).unwrap_or_default(),
        };
        out.insert(key.clone(), value);
    }
    for (key, value) in [
        ("SIDE", "client".to_string()),
        ("MINECRAFT_JAR", text(game.client_jar)),
        ("MINECRAFT_VERSION", game.minecraft.to_string()),
        ("ROOT", text(&places.work)),
        ("INSTALLER", text(game.installer)),
        ("LIBRARY_DIR", text(&places.made())),
    ] {
        out.insert(key.into(), value);
    }
    Ok(out)
}

/// Files that steps make: path below `libraries/` → SHA1, if the installer says which.
pub(crate) type Results = HashMap<String, Option<String>>;

/// What a step makes: the results it announces, and the libraries it names that nothing gave or
/// made before (many steps only say `--output {FILE}`).
fn results_of(
    step: &Step,
    recipe: &Recipe,
    values: &HashMap<String, String>,
    known: &HashSet<String>,
) -> LoaderResult<Results> {
    let library = |text: &str| {
        let key = text.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
        let value = key.and_then(|k| recipe.data.get(k)).map_or(text, String::as_str);
        is_library(value).map(library_path).transpose()
    };
    let mut out = Results::new();
    for (file, sha1) in &step.outputs {
        let outside = || LoaderError::Unsafe(format!("Ergebnis außerhalb der Bibliotheken: {file}"));
        out.insert(library(file)?.ok_or_else(outside)?, Some(fill_in(sha1, values)?.to_ascii_lowercase()));
    }
    // This one only makes the folder for a file.
    if step.args.iter().any(|a| a == "CREATE_PARENTS") {
        return Ok(out);
    }
    for arg in &step.args {
        if let Some(path) = library(arg)?.filter(|p| !known.contains(p)) {
            // The version file can know the checksum as well.
            out.entry(path).or_insert_with_key(|path| recipe.made(path).map(str::to_string));
        }
    }
    Ok(out)
}

/// A step that has to run.
pub(crate) struct Planned<'a> {
    pub step: &'a Step,
    pub results: Results,
}

/// The steps that have to run. A step whose results are all there and right is left out; they
/// count as given then. Returns all results as well.
pub(crate) fn plan<'a>(
    recipe: &'a Recipe,
    places: &mut Places,
    values: &HashMap<String, String>,
) -> LoaderResult<(Vec<Planned<'a>>, Results)> {
    let mut run = Vec::new();
    let mut all = Results::new();
    let mut known = places.given.clone();
    for step in &recipe.steps {
        let results = results_of(step, recipe, values, &known)?;
        known.extend(results.keys().cloned());
        all.extend(results.clone());
        let done = |(path, sha1): (&String, &Option<String>)| is_right(&places.libraries.join(path), sha1.as_deref());
        if !results.is_empty() && results.iter().all(done) {
            places.given.extend(results.into_keys());
        } else {
            run.push(Planned { step, results });
        }
    }
    for lib in &recipe.libs {
        if matches!(lib.source, Source::Made { .. }) && !all.contains_key(&lib.path) {
            return Err(LoaderError::Parse(format!("{} fehlt im Installer", lib.name)));
        }
    }
    Ok((run, all))
}

/// `Main-Class` of a jar (its manifest wraps long lines).
fn main_class(jar: &Path) -> LoaderResult<String> {
    let manifest = InstallerJar::open(jar)?.text("META-INF/MANIFEST.MF")?.unwrap_or_default();
    let lines = manifest.replace("\r\n", "\n").replace('\r', "\n").replace("\n ", "");
    lines
        .lines()
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case("Main-Class"))
        .map(|(_, class)| class.trim().to_string())
        .filter(|class| !class.is_empty())
        .ok_or_else(|| LoaderError::Parse(format!("{} ist kein Programm", text(jar))))
}

/// Forge 1.14.3: a step that takes Mojang's realms library out of a `libraries/` folder and
/// writes its result next to it. By itself it would use the real folder, and later it would take
/// a half file for a finished one.
fn makes_realms(step: &Step) -> bool {
    step.args.iter().any(|a| a == "DEOBF_REALMS")
}

/// Program arguments of a step, everything filled in.
pub(crate) fn arguments(step: &Step, places: &Places, values: &HashMap<String, String>) -> LoaderResult<Vec<String>> {
    let filled = step.args.iter().map(|a| match is_library(a) {
        Some(name) => places.library(name),
        None => fill_in(a, values),
    });
    let mut args = filled.collect::<LoaderResult<Vec<_>>>()?;
    if makes_realms(step) {
        args.extend(["--libs".to_string(), text(&places.made())]);
    }
    Ok(args)
}

/// `--task DOWNLOAD_MOJMAPS` without anything special: the file to write. The launcher loads
/// it itself then (Mojang's list of class names), with checksum and with new attempts.
pub(crate) fn plain_mappings<'a>(args: &'a [String], minecraft: &str) -> Option<&'a Path> {
    let after = |option: &str| {
        let at = args.iter().step_by(2).position(|a| a == option)?;
        args.get(at * 2 + 1).map(String::as_str)
    };
    let plain = args.len() == 8
        && after("--task") == Some("DOWNLOAD_MOJMAPS")
        && after("--side") == Some("client")
        && after("--version") == Some(minecraft);
    after("--output").filter(|_| plain).map(Path::new)
}

/// Runs a step and waits for its end. Its output goes to `log`.
pub(crate) async fn run(
    java: &Path,
    step: &Step,
    args: &[String],
    places: &Places,
    log: &Path,
    cancel: &Cancel,
) -> LoaderResult<()> {
    let Some(realms) = places.realms.as_ref().filter(|_| makes_realms(step)) else {
        return run_java(java, step, args, places, log, cancel).await;
    };
    // Only lent to the step: it is not a result.
    let copy = places.made().join(realms);
    if let Some(dir) = copy.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::copy(places.libraries.join(realms), &copy)?;
    run_java(java, step, args, places, log, cancel).await?;
    Ok(std::fs::remove_file(&copy)?)
}

async fn run_java(
    java: &Path,
    step: &Step,
    args: &[String],
    places: &Places,
    log: &Path,
    cancel: &Cancel,
) -> LoaderResult<()> {
    let failed = |detail: String| LoaderError::Install { step: step.label(), detail };
    let jar = places.libraries.join(library_path(&step.jar)?);
    let mut classpath = vec![jar.clone()];
    for name in &step.classpath {
        let file = places.file(&library_path(name)?);
        if !classpath.contains(&file) {
            classpath.push(file);
        }
    }
    if let Some(missing) = classpath.iter().find(|p| !p.is_file()) {
        return Err(failed(format!("{} fehlt", text(missing))));
    }
    let mut cp = OsString::new();
    for (i, file) in classpath.iter().enumerate() {
        if i > 0 {
            cp.push(if cfg!(windows) { ";" } else { ":" });
        }
        cp.push(file);
    }
    let main = main_class(&jar)?;

    let mut out = File::options().create(true).append(true).open(log)?;
    writeln!(out, "\n---- {}\n{main} {}", step.label(), args.join(" "))?;
    let start = out.metadata()?.len();
    let mut c = tokio::process::Command::new(java);
    c.arg("-Djava.awt.headless=true")
        .arg("-cp")
        .arg(cp)
        .arg(main)
        .args(args)
        .current_dir(&places.work)
        .stdin(std::process::Stdio::null())
        .stdout(out.try_clone()?)
        .stderr(out)
        .kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = dbl_core::program::start(|| c.spawn()).map_err(|e| failed(e.to_string()))?;
    let end = tokio::select! {
        status = child.wait() => Ok(status.map_err(|e| failed(e.to_string()))?),
        () = cancel.cancelled() => Err(LoaderError::Cancelled),
        () = tokio::time::sleep(LIMIT) => Err(failed("dauert zu lange".into())),
    };
    match end {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(failed(format!("{status}, {}", last_words(log, start)))),
        Err(e) => {
            // Wait for the end: until then Windows does not let go of its files.
            let _ = child.kill().await;
            Err(e)
        }
    }
}

/// The line of a failed step that says most: the exception, otherwise the last one.
fn last_words(log: &Path, start: u64) -> String {
    let read = || -> std::io::Result<String> {
        let mut f = File::open(log)?;
        let from = start.max(f.metadata()?.len().saturating_sub(16 * 1024));
        f.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    let all = read().unwrap_or_default();
    let lines: Vec<&str> = all.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let cause = |l: &&&str| !l.starts_with("at ") && (l.contains("Exception") || l.contains("Error"));
    let cause = lines.iter().rev().find(cause);
    cause.or(lines.last()).map(|l| l.chars().take(300).collect()).unwrap_or_else(|| "keine Ausgabe".into())
}

/// Checks the results of a step that just ran.
pub(crate) fn check_results(planned: &Planned<'_>, places: &Places) -> LoaderResult<()> {
    for (path, sha1) in &planned.results {
        let file = places.file(path);
        if !file.is_file() || !file_is_valid(&file, sha1.as_deref(), None) {
            let is = if file.is_file() { "hat die falsche Prüfsumme" } else { "fehlt" };
            return Err(LoaderError::Install { step: planned.step.label(), detail: format!("{path} {is}") });
        }
    }
    Ok(())
}

/// All files below `dir`, with `/` between the folders.
fn files_below(dir: &Path) -> LoaderResult<Vec<String>> {
    let mut out = Vec::new();
    let mut folders = vec![(dir.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = folders.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && prefix.is_empty() => break,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let path = format!("{prefix}{}", name.to_string_lossy());
            // Links are neither: nothing outside of this folder is moved.
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push((entry.path(), format!("{path}/")));
            } else if kind.is_file() && safe_relative(&path).is_ok() {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The SHA1 of a file made here, kept next to it: installers do not announce all of them.
fn note_of(file: &Path) -> PathBuf {
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(".sha1");
    file.with_file_name(name)
}

/// Is a file that was made earlier there and right? Without a known SHA1 it is compared with
/// the one noted when it was made.
pub(crate) fn is_right(file: &Path, sha1: Option<&str>) -> bool {
    match sha1 {
        Some(_) => file_is_valid(file, sha1, None),
        None => std::fs::read_to_string(note_of(file)).is_ok_and(|s| file_is_valid(file, Some(s.trim()), None)),
    }
}

/// Moves what this run made to `libraries/` and adds to `results` what no step had named. Files
/// that are there already and right stay: other versions use them as well, maybe even in a
/// running game. (Two builds for the same Minecraft version make the same files, only the bytes
/// can differ.)
pub(crate) fn keep_results(places: &Places, results: &mut Results) -> LoaderResult<()> {
    for path in files_below(&places.made())? {
        let (from, to) = (places.made().join(&path), places.libraries.join(&path));
        let sha1 = results.entry(path).or_default();
        if is_right(&to, sha1.as_deref()) {
            continue;
        }
        let made = sha1_file(&from)?;
        if !file_is_valid(&to, Some(&made), None) {
            move_file(&from, &to)?;
        }
        if sha1.is_none() {
            write_atomic(&note_of(&to), made.as_bytes())?;
        }
    }
    Ok(())
}

/// `rename`, or a copy if the folders are on different drives (a linked `libraries/`).
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // On the disk before the version file says that it is there.
    if let Ok(f) = File::options().write(true).open(from) {
        let _ = f.sync_all();
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let part = part_of(to);
    std::fs::copy(from, &part)?;
    std::fs::rename(&part, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn replacements_like_the_installers_do_them() {
        let v = map(&[("ROOT", "/home/{SIDE}/a'b\\c"), ("SIDE", "client"), ("A}", "x")]);
        assert_eq!(fill_in("{ROOT}/libraries/", &v).unwrap(), "/home/{SIDE}/a'b\\c/libraries/", "only one pass");
        assert_eq!(fill_in("--{SIDE}-{SIDE}", &v).unwrap(), "--client-client");
        assert_eq!(fill_in("'{SIDE}' \\{\\'\\\\", &v).unwrap(), "{SIDE} {'\\");
        assert_eq!(fill_in("{A\\}}", &v).unwrap(), "x");
        assert_eq!(fill_in("", &v).unwrap(), "");
        for bad in ["{NOPE}", "{SIDE", "'open", "x\\", "{A\\"] {
            assert_eq!(fill_in(bad, &v).unwrap_err().code(), "LOADER_FAILED", "{bad}");
        }
    }

    #[test]
    fn a_step_never_writes_beside_its_folder() {
        let step = |args: &str| -> Step {
            serde_json::from_value(serde_json::json!({
                "jar": "a:b:1", "args": args.split(' ').collect::<Vec<_>>()
            }))
            .unwrap()
        };
        let given = HashSet::from(["a/given/1/given-1.zip".to_string()]);
        let places = Places { libraries: "/lib".into(), work: "/work".into(), given, realms: None };
        let v = map(&[("MINECRAFT_JAR", "/versions/1.14.3/1.14.3.jar")]);
        let args = |text: &str| arguments(&step(text), &places, &v).unwrap().join(" ").replace('\\', "/");
        assert_eq!(
            args("--in [a:given:1@zip] --out [a:made:1:x]"),
            "--in /lib/a/given/1/given-1.zip --out /work/libraries/a/made/1/made-1-x.jar"
        );
        assert_eq!(
            args("--task DEOBF_REALMS --mc {MINECRAFT_JAR}"),
            "--task DEOBF_REALMS --mc /versions/1.14.3/1.14.3.jar --libs /work/libraries"
        );
    }

    #[test]
    fn the_plain_download_of_the_mappings_is_recognized() {
        let args = |text: &str| text.split(' ').map(str::to_string).collect::<Vec<_>>();
        let plain = args("--task DOWNLOAD_MOJMAPS --version 1.20.1 --side client --output /l/m.txt");
        assert_eq!(plain_mappings(&plain, "1.20.1"), Some(Path::new("/l/m.txt")));
        for other in [
            "--task DOWNLOAD_MOJMAPS --sanitize --version 1.20.1 --side client --output /l/m.txt",
            "--task DOWNLOAD_MOJMAPS --version 1.20.1 --side server --output /l/m.txt",
            "--task DOWNLOAD_MOJMAPS --version 1.20.2 --side client --output /l/m.txt",
            "--task DOWNLOAD_MOJMAPS --version 1.20.1 --side client",
            "--task MERGE_MAPPING --version 1.20.1 --side client --output /l/m.txt",
        ] {
            assert_eq!(plain_mappings(&args(other), "1.20.1"), None, "{other}");
        }
    }

    #[test]
    fn the_cause_of_a_failure_is_found_in_the_log() {
        let log = std::env::temp_dir().join(format!("dbl-last-words-{}", std::process::id()));
        let before = "java.lang.OldException: from the step before\n";
        std::fs::write(
            &log,
            format!("{before}Reading\nException in thread \"main\" java.io.IOException: full\n\tat x.Y\n"),
        )
        .unwrap();
        assert_eq!(last_words(&log, before.len() as u64), "Exception in thread \"main\" java.io.IOException: full");
        std::fs::write(&log, "a\nb\n\n").unwrap();
        assert_eq!(last_words(&log, 0), "b");
        assert_eq!(last_words(&log, 9), "keine Ausgabe");
        std::fs::remove_file(&log).unwrap();
    }
}
