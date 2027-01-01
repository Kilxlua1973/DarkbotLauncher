//! Forge and NeoForge against a mock server, with tiny installers made here. In place of Java a
//! small shell script runs the steps.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

use dbl_core::paths::DataDirs;
use dbl_download::hash::{sha1_bytes, to_hex};
#[cfg(unix)]
use dbl_download::plan::{plan_version, UrlPolicy};
use dbl_download::{Cancel, Options, Os, Progress, Report};
use dbl_launch::prepare::{missing_files, read_version};
use dbl_loaders::{LoaderClient, LoaderKind, LoaderResult};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT: &[u8] = b"the client";
const PATCH: &[u8] = b" and a patch";
const MAPPINGS: &[u8] = b"a.b -> c.d";
/// A game without sounds
const INDEX: &[u8] = b"{\"objects\":{}}";

/// `-Djava.awt.headless=true -cp <class path> <main class> <arguments>`
#[cfg(unix)]
const JAVA: &str = r#"#!/bin/sh
echo "$4|$3" >> "$(dirname "$0")/calls"
main=$4
shift 4
echo "args: $*"
[ "$main" = test.Wait ] && exec sleep 60
if [ "$main" = test.Fail ]; then
    echo 'Exception in thread "main" java.lang.IllegalStateException: no luck' >&2
    exit 3
fi
if [ "$main" = test.Realms ]; then
    while [ $# -gt 2 ]; do shift; done
    [ "$1" = --libs ] && cat "$2/com/mojang/realms/1.14.17/realms-1.14.17.jar" - \
        > "$2/com/mojang/realms/1.14.17/realms-1.14.17-2019.jar" << END
 with other names
END
    exit
fi
while [ $# -gt 1 ]; do
    case $1 in
        --in) in=$2 ;;
        --with) with=$2 ;;
        --out) out=$2 ;;
        --more) more=$2 ;;
    esac
    shift 2
done
mkdir -p "$(dirname "$out")"
cat "$in" "$with" > "$out"
[ "$main" = test.Newer ] && echo newer >> "$out"
[ -z "$more" ] || { mkdir -p "$(dirname "$more")"; cp "$with" "$more"; }
"#;

fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn program(main: &str) -> Vec<u8> {
    jar(&[("META-INF/MANIFEST.MF", format!("Manifest-Version: 1.0\r\nMain-Class: {main}\r\n\r\n").as_bytes())])
}

/// A launcher folder with an installed Minecraft, and the servers.
struct World {
    server: MockServer,
    client: LoaderClient,
    home: PathBuf,
    dirs: DataDirs,
    cancel: Cancel,
}

