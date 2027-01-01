//! The launch command from Mojang's version file.
//!
//! Order like the official launcher: memory and the user's own JVM arguments, the JVM
//! arguments of the version (or the classic defaults for old versions), the logging
//! configuration, the main class, then the game arguments.
//!
//! All `${…}` placeholders are replaced in ONE pass: a value (a folder name, a player name)
//! is never searched again, so a folder called `${auth_access_token}` stays a folder name.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use dbl_auth::launch::{LaunchAuth, TokenMasker};
use dbl_core::instance::{Memory, Resolution};
use dbl_core::paths::DataDirs;
use dbl_download::plan::{safe_id, safe_relative};
use dbl_download::rules::{allowed, Rule};
use dbl_download::version::{maven_path, Artifact, Library, VersionJson};
use dbl_download::Os;
use serde_json::Value;

use crate::{LaunchError, LaunchResult};

/// Name the game reports as its launcher (`-Dminecraft.launcher.brand`).
pub const LAUNCHER_NAME: &str = "darkbot-launcher";

/// Start straight into a world or onto a server (Quick Play, Minecraft 1.20 and newer;
/// a server also works on old versions via `--server`/`--port`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickPlay {
    /// Folder name of the world in `saves/`.
    Singleplayer(String),
    /// `host` or `host:port`
    Multiplayer(String),
    /// Realm id
    Realms(String),
}

/// Everything the command is built from.
#[derive(Debug, Clone)]
pub struct LaunchInput<'a> {
    pub version: &'a VersionJson,
    pub dirs: &'a DataDirs,
    pub os: &'a Os,
    /// `java`/`javaw` binary
    pub java: &'a Path,
    pub game_dir: &'a Path,
    pub natives_dir: &'a Path,
    /// `${game_assets}` of old versions (virtual asset folder or `<game>/resources`).
    pub game_assets: PathBuf,
    pub memory: Memory,
    /// The instance's own JVM arguments (after the memory, so they can override it).
    pub extra_jvm: &'a [String],
    pub resolution: Option<Resolution>,
    pub quick_play: Option<&'a QuickPlay>,
    /// Extra environment variables of the instance.
    pub env: Vec<(String, String)>,
}

/// A ready command: program and arguments as a list (never through a shell).
/// `Debug` shows no arguments (they contain the token); use [`LaunchCommand::display`].
#[derive(Clone, PartialEq, Eq)]
pub struct LaunchCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
}

impl std::fmt::Debug for LaunchCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaunchCommand")
            .field("program", &self.program)
            .field("args", &format_args!("[{} Argumente, verborgen]", self.args.len()))
            .field("cwd", &self.cwd)
            .finish()
    }
}

impl LaunchCommand {
    /// For the log and the UI: the token masked, arguments with spaces in quotes.
    pub fn display(&self, masker: &TokenMasker) -> String {
        let quote = |s: &str| if s.contains(' ') { format!("\"{s}\"") } else { s.to_string() };
        let mut out = quote(&self.program.display().to_string());
        for a in &self.args {
            out.push(' ');
            out.push_str(&quote(a));
        }
        masker.mask(&out)
    }
}

fn artifact_path(lib: &Library, a: Option<&Artifact>) -> LaunchResult<PathBuf> {
    let rel = match a.and_then(|a| a.path.clone()) {
        Some(p) => p,
        None => maven_path(&lib.name).ok_or_else(|| LaunchError::Unsafe(format!("Bibliotheksname: {}", lib.name)))?,
    };
    safe_relative(&rel).map_err(|e| LaunchError::Unsafe(e.to_string()))
}