impl World {
    async fn new(name: &str, minecraft: &str) -> Self {
        let server = MockServer::start().await;
        // As Windows user names can be, and with a sign the installers use for something else.
        let home = std::env::temp_dir().join(format!("dbl forge {{äöü}} {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let dirs = DataDirs::in_home(&home);
        let folder = dirs.versions().join(minecraft);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{minecraft}.jar")), CLIENT).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(home.join("java"), JAVA).unwrap();
            std::fs::set_permissions(home.join("java"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let w = Self { client: LoaderClient::for_tests(&server.uri()), server, home, dirs, cancel: Cancel::default() };
        w.file("/mojang-data/client.txt", MAPPINGS).await;
        let base = json!({
            "id": minecraft, "type": "release", "mainClass": "net.minecraft.client.main.Main",
            "assets": "1", "assetIndex": {
                "id": "1", "sha1": sha1_bytes(INDEX), "size": INDEX.len(), "url": format!("{}/index.json", w.server.uri())
            },
            "downloads": {
                "client": { "sha1": sha1_bytes(CLIENT), "size": CLIENT.len(), "url": format!("{}/client.jar", w.server.uri()) },
                "client_mappings": {
                    "sha1": sha1_bytes(MAPPINGS), "size": MAPPINGS.len(),
                    "url": format!("{}/mojang-data/client.txt", w.server.uri())
                }
            },
            "libraries": [w.lib("com.google.guava:guava:17.0", b"guava 17", "/mojang")],
        });
        std::fs::write(folder.join(format!("{minecraft}.json")), base.to_string()).unwrap();
        std::fs::create_dir_all(w.dirs.assets().join("indexes")).unwrap();
        std::fs::write(w.dirs.assets().join("indexes/1.json"), INDEX).unwrap();
        let guava = w.dirs.libraries().join("com/google/guava/guava/17.0/guava-17.0.jar");
        std::fs::create_dir_all(guava.parent().unwrap()).unwrap();
        std::fs::write(guava, b"guava 17").unwrap();
        w
    }

    async fn file(&self, at: &str, bytes: &[u8]) {
        let answer = ResponseTemplate::new(200).set_body_bytes(bytes);
        Mock::given(path(at)).respond_with(answer).mount(&self.server).await;
    }

    /// Entry of the new format; the file has to be served with [`Self::file`].
    fn lib(&self, name: &str, bytes: &[u8], server: &str) -> Value {
        let p = dbl_download::version::maven_path(name).unwrap();
        json!({ "name": name, "downloads": { "artifact": {
            "path": p, "url": format!("{}{server}/{p}", self.server.uri()), "sha1": sha1_bytes(bytes), "size": bytes.len()
        }}})
    }

    async fn installer(&self, at: &str, bytes: &[u8]) {
        self.file(at, bytes).await;
        self.file(&format!("{at}.sha1"), sha1_bytes(bytes).as_bytes()).await;
        self.file(&format!("{at}.sha256"), to_hex(&Sha256::digest(bytes)).as_bytes()).await;
    }

    async fn requests(&self) -> usize {
        self.server.received_requests().await.unwrap().len()
    }

    /// Like the app: None if it is installed already.
    async fn install(&self, kind: LoaderKind, minecraft: &str, loader: &str) -> LoaderResult<Option<Report>> {
        let Some(installer) = self.client.prepare(&self.dirs, kind, minecraft, loader, &self.cancel).await? else {
            return Ok(None);
        };
        let progress = watch::channel(Progress::default()).0;
        let java = self.home.join("java");
        let opts = Options { retry_delay: Duration::from_millis(5), ..Options::default() };
        self.client.run_installer(&self.dirs, &installer, &java, opts, progress, &self.cancel).await.map(Some)
    }

    fn version_file(&self, id: &str) -> PathBuf {
        self.dirs.versions().join(id).join(format!("{id}.json"))
    }

    fn library(&self, p: &str) -> PathBuf {
        self.dirs.libraries().join(p)
    }

    /// The programs the steps ran: `<main class>|<class path>`
    #[cfg(unix)]
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.home.join("calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    fn missing(&self, id: &str) -> Vec<PathBuf> {
        missing_files(&read_version(&self.dirs, id).unwrap(), &self.dirs, &Os::current()).unwrap()
    }

    fn end(self) {
        let left: Vec<_> = std::fs::read_dir(self.dirs.cache().join("loaders"))
            .map(|d| d.map(|e| e.unwrap().file_name().into_string().unwrap()).collect())
            .unwrap_or_default();
        assert!(left.iter().all(|name| !name.starts_with("work")), "{left:?}");
        std::fs::remove_dir_all(&self.home).unwrap();
    }
}

const NEO: (LoaderKind, &str, &str) = (LoaderKind::NeoForge, "1.21.1", "21.1.5");
const NEO_JAR: &str = "/neoforge/releases/net/neoforged/neoforge/21.1.5/neoforge-21.1.5-installer.jar";
const PATCHED: &str = "net/neoforged/neoforge/21.1.5/neoforge-21.1.5-client.jar";
const MORE: &str = "net/minecraft/client/1.21.1/client-1.21.1-extra.jar";

/// What is in a new installer.
struct Modern {
    profile: Value,
    version: Value,
    inside: Vec<(String, Vec<u8>)>,
}

impl Modern {
    /// Loads the class names, patches the client and makes one more file without naming its
    /// checksum. One library is in the installer.
    async fn new(w: &World) -> Self {
        let tool = program("test.Patch");
        w.file("/neoforge/test/tool/1/tool-1.jar", &tool).await;
        w.file("/neoforge/test/help/1/help-1.jar", b"help").await;
        w.file("/neoforge/net/neoforged/fml/4/fml-4.jar", b"fml").await;
        let patched = [CLIENT, PATCH].concat();
        let mut embedded = w.lib("net.neoforged:inside:1", b"from the installer", "");
        embedded["downloads"]["artifact"]["url"] = "".into();
        let version = json!({
            "id": "something-else-21.1.5", "inheritsFrom": "1.21.1", "type": "release",
            "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "arguments": { "game": ["--fml.mcVersion", "1.21.1"], "jvm": ["-DlibraryDirectory=${library_directory}"] },
            "libraries": [w.lib("net.neoforged:fml:4", b"fml", "/neoforge"), embedded]
        });
        let profile = json!({
            "spec": 1, "minecraft": "1.21.1", "version": "neoforge-21.1.5", "json": "/version.json",
            "data": {
                "MAPS": { "client": "[net.minecraft:client:1.21.1:mappings@txt]", "server": "x" },
                "PATCHED": { "client": "[net.neoforged:neoforge:21.1.5:client]", "server": "x" },
                "PATCHED_SHA": { "client": format!("'{}'", sha1_bytes(&patched)), "server": "x" },
                "MORE": { "client": "[net.minecraft:client:1.21.1:extra]", "server": "x" },
                "BINPATCH": { "client": "/data/client.lzma", "server": "/data/server.lzma" }
            },
            "processors": [
                { "sides": ["server"], "jar": "test:nowhere:1", "classpath": [], "args": [] },
                { "jar": "test:tool:1", "classpath": ["test:help:1"],
                  "args": ["--task", "DOWNLOAD_MOJMAPS", "--version", "{MINECRAFT_VERSION}", "--side", "{SIDE}",
                           "--output", "{MAPS}"] },
                { "sides": ["client"], "jar": "test:tool:1", "classpath": ["test:help:1", "test:tool:1"],
                  "args": ["--in", "{MINECRAFT_JAR}", "--with", "{BINPATCH}", "--out", "{PATCHED}", "--more", "{MORE}",
                           "--root", "{ROOT}/libraries/", "--maps", "[net.minecraft:client:1.21.1:mappings@txt]"],
                  "outputs": { "{PATCHED}": "{PATCHED_SHA}" } }
            ],
            "libraries": [w.lib("test:tool:1", &tool, "/neoforge"), w.lib("test:help:1", b"help", "/neoforge"),
                          w.lib("net.neoforged:fml:4", b"fml", "/neoforge")]
        });
        let inside = vec![
            ("maven/net/neoforged/inside/1/inside-1.jar".to_string(), b"from the installer".to_vec()),
            ("data/client.lzma".to_string(), PATCH.to_vec()),
        ];
        Self { profile, version, inside }
    }

    fn jar(&self) -> Vec<u8> {
        let (profile, version) = (self.profile.to_string(), self.version.to_string());
        let mut files: Vec<(&str, &[u8])> =
            vec![("install_profile.json", profile.as_bytes()), ("version.json", version.as_bytes())];
        files.extend(self.inside.iter().map(|(n, b)| (n.as_str(), b.as_slice())));
        jar(&files)
    }
}

/// The text of the saved version file.
fn saved(w: &World, id: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(w.version_file(id)).unwrap()).unwrap()
}

#[cfg(unix)]
#[tokio::test]
async fn neoforge_with_steps() {
    let w = World::new("steps", NEO.1).await;
    w.installer(NEO_JAR, &Modern::new(&w).await.jar()).await;
    let report = w.install(NEO.0, NEO.1, NEO.2).await.unwrap().expect("not installed yet");
    // The installer and three libraries.
    assert_eq!((report.downloaded, report.skipped), (4, 0));

    // Mojang's list is loaded without a program, the step for the server is left out.
    let calls = w.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    let (tool, help) = (w.library("test/tool/1/tool-1.jar"), w.library("test/help/1/help-1.jar"));
    assert_eq!(calls[0], format!("test.Patch|{}:{}", tool.display(), help.display()), "each jar once");
    assert_eq!(std::fs::read(w.library(PATCHED)).unwrap(), [CLIENT, PATCH].concat());
    assert_eq!(std::fs::read(w.library(MORE)).unwrap(), PATCH);
    assert_eq!(std::fs::read(w.library("net/neoforged/inside/1/inside-1.jar")).unwrap(), b"from the installer");
    let log = std::fs::read_to_string(w.dirs.logs().join("loader/neoforge-21.1.5.log")).unwrap();
    assert!(log.contains("---- tool\ntest.Patch --in ") && log.contains("args: --in "), "{log}");

    let v = saved(&w, "neoforge-21.1.5");
    assert_eq!((v["id"].as_str(), v["inheritsFrom"].as_str()), (Some("neoforge-21.1.5"), Some("1.21.1")));
    let paths: Vec<&str> = v["loaderFiles"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap()).collect();
    let maps = "net/minecraft/client/1.21.1/client-1.21.1-mappings.txt";
    assert_eq!(paths, ["test/tool/1/tool-1.jar", "test/help/1/help-1.jar", MORE, maps, PATCHED]);

    // The start knows all files; what a step made is not loaded from anywhere.
    assert_eq!(w.missing("neoforge-21.1.5"), Vec::<PathBuf>::new());
    let merged = read_version(&w.dirs, "neoforge-21.1.5").unwrap();
    assert_eq!(merged.jar_id(), "1.21.1");
    let plan = plan_version(&merged, &w.dirs, &Os::current(), UrlPolicy::AnyForTests).unwrap();
    assert!(plan.tasks.iter().all(|t| !t.dest.ends_with(PATCHED) && !t.dest.ends_with(MORE)));

    // Installed: nothing is asked for or done again, not even with other servers.
    let before = w.requests().await;
    assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_none());
    assert_eq!((w.requests().await, w.calls().len()), (before, 1));
    w.end();
}

/// The launcher was killed during a step: its folder is still there, the file of the installer is
/// half and a result has no note of its checksum yet.
#[cfg(unix)]
#[tokio::test]
async fn after_a_killed_run_it_starts_again() {
    let w = World::new("killed", NEO.1).await;
    w.installer(NEO_JAR, &Modern::new(&w).await.jar()).await;
    let old = w.dirs.cache().join("loaders/work-1/libraries");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("evil.jar"), "half").unwrap();
    std::fs::write(w.dirs.cache().join("loaders/installer.jar"), "half").unwrap();
    std::fs::create_dir_all(w.library(MORE).parent().unwrap()).unwrap();
    std::fs::write(w.library(MORE), "half").unwrap();
    w.install(NEO.0, NEO.1, NEO.2).await.unwrap().unwrap();
    assert_eq!(std::fs::read(w.library(MORE)).unwrap(), PATCH);
    assert!(!w.library("evil.jar").exists());
    assert_eq!(w.missing("neoforge-21.1.5"), Vec::<PathBuf>::new());
    w.end();
}

#[cfg(unix)]
#[tokio::test]
async fn repair_brings_back_what_a_step_made() {
    let w = World::new("repair", NEO.1).await;
    w.installer(NEO_JAR, &Modern::new(&w).await.jar()).await;
    w.install(NEO.0, NEO.1, NEO.2).await.unwrap().unwrap();
    for (broken, missing) in [(PATCHED, false), (PATCHED, true), (MORE, false), (MORE, true)] {
        let file = w.library(broken);
        let right = std::fs::read(&file).unwrap();
        if missing {
            std::fs::remove_file(&file).unwrap();
            assert_eq!(w.missing("neoforge-21.1.5"), std::slice::from_ref(&file));
        } else {
            std::fs::write(&file, "half").unwrap();
        }
        let before = w.calls().len();
        assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_some(), "{broken}");
        assert_eq!(std::fs::read(&file).unwrap(), right, "{broken}");
        assert_eq!(w.calls().len(), before + 1, "{broken}");
    }
    // A library from a server is checked with the others by the download.
    std::fs::remove_file(w.library("net/neoforged/fml/4/fml-4.jar")).unwrap();
    assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_none());
    assert_eq!(w.missing("neoforge-21.1.5").len(), 1);
    // The version file of another program: it says nothing about the files of the steps.
    let mut other = saved(&w, "neoforge-21.1.5");
    other.as_object_mut().unwrap().remove("loaderFiles");
    std::fs::write(w.version_file("neoforge-21.1.5"), other.to_string()).unwrap();
    assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_some());
    assert!(saved(&w, "neoforge-21.1.5").get("loaderFiles").is_some());
    w.end();
}