/// Libraries on the classpath in file order, each once, the client jar last. Libraries of
/// old versions with `natives` also go on it with their `artifact` (if they have one, like the
/// official launcher); their native classifier jar is unpacked instead (see [`native_jars`]).
pub fn classpath(v: &VersionJson, dirs: &DataDirs, os: &Os) -> LaunchResult<Vec<PathBuf>> {
    let none = HashMap::new();
    let libs = dirs.libraries();
    let mut out: Vec<PathBuf> = Vec::new();
    for lib in v.libraries.iter().filter(|l| allowed(&l.rules, os, &none)) {
        // Old native-only entries without download information: nothing for the classpath.
        if lib.natives.is_some() && lib.downloads.is_none() {
            continue;
        }
        let artifact = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        // A library with downloads but without an artifact has nothing for the classpath.
        if lib.downloads.is_some() && artifact.is_none() {
            continue;
        }
        let p = libs.join(artifact_path(lib, artifact)?);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    // A loader version runs its base version's client jar.
    let jar = safe_id(v.jar_id()).map_err(|e| LaunchError::Unsafe(e.to_string()))?;
    out.push(dirs.versions().join(jar).join(format!("{jar}.jar")));
    Ok(out)
}

/// Apple Silicon and a version without ARM natives (up to 1.18): it runs only as Intel
/// program through Rosetta, with an Intel Java and the Intel libraries (like the official launcher).
pub fn needs_rosetta(v: &VersionJson, os: &Os) -> bool {
    if !(os.name == "osx" && os.arch == "arm64") {
        return false;
    }
    let none = HashMap::new();
    let libs: Vec<&Library> = v.libraries.iter().filter(|l| allowed(&l.rules, os, &none)).collect();
    let arm = libs.iter().any(|l| l.name.contains("natives-macos-arm64"));
    let intel = libs.iter().any(|l| {
        l.name.contains("natives-macos")
            || l.name.contains("natives-osx")
            || l.natives.as_ref().is_some_and(|n| n.contains_key("osx"))
    });
    intel && !arm
}

/// Native jars of old versions for this system (`natives-windows-64` …).
pub fn native_jars(v: &VersionJson, dirs: &DataDirs, os: &Os) -> LaunchResult<Vec<PathBuf>> {
    let none = HashMap::new();
    let mut out = Vec::new();
    for lib in v.libraries.iter().filter(|l| allowed(&l.rules, os, &none)) {
        let Some(classifier) = lib.natives.as_ref().and_then(|n| n.get(os.name)) else { continue };
        let key = classifier.replace("${arch}", os.bits());
        if let Some(a) = lib.downloads.as_ref().and_then(|d| d.classifiers.as_ref()).and_then(|c| c.get(&key)) {
            let p = dirs.libraries().join(artifact_path(lib, Some(a))?);
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    Ok(out)
}

/// Strings of an `arguments.jvm`/`arguments.game` list whose rules apply here.
fn collect(list: Option<&Value>, os: &Os, features: &HashMap<String, bool>) -> LaunchResult<Vec<String>> {
    let bad = || LaunchError::Parse("Start-Argumente".into());
    let Some(list) = list else { return Ok(Vec::new()) };
    let items = list.as_array().ok_or_else(bad)?;
    let mut out = Vec::new();
    for item in items {
        match item {
            Value::String(s) => out.push(s.clone()),
            Value::Object(o) => {
                let rules: Vec<Rule> = match o.get("rules") {
                    Some(r) => serde_json::from_value(r.clone()).map_err(|e| LaunchError::Parse(e.to_string()))?,
                    None => Vec::new(),
                };
                if !allowed(&rules, os, features) {
                    continue;
                }
                match o.get("value") {
                    Some(Value::String(s)) => out.push(s.clone()),
                    Some(Value::Array(vs)) => {
                        for v in vs {
                            out.push(v.as_str().ok_or_else(bad)?.to_string());
                        }
                    }
                    _ => return Err(bad()),
                }
            }
            _ => return Err(bad()),
        }
    }
    Ok(out)
}

/// What old versions (without `arguments.jvm`) get, like the official launcher.
fn legacy_jvm(os: &Os) -> Vec<String> {
    let mut v = Vec::new();
    if os.name == "windows" {
        v.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into());
    }
    if os.arch == "x86" {
        v.push("-Xss1M".into());
    }
    for a in [
        "-Djava.library.path=${natives_directory}",
        "-Dminecraft.launcher.brand=${launcher_name}",
        "-Dminecraft.launcher.version=${launcher_version}",
        "-cp",
        "${classpath}",
    ] {
        v.push(a.into());
    }
    v
}

/// Replaces every `${name}` found in `map` in one pass; unknown placeholders stay.
pub fn substitute(arg: &str, map: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(arg.len());
    let mut rest = arg;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                let key = &after[..end];
                match map.get(key) {
                    Some(v) => out.push_str(v),
                    None => {
                        out.push_str("${");
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// `host`, `host:port`, `[v6]` or `[v6]:port` → `--server host --port port`.
fn server_args(addr: &str) -> [String; 4] {
    let addr = addr.trim();
    let (host, port) = if let Some(rest) = addr.strip_prefix('[') {
        match rest.split_once(']') {
            Some((h, p)) => (h.to_string(), p.strip_prefix(':').unwrap_or("25565").to_string()),
            None => (rest.to_string(), "25565".to_string()),
        }
    } else if addr.matches(':').count() == 1 {
        let (h, p) = addr.split_once(':').unwrap_or((addr, "25565"));
        (h.to_string(), p.to_string())
    } else {
        // No port, or a bare IPv6 address.
        (addr.to_string(), "25565".to_string())
    };
    ["--server".into(), host, "--port".into(), port]
}

fn path_str(p: &Path) -> String {
    p.display().to_string()
}

/// Builds the complete command.
pub fn build(input: &LaunchInput<'_>, auth: &LaunchAuth) -> LaunchResult<LaunchCommand> {
    let v = input.version;
    let os = input.os;
    let arguments = v.arguments.as_ref();
    let modern_jvm = arguments.and_then(|a| a.get("jvm"));
    let modern_game = arguments.and_then(|a| a.get("game"));
    if modern_game.is_none() && v.minecraft_arguments.is_none() {
        return Err(LaunchError::Parse("keine Start-Argumente".into()));
    }

    let mut features: HashMap<String, bool> = HashMap::new();
    features.insert("is_demo_user".into(), false);
    features.insert("has_custom_resolution".into(), input.resolution.is_some());
    features.insert("has_quick_plays_support".into(), false);
    let qp = input.quick_play;
    features.insert("is_quick_play_singleplayer".into(), matches!(qp, Some(QuickPlay::Singleplayer(_))));
    features.insert("is_quick_play_multiplayer".into(), matches!(qp, Some(QuickPlay::Multiplayer(_))));
    features.insert("is_quick_play_realms".into(), matches!(qp, Some(QuickPlay::Realms(_))));

    let mem = input.memory;
    let mut args = vec![format!("-Xms{}M", mem.min_mb), format!("-Xmx{}M", mem.max_mb)];
    // The instance's own JVM arguments are inserted here AFTER the replacement (see below):
    // after the memory (they may change it), before the protection below (they may not undo it).
    let extra_at = args.len();
    // Harmless everywhere, protects old log4j versions (Log4Shell) on top of Mojang's fixed configs.
    args.push("-Dlog4j2.formatMsgNoLookups=true".into());
    match modern_jvm {
        Some(list) => args.extend(collect(Some(list), os, &features)?),
        None => args.extend(legacy_jvm(os)),
    }
    // Forge and NeoForge sort out the original client jar by its name, `${version_name}.jar`; the
    // patched one takes its place. Here it is called like the Minecraft version.
    if v.jar_id() != v.id {
        for a in args.iter_mut().filter(|a| a.starts_with("-DignoreList=")) {
            a.push_str(&format!(",{}.jar", v.jar_id()));
        }
    }
    let mut log_config = None;
    if let Some(client) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let id = safe_id(&client.file.id).map_err(|e| LaunchError::Unsafe(e.to_string()))?;
        let file = input.dirs.assets().join("log_configs").join(id);
        if file.is_file() {
            // `${path}` is replaced together with all others (one pass).
            args.push(client.argument.clone());
            log_config = Some(file);
        }
    }
    args.push(v.main_class.clone());

    match modern_game {
        Some(list) => {
            let game = collect(Some(list), os, &features)?;
            let has_quick_server = game.iter().any(|a| a == "--quickPlayMultiplayer");
            args.extend(game);
            // 1.13 – 1.19: no Quick Play yet, but `--server`/`--port` works.
            if let (Some(QuickPlay::Multiplayer(addr)), false) = (qp, has_quick_server) {
                args.extend(server_args(addr));
            }
        }
        None => {
            let text = v.minecraft_arguments.as_deref().unwrap_or_default();
            args.extend(text.split_whitespace().map(str::to_string));
            if let Some(r) = input.resolution {
                args.extend(["--width".into(), r.width.to_string(), "--height".into(), r.height.to_string()]);
            }
            // Old versions: join a server directly.
            if let Some(QuickPlay::Multiplayer(addr)) = qp {
                args.extend(server_args(addr));
            }
        }
    }
    if input.resolution.is_some_and(|r| r.fullscreen) {
        args.push("--fullscreen".into());
    }

    let cp = classpath(v, input.dirs, os)?;
    let sep = if os.name == "windows" { ";" } else { ":" };
    let (width, height) = input.resolution.map(|r| (r.width, r.height)).unwrap_or((854, 480));
    let mut map: HashMap<&str, String> = HashMap::new();
    for (k, val) in auth.values() {
        // `${auth_uuid}` → `auth_uuid`
        let key = k.trim_start_matches("${").trim_end_matches('}');
        map.insert(key, val);
    }
    map.insert("natives_directory", path_str(input.natives_dir));
    map.insert("launcher_name", LAUNCHER_NAME.into());
    map.insert("launcher_version", dbl_core::brand::VERSION.into());
    map.insert("classpath", cp.iter().map(|p| path_str(p)).collect::<Vec<_>>().join(sep));
    map.insert("classpath_separator", sep.into());
    map.insert("library_directory", path_str(&input.dirs.libraries()));
    map.insert("version_name", v.id.clone());
    map.insert("version_type", if v.kind.is_empty() { "release".into() } else { v.kind.clone() });
    map.insert("game_directory", path_str(input.game_dir));
    map.insert("assets_root", path_str(&input.dirs.assets()));
    map.insert("assets_index_name", v.asset_index.id.clone());
    map.insert("game_assets", path_str(&input.game_assets));
    map.insert("resolution_width", width.to_string());
    map.insert("resolution_height", height.to_string());
    if let Some(file) = &log_config {
        map.insert("path", path_str(file));
    }
    match qp {
        Some(QuickPlay::Singleplayer(w)) => map.insert("quickPlaySingleplayer", w.clone()),
        Some(QuickPlay::Multiplayer(s)) => map.insert("quickPlayMultiplayer", s.clone()),
        Some(QuickPlay::Realms(r)) => map.insert("quickPlayRealms", r.clone()),
        None => None,
    };

    let mut args: Vec<String> = args.iter().map(|a| substitute(a, &map)).collect();
    // Own arguments as typed (not searched for placeholders): after the memory, so they can override it.
    args.splice(extra_at..extra_at, input.extra_jvm.iter().cloned());

    Ok(LaunchCommand {
        program: input.java.to_path_buf(),
        args,
        cwd: input.game_dir.to_path_buf(),
        env: input.env.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_pass_substitution() {
        let mut m = HashMap::new();
        m.insert("game_directory", "/home/x/${auth_access_token}".to_string());
        m.insert("auth_access_token", "SECRET".to_string());
        assert_eq!(substitute("--gameDir=${game_directory}", &m), "--gameDir=/home/x/${auth_access_token}");
        assert_eq!(substitute("${auth_access_token}", &m), "SECRET");
        assert_eq!(substitute("a ${unknown} b ${", &m), "a ${unknown} b ${");
        assert_eq!(substitute("plain", &m), "plain");
    }

    #[test]
    fn server_addresses() {
        assert_eq!(server_args("play.x.net"), ["--server", "play.x.net", "--port", "25565"]);
        assert_eq!(server_args("play.x.net:25570"), ["--server", "play.x.net", "--port", "25570"]);
        assert_eq!(server_args("[2001:db8::1]:25566"), ["--server", "2001:db8::1", "--port", "25566"]);
        assert_eq!(server_args("2001:db8::1"), ["--server", "2001:db8::1", "--port", "25565"]);
    }
}