/// Two builds for the same Minecraft that make a file of the same name with different versions of
/// a tool: each goes on with its own (Forge 1.18.2-40.1.93 and 40.3.0).
#[cfg(unix)]
#[tokio::test]
async fn another_version_of_a_tool_makes_its_file_again() {
    let w = World::new("tools", NEO.1).await;
    let renamed = "net/minecraft/client/1.21.1/client-1.21.1-srg.jar";
    for (build, tool, main, content) in [("5", "1", "test.Patch", ""), ("6", "2", "test.Newer", "newer\n")] {
        let mut m = Modern::new(&w).await;
        let bytes = program(main);
        let at = format!("test/rename/{tool}/rename-{tool}.jar");
        w.file(&format!("/neoforge/{at}"), &bytes).await;
        let name = format!("test:rename:{tool}");
        m.profile["libraries"].as_array_mut().unwrap().push(w.lib(&name, &bytes, "/neoforge"));
        m.profile["version"] = format!("neoforge-21.1.{build}").into();
        m.profile["data"]["SRG"] = json!({ "client": "[net.minecraft:client:1.21.1:srg]", "server": "x" });
        m.profile["data"]["PATCHED"]["client"] = format!("[net.neoforged:neoforge:21.1.{build}:client]").into();
        // The patch fits only what its own tool made.
        let patched = [CLIENT, MAPPINGS, content.as_bytes(), PATCH].concat();
        m.profile["data"]["PATCHED_SHA"]["client"] = format!("'{}'", sha1_bytes(&patched)).into();
        let steps = m.profile["processors"].as_array_mut().unwrap();
        steps[2]["args"][1] = "{SRG}".into();
        let rename = json!({ "jar": name, "args": ["--in", "{MINECRAFT_JAR}", "--with", "{MAPS}", "--out", "{SRG}"] });
        steps.insert(2, rename);
        w.installer(&NEO_JAR.replace("21.1.5", &format!("21.1.{build}")), &m.jar()).await;
    }
    w.install(NEO.0, NEO.1, "21.1.5").await.unwrap().unwrap();
    let first = std::fs::read(w.library(renamed)).unwrap();
    assert_eq!(first, [CLIENT, MAPPINGS].concat());
    w.install(NEO.0, NEO.1, "21.1.6").await.unwrap().unwrap();
    // The file of the first one stays: a game may be running with it.
    assert_eq!(std::fs::read(w.library(renamed)).unwrap(), first);
    for build in ["21.1.5", "21.1.6"] {
        assert!(w.install(NEO.0, NEO.1, build).await.unwrap().is_none(), "{build} is complete");
        std::fs::remove_file(w.library(&PATCHED.replace("21.1.5", build))).unwrap();
        assert!(w.install(NEO.0, NEO.1, build).await.unwrap().is_some(), "{build} can be repaired");
    }
    w.end();
}

/// The same content packed by another zlib: taken and remembered, if the jar is whole.
#[cfg(unix)]
#[tokio::test]
async fn a_jar_packed_in_another_way_is_taken() {
    let whole = jar(&[("a/B.class", b"patched class".as_slice())]);
    let packed = |m: &mut Modern, bytes: &[u8]| {
        m.inside.last_mut().unwrap().1 = bytes.to_vec();
        let step = &mut m.profile["processors"][2];
        step["args"] = json!(["--in", "{BINPATCH}", "--with", "/dev/null", "--out", "{PATCHED}"]);
        m.profile["data"]["PATCHED_SHA"]["client"] = format!("'{}'", sha1_bytes(b"packed elsewhere")).into();
    };
    let w = World::new("packed", NEO.1).await;
    let mut modern = Modern::new(&w).await;
    packed(&mut modern, &whole);
    w.installer(NEO_JAR, &modern.jar()).await;
    w.install(NEO.0, NEO.1, NEO.2).await.unwrap().unwrap();
    assert_eq!(std::fs::read(w.library(PATCHED)).unwrap(), whole);
    let v = saved(&w, "neoforge-21.1.5");
    let entry = v["loaderFiles"].as_array().unwrap().iter().find(|f| f["path"] == PATCHED).unwrap();
    assert_eq!(entry["sha1"], sha1_bytes(&whole), "the start knows the real checksum");
    assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_none());
    // Nothing to do again if only the version file is gone; but a broken jar is made again.
    std::fs::remove_file(w.version_file("neoforge-21.1.5")).unwrap();
    w.install(NEO.0, NEO.1, NEO.2).await.unwrap().unwrap();
    assert_eq!(w.calls().len(), 1);
    assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_none());
    std::fs::write(w.library(PATCHED), "half").unwrap();
    w.install(NEO.0, NEO.1, NEO.2).await.unwrap().unwrap();
    assert_eq!((w.calls().len(), std::fs::read(w.library(PATCHED)).unwrap()), (2, whole.clone()));
    w.end();

    let mut broken = whole.clone();
    let at = broken.windows(4).position(|b| b == b"a/B.").unwrap() + 12;
    broken[at] ^= 0xff;
    for bad in [&whole[..whole.len() - 9], &broken[..], b""] {
        let (w, e) = refused("half-jar", |_, m| packed(m, bad)).await;
        assert!(e.to_string().contains("falsche Prüfsumme"), "{e}");
        w.end();
    }
}

/// Forge 49.0.2 looks for `libraries/` in the folder of the game if nobody says where it is.
#[cfg(unix)]
#[tokio::test]
async fn the_start_names_the_library_folder_once() {
    let folder = "-DlibraryDirectory=${library_directory}";
    for (theirs, saved_as) in [
        (json!({ "jvm": [folder, "-Da=b"] }), json!({ "jvm": [folder, "-Da=b"] })),
        (json!({ "jvm": ["-Da=b"] }), json!({ "jvm": ["-Da=b", folder] })),
        // Before Minecraft 1.16.5 there are none.
        (json!({ "game": ["--x"] }), json!({ "game": ["--x"] })),
    ] {
        let w = World::new("folder", NEO.1).await;
        let mut modern = Modern::new(&w).await;
        modern.version["arguments"] = theirs;
        w.installer(NEO_JAR, &modern.jar()).await;
        w.install(NEO.0, NEO.1, NEO.2).await.unwrap().unwrap();
        assert_eq!(saved(&w, "neoforge-21.1.5")["arguments"], saved_as);
        w.end();
    }
}

/// Forge 1.14.3 has a step that reads a library of Minecraft and writes its result next to it.
#[cfg(unix)]
#[tokio::test]
async fn a_step_that_writes_next_to_a_library_of_minecraft() {
    let w = World::new("realms", NEO.1).await;
    let mut modern = Modern::new(&w).await;
    let tool = program("test.Realms");
    w.file("/neoforge/test/realms/1/realms-1.jar", &tool).await;
    modern.profile["libraries"].as_array_mut().unwrap().push(w.lib("test:realms:1", &tool, "/neoforge"));
    let step = json!({ "jar": "test:realms:1", "args": ["--task", "DEOBF_REALMS", "--mc", "{MINECRAFT_JAR}"] });
    modern.profile["processors"].as_array_mut().unwrap().push(step);
    w.installer(NEO_JAR, &modern.jar()).await;
    let mut base = saved(&w, NEO.1);
    base["libraries"].as_array_mut().unwrap().push(w.lib("com.mojang:realms:1.14.17", b"realms", "/mojang"));
    std::fs::write(w.version_file(NEO.1), base.to_string()).unwrap();
    let (theirs, made) =
        ("com/mojang/realms/1.14.17/realms-1.14.17.jar", "com/mojang/realms/1.14.17/realms-1.14.17-2019.jar");
    std::fs::create_dir_all(w.library(theirs).parent().unwrap()).unwrap();
    std::fs::write(w.library(theirs), b"realms").unwrap();

    for _ in 0..2 {
        assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_some());
        assert_eq!(std::fs::read(w.library(made)).unwrap(), b"realms with other names\n");
        // Only the result belongs to the loader, and only it has a note of its checksum.
        let v = saved(&w, "neoforge-21.1.5");
        let has = |p: &str| v["loaderFiles"].as_array().unwrap().iter().any(|f| f["path"] == p);
        assert!(has(made) && !has(theirs), "{v}");
        assert!(w.library(&format!("{made}.sha1")).exists() && !w.library(&format!("{theirs}.sha1")).exists());
        assert!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap().is_none());
        std::fs::remove_file(w.library(made)).unwrap();
        assert_eq!(w.missing("neoforge-21.1.5"), [w.library(made)]);
    }
    assert_eq!(std::fs::read(w.library(theirs)).unwrap(), b"realms");
    w.end();
}

/// The calls of the app in their order, from an empty folder: first what the loader says, then
/// Minecraft, then the installer; and "Repair" later.
#[cfg(unix)]
#[tokio::test]
async fn a_complete_installation_and_a_repair() {
    use dbl_download::install::Installer;
    let w = World::new("complete", NEO.1).await;
    w.installer(NEO_JAR, &Modern::new(&w).await.jar()).await;
    let base = std::fs::read(w.version_file(NEO.1)).unwrap();
    let manifest = json!({
        "latest": { "release": NEO.1, "snapshot": NEO.1 },
        "versions": [{ "id": NEO.1, "type": "release", "url": format!("{}/version.json", w.server.uri()), "time": "t",
                       "releaseTime": "2026-01-01T00:00:00+00:00", "sha1": sha1_bytes(&base), "complianceLevel": 1 }]
    });
    w.file("/manifest.json", manifest.to_string().as_bytes()).await;
    w.file("/version.json", &base).await;
    w.file("/index.json", INDEX).await;
    w.file("/client.jar", CLIENT).await;
    w.file("/mojang/com/google/guava/guava/17.0/guava-17.0.jar", b"guava 17").await;
    std::fs::remove_dir_all(&w.dirs.root).unwrap();

    let http = dbl_download::Downloader::default_client(false).unwrap();
    let game = Installer::for_tests(http, w.dirs.clone(), &w.server.uri(), Os::current());
    let quiet = || watch::channel(Progress::default()).0;
    let opts = Options::default;
    let id = "neoforge-21.1.5";
    let prepare = || w.client.prepare(&w.dirs, NEO.0, NEO.1, NEO.2, &w.cancel);
    let pending = prepare().await.unwrap().expect("not installed yet");
    game.install(NEO.1, opts(), quiet(), w.cancel.clone()).await.unwrap();
    let (progress, seen) = watch::channel(Progress::default());
    w.client.run_installer(&w.dirs, &pending, &w.home.join("java"), opts(), progress, &w.cancel).await.unwrap();
    let last = seen.borrow().clone();
    assert_eq!((last.done_files, last.total_files, last.total_bytes), (2, 2, 0), "both steps");
    dbl_launch::prepare::check_installed(&read_version(&w.dirs, id).unwrap(), &w.dirs, &Os::current()).unwrap();

    // What comes from a server the ordinary download brings back, without the installer.
    for (gone, loaded) in [(&[][..], 0), (&["net/neoforged/fml/4/fml-4.jar", "test/help/1/help-1.jar"][..], 2)] {
        for file in gone {
            std::fs::remove_file(w.library(file)).unwrap();
        }
        assert_eq!(w.missing(id).len(), loaded);
        assert!(prepare().await.unwrap().is_none());
        let base = game.install(NEO.1, opts(), quiet(), w.cancel.clone()).await.unwrap();
        let sum = game.install_profile_libraries(id, base, opts(), quiet(), w.cancel.clone()).await.unwrap();
        assert_eq!((sum.version.as_str(), sum.downloaded), (id, loaded));
        assert!(w.missing(id).is_empty());
    }
    assert_eq!(w.calls().len(), 1);
    w.end();
}

#[cfg(unix)]
#[tokio::test]
async fn two_at_the_same_time_do_it_once() {
    let w = World::new("twice", NEO.1).await;
    w.installer(NEO_JAR, &Modern::new(&w).await.jar()).await;
    let (a, b) = tokio::join!(w.install(NEO.0, NEO.1, NEO.2), w.install(NEO.0, NEO.1, NEO.2));
    let loaded = [a.unwrap().unwrap().downloaded, b.unwrap().unwrap().downloaded];
    assert_eq!((loaded.iter().sum::<usize>(), w.calls().len()), (4, 1));
    w.end();
}

/// Installs a changed installer and returns the error. Nothing may count as installed then.
async fn refused(name: &str, change: impl FnOnce(&World, &mut Modern)) -> (World, dbl_loaders::LoaderError) {
    let w = World::new(name, NEO.1).await;
    let mut modern = Modern::new(&w).await;
    change(&w, &mut modern);
    w.installer(NEO_JAR, &modern.jar()).await;
    let e = match w.install(NEO.0, NEO.1, NEO.2).await {
        Err(e) => e,
        Ok(_) => panic!("{name}: {}", modern.profile),
    };
    assert!(!w.version_file("neoforge-21.1.5").exists(), "{name}: {e:?}");
    assert!(!w.library(PATCHED).exists() && !w.library(MORE).exists(), "{name}: {e:?}");
    (w, e)
}

#[cfg(unix)]
#[tokio::test]
async fn a_failing_step_or_a_wrong_result_is_an_error() {
    let (w, e) = refused("fail", |w, m| {
        let bad = program("test.Fail");
        let p = "test/tool/1/tool-1.jar";
        // Embedded instead of loaded, so it can be another program.
        m.inside.push((format!("maven/{p}"), bad.clone()));
        m.profile["libraries"][0] = w.lib("test:tool:1", &bad, "");
        m.profile["libraries"][0]["downloads"]["artifact"]["url"] = "".into();
    })
    .await;
    assert_eq!(e.code(), "LOADER_INSTALL_FAILED");
    let text = e.to_string();
    assert!(text.contains("tool: ") && text.contains("java.lang.IllegalStateException: no luck"), "{text}");
    w.end();

    let (w, e) = refused("wrong", |_, m| {
        m.profile["data"]["PATCHED_SHA"]["client"] = format!("'{}'", sha1_bytes(b"other")).into();
    })
    .await;
    assert_eq!(e.code(), "LOADER_INSTALL_FAILED");
    assert!(e.to_string().contains("falsche Prüfsumme"), "{e}");
    // The next try with a right installer works, and loads only what is new.
    w.server.reset().await;
    w.file("/mojang-data/client.txt", MAPPINGS).await;
    w.installer(NEO_JAR, &Modern::new(&w).await.jar()).await;
    let report = w.install(NEO.0, NEO.1, NEO.2).await.unwrap().unwrap();
    assert_eq!((report.downloaded, report.skipped), (1, 3));
    assert_eq!(w.missing("neoforge-21.1.5"), Vec::<PathBuf>::new());
    w.end();
}

#[cfg(unix)]
#[tokio::test]
async fn cancel_ends_a_running_step() {
    let w = World::new("cancel", NEO.1).await;
    let mut modern = Modern::new(&w).await;
    let slow = program("test.Wait");
    modern.inside.push(("maven/test/slow/1/slow-1.jar".into(), slow.clone()));
    let mut lib = w.lib("test:slow:1", &slow, "");
    lib["downloads"]["artifact"]["url"] = "".into();
    modern.profile["libraries"].as_array_mut().unwrap().push(lib);
    modern.profile["processors"][2]["jar"] = "test:slow:1".into();
    w.installer(NEO_JAR, &modern.jar()).await;
    let begun = Instant::now();
    let stop = async {
        while w.calls().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        w.cancel.cancel();
    };
    let (result, ()) = tokio::join!(w.install(NEO.0, NEO.1, NEO.2), stop);
    assert_eq!(result.unwrap_err().code(), "cancelled");
    assert!(begun.elapsed().as_secs() < 20, "it would run for a minute");
    assert!(!w.version_file("neoforge-21.1.5").exists());
    // Cancelled before it starts.
    let again = w.install(NEO.0, NEO.1, NEO.2).await.unwrap_err();
    assert_eq!(again.code(), "cancelled");
    w.end();
}

#[cfg(unix)]
#[tokio::test]
async fn paths_out_of_the_folder_are_refused() {
    let (outside, windows) = ("../../../evil", "..\\..\\evil");
    for bad in [outside, windows, "/etc/evil", "C:\\evil"] {
        let (w, e) = refused("path", |_, m| {
            m.version["libraries"][0]["downloads"]["artifact"]["path"] = bad.into();
        })
        .await;
        assert_eq!(e.code(), "LOADER_UNSAFE", "library {bad}: {e:?}");
        w.end();
    }
    for bad in ["[test:../../../../evil:1]", "[test:tool:..\\..\\..\\..\\evil]", "[test/../../../evil:a:1]", "[evil]"] {
        for key in ["PATCHED", "MORE"] {
            let (w, e) = refused("name", |_, m| m.profile["data"][key]["client"] = bad.into()).await;
            assert_eq!(e.code(), "LOADER_UNSAFE", "{key} {bad}: {e:?}");
            w.end();
        }
        let (w, e) = refused("argument", |_, m| m.profile["processors"][2]["args"][5] = bad.into()).await;
        assert_eq!(e.code(), "LOADER_UNSAFE", "argument {bad}: {e:?}");
        w.end();
    }
    for bad in ["/../../../evil", "/data/../../evil", "/data\\..\\evil"] {
        let (w, e) = refused("data", |_, m| {
            m.profile["data"]["BINPATCH"]["client"] = bad.into();
            m.inside.push((bad.trim_start_matches('/').into(), PATCH.to_vec()));
        })
        .await;
        assert_eq!(e.code(), "LOADER_UNSAFE", "data {bad}: {e:?}");
        w.end();
    }
    let (w, e) =
        refused("output", |_, m| m.profile["processors"][2]["outputs"] = json!({ "{ROOT}/evil": "'x'" })).await;
    assert_eq!(e.code(), "LOADER_UNSAFE", "{e:?}");
    w.end();
}

/// A file was loaded, but it is not the one the checksum belongs to.
fn wrong_sum(e: &dbl_loaders::LoaderError) -> bool {
    e.code() == "LOADER_FAILED" && e.to_string().contains("Prüfsumme passt nicht")
}

#[tokio::test]
async fn wrong_installers_are_refused() {
    // Not the file the checksum belongs to.
    let w = World::new("sum", NEO.1).await;
    let right = Modern::new(&w).await.jar();
    w.file(NEO_JAR, b"something else").await;
    w.file(&format!("{NEO_JAR}.sha1"), sha1_bytes(&right).as_bytes()).await;
    let e = w.install(NEO.0, NEO.1, NEO.2).await.unwrap_err();
    assert!(wrong_sum(&e), "{e:?}");
    w.end();
    // Both checksums count if there are both. Everything else is there.
    for wrong in ["sha1", "sha256"] {
        let w = World::new(wrong, NEO.1).await;
        let jar = Modern::new(&w).await.jar();
        for (kind, right) in [("sha1", sha1_bytes(&jar)), ("sha256", to_hex(&Sha256::digest(&jar)))] {
            let sum = if kind == wrong { "0".repeat(right.len()) } else { right };
            w.file(&format!("{NEO_JAR}.{kind}"), sum.as_bytes()).await;
        }
        w.file(NEO_JAR, &jar).await;
        let e = w.install(NEO.0, NEO.1, NEO.2).await.unwrap_err();
        assert!(wrong_sum(&e), "{wrong}: {e:?}");
        assert!(!w.version_file("neoforge-21.1.5").exists());
        w.end();
    }
    let w = World::new("page", NEO.1).await;
    // An error page instead of a checksum, no checksum at all, no connection.
    w.server.reset().await;
    w.file(NEO_JAR, &right).await;
    w.file(&format!("{NEO_JAR}.sha1"), b"<html>").await;
    assert_eq!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap_err().code(), "LOADER_FAILED");
    w.server.reset().await;
    w.file(NEO_JAR, &right).await;
    assert_eq!(w.install(NEO.0, NEO.1, NEO.2).await.unwrap_err().code(), "LOADER_NOT_AVAILABLE");
    let nobody = LoaderClient::for_tests("http://127.0.0.1:9");
    let e = nobody.prepare(&w.dirs, NEO.0, NEO.1, NEO.2, &w.cancel).await.unwrap_err();
    assert_eq!(e.code(), "network", "{e:?}");
    assert!(!w.version_file("neoforge-21.1.5").exists());
    w.end();

    let (w, e) = refused("library", |_, m| {
        m.version["libraries"][0]["downloads"]["artifact"]["sha1"] = sha1_bytes(b"other").into();
        m.profile["libraries"].as_array_mut().unwrap().pop();
    })
    .await;
    assert_eq!(e.code(), "LOADER_FAILED", "{e:?}");
    w.end();
    let (w, e) = refused("contradiction", |_, m| {
        m.version["libraries"][0]["downloads"]["artifact"]["sha1"] = sha1_bytes(b"other").into();
    })
    .await;
    assert_eq!(e.code(), "LOADER_FAILED", "{e:?}");
    w.end();
    let (w, e) = refused("minecraft", |_, m| m.version["inheritsFrom"] = "1.21".into()).await;
    assert_eq!(e.code(), "LOADER_UNSAFE", "{e:?}");
    w.end();
    let (w, e) = refused("format", |_, m| m.profile["spec"] = 2.into()).await;
    assert_eq!(e.code(), "LOADER_FAILED", "{e:?}");
    w.end();
    // Neither an address nor in the installer, and no step makes it.
    let (w, e) = refused("half", |_, m| m.inside.retain(|(n, _)| !n.starts_with("maven/"))).await;
    assert_eq!(e.code(), "LOADER_FAILED", "{e:?}");
    w.end();
}

const OLD: (LoaderKind, &str, &str) = (LoaderKind::Forge, "1.7.10", "10.13.4.1614");
const OLD_MAVEN: &str = "1.7.10-10.13.4.1614-1.7.10";

/// The first format: only a version file and Forge itself.
async fn old_installer(w: &World, version: Value) {
    let list = json!({ "1.7.10": [OLD_MAVEN], "1.12.2": ["1.12.2-14.23.5.2859"] });
    w.file("/forge-files/net/minecraftforge/forge/maven-metadata.json", list.to_string().as_bytes()).await;
    let profile = json!({
        "install": {
            "target": "1.7.10-Forge10.13.4.1614-1.7.10", "minecraft": "1.7.10",
            "path": format!("net.minecraftforge:forge:{OLD_MAVEN}"), "filePath": "forge-universal.jar"
        },
        "versionInfo": version,
        "optionals": [{ "name": "Mercurius" }]
    });
    let jar =
        jar(&[("install_profile.json", profile.to_string().as_bytes()), ("forge-universal.jar", b"forge itself")]);
    w.installer(&format!("/forge/net/minecraftforge/forge/{OLD_MAVEN}/forge-{OLD_MAVEN}-installer.jar"), &jar).await;
}

/// A file in a Maven, with its checksum next to it.
async fn in_maven(w: &World, server: &str, name: &str, bytes: &[u8]) {
    let p = dbl_download::version::maven_path(name).unwrap();
    w.file(&format!("{server}/{p}"), bytes).await;
    w.file(&format!("{server}/{p}.sha1"), sha1_bytes(bytes).as_bytes()).await;
}

#[tokio::test]
async fn forge_with_the_old_installer() {
    let w = World::new("old", OLD.1).await;
    in_maven(&w, "/mojang", "net.minecraft:launchwrapper:1.12", b"launchwrapper").await;
    in_maven(&w, "/forge", "com.typesafe:config:1.2.1", b"config").await;
    // Not at Mojang (any more), and one without a checksum on the server.
    in_maven(&w, "/forge", "org.ow2.asm:asm-all:5.1", b"asm").await;
    w.file("/forge/org/scala/scala-xml/1.0.2/scala-xml-1.0.2.jar", b"scala").await;
    let old_maven = "http://files.minecraftforge.net/maven/";
    let version = json!({
        "id": "1.7.10-Forge10.13.4.1614-1.7.10", "inheritsFrom": "1.7.10", "type": "release", "jar": "1.7.10",
        "minecraftArguments": "--username ${auth_player_name} --tweakClass cpw.mods.fml.common.launcher.FMLTweaker",
        "mainClass": "net.minecraft.launchwrapper.Launch",
        "libraries": [
            { "name": format!("net.minecraftforge:forge:{OLD_MAVEN}"), "url": old_maven },
            { "name": "net.minecraft:launchwrapper:1.12", "serverreq": true },
            { "name": "com.typesafe:config:1.2.1", "url": old_maven, "clientreq": true, "serverreq": true,
              "checksums": [sha1_bytes(b"config"), sha1_bytes(b"config.pack.xz")] },
            { "name": "org.scala:scala-xml:1.0.2", "url": old_maven,
              "checksums": [sha1_bytes(b"repacked"), sha1_bytes(b"scala")] },
            { "name": "org.ow2.asm:asm-all:5.1" }
        ]
    });
    old_installer(&w, version).await;
    w.install(OLD.0, OLD.1, OLD.2).await.unwrap().unwrap();
    let id = "1.7.10-forge-10.13.4.1614";
    let forge = w.library(&format!("net/minecraftforge/forge/{OLD_MAVEN}/forge-{OLD_MAVEN}.jar"));
    assert_eq!(std::fs::read(&forge).unwrap(), b"forge itself");
    let v = saved(&w, id);
    assert_eq!((v["id"].as_str(), v["inheritsFrom"].as_str()), (Some(id), Some("1.7.10")));
    let sums: Vec<_> = v["libraries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["downloads"]["artifact"]["sha1"].as_str().unwrap().to_string())
        .collect();
    let right: Vec<_> = [&b"forge itself"[..], b"launchwrapper", b"config", b"scala", b"asm"].map(sha1_bytes).to_vec();
    assert_eq!(sums, right);
    let asm = &v["libraries"][4]["downloads"]["artifact"]["url"];
    assert_eq!(*asm, format!("{}/forge/org/ow2/asm/asm-all/5.1/asm-all-5.1.jar", w.server.uri()));

    let merged = read_version(&w.dirs, id).unwrap();
    assert_eq!((merged.jar_id(), merged.main_class.as_str()), ("1.7.10", "net.minecraft.launchwrapper.Launch"));
    assert_eq!(w.missing(id), Vec::<PathBuf>::new());

    let before = w.requests().await;
    assert!(w.install(OLD.0, OLD.1, OLD.2).await.unwrap().is_none());
    assert_eq!(w.requests().await, before);
    // Forge itself is only in the installer.
    std::fs::remove_file(&forge).unwrap();
    assert_eq!(w.missing(id), std::slice::from_ref(&forge));
    assert!(w.install(OLD.0, OLD.1, OLD.2).await.unwrap().is_some());
    assert_eq!(w.missing(id), Vec::<PathBuf>::new());
    w.end();
}

/// Builds before 10.13.3.1388 bring the whole version file of Minecraft with changes.
#[tokio::test]
async fn an_old_installer_that_repeats_minecraft() {
    let w = World::new("full", OLD.1).await;
    for name in
        ["net.minecraft:launchwrapper:1.9", "org.apache.commons:commons-lang3:3.2.1", "com.google.guava:guava:18.0"]
    {
        in_maven(&w, "/mojang", name, name.as_bytes()).await;
    }
    let version = |guava: &str| {
        json!({
            "id": "1.7.10-Forge10.13.4.1614", "type": "release", "assets": "1.7.10",
            "minecraftArguments": "--username ${auth_player_name}", "mainClass": "net.minecraft.launchwrapper.Launch",
            "libraries": [
                { "name": format!("net.minecraftforge:forge:{OLD_MAVEN}"), "url": "http://files.minecraftforge.net/maven/" },
                { "name": "net.minecraft:launchwrapper:1.9", "serverreq": true },
                { "name": guava },
                { "name": "org.apache.commons:commons-lang3:3.2.1" },
                { "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.1", "natives": { "linux": "natives-linux" } }
            ]
        })
    };
    for (guava, listed) in [("com.google.guava:guava:16.0", 3), ("com.google.guava:guava:18.0", 4)] {
        w.server.reset().await;
        for name in
            ["net.minecraft:launchwrapper:1.9", "org.apache.commons:commons-lang3:3.2.1", "com.google.guava:guava:18.0"]
        {
            in_maven(&w, "/mojang", name, name.as_bytes()).await;
        }
        old_installer(&w, version(guava)).await;
        w.install(OLD.0, OLD.1, OLD.2).await.unwrap().unwrap();
        let v = saved(&w, "1.7.10-forge-10.13.4.1614");
        assert_eq!(v["inheritsFrom"], "1.7.10");
        let names: Vec<_> = v["libraries"].as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), listed, "{names:?}");
        assert_eq!(names.contains(&guava), listed == 4, "only a newer one: {names:?}");
        // Minecraft's own one stays then, and nothing is there twice.
        let merged = read_version(&w.dirs, "1.7.10-forge-10.13.4.1614").unwrap();
        assert_eq!(merged.libraries.iter().filter(|l| l.name.contains(":guava:")).count(), 1);
        std::fs::remove_file(w.version_file("1.7.10-forge-10.13.4.1614")).unwrap();
    }
    w.end();
}

#[tokio::test]
async fn lists_of_forge_and_neoforge() {
    let w = World::new("lists", "1.20.1").await;
    let c = &w.client;
    let forge =
        json!({ "1.20.1": ["1.20.1-47.4.0", "1.20.1-47.4.32"], "1.7.10": [OLD_MAVEN], "1.5.2": ["1.5.2-7.8.0.684"] });
    let promos = json!({ "promos": { "1.20.1-recommended": "47.4.0" } });
    w.file("/forge-files/net/minecraftforge/forge/maven-metadata.json", forge.to_string().as_bytes()).await;
    w.file("/forge-files/net/minecraftforge/forge/promotions_slim.json", promos.to_string().as_bytes()).await;
    let neo =
        json!({ "isSnapshot": false, "versions": ["20.4.0-beta", "20.4.9", "20.4.10", "21.0.1", "26.4.1.9-beta"] });
    w.file("/neoforge/api/maven/versions/releases/net/neoforged/neoforge", neo.to_string().as_bytes()).await;
    let list = async |kind, minecraft: &str| {
        serde_json::to_value(c.versions(kind, minecraft, &w.cancel).await.unwrap()).unwrap()
    };
    assert_eq!(
        list(LoaderKind::Forge, "1.20.1").await,
        json!([{ "version": "47.4.32", "stable": true }, { "version": "47.4.0", "stable": true, "recommended": true }])
    );
    assert_eq!(list(LoaderKind::Forge, "1.7.10").await, json!([{ "version": "10.13.4.1614", "stable": true }]));
    assert_eq!(
        list(LoaderKind::NeoForge, "1.20.4").await,
        json!([{ "version": "20.4.10", "stable": true }, { "version": "20.4.9", "stable": true },
               { "version": "20.4.0-beta", "stable": false }])
    );
    assert_eq!(list(LoaderKind::NeoForge, "26.4.1").await, json!([{ "version": "26.4.1.9-beta", "stable": false }]));
    for (kind, minecraft) in [
        (LoaderKind::Forge, "1.5.2"),
        (LoaderKind::Forge, "26.9"),
        (LoaderKind::NeoForge, "1.20.1"),
        (LoaderKind::NeoForge, "x"),
    ] {
        assert_eq!(list(kind, minecraft).await, json!([]), "{kind:?} {minecraft}");
    }
    assert_eq!(w.requests().await, 3, "each list is loaded once");
    assert_eq!(c.versions(LoaderKind::Forge, "../x", &w.cancel).await.unwrap_err().code(), "LOADER_UNSAFE");

    // Versions that do not exist, or for another Minecraft version.
    for (kind, minecraft, loader) in [
        (LoaderKind::Forge, "1.20.1", "47.4.99"),
        (LoaderKind::Forge, "1.7.10", "47.4.32"),
        (LoaderKind::NeoForge, "1.20.1", "20.4.9"),
        (LoaderKind::NeoForge, "1.20.4", "20.4.99"),
        (LoaderKind::Fabric, "1.20.1", "0.17.2"),
    ] {
        let e = w.install(kind, minecraft, loader).await.unwrap_err();
        assert_eq!(e.code(), "LOADER_NOT_AVAILABLE", "{kind:?} {loader}: {e:?}");
    }
    assert_eq!(w.install(LoaderKind::Forge, "1.20.1", "../x").await.unwrap_err().code(), "LOADER_UNSAFE");
    // On the wire they are called like in the instance files.
    let names = [LoaderKind::Fabric, LoaderKind::Quilt, LoaderKind::Forge, LoaderKind::NeoForge];
    assert_eq!(serde_json::to_value(names).unwrap(), json!(["fabric", "quilt", "forge", "neo-forge"]));
    w.end();
}
