//! Launch command for modern, 1.12-style and very old version files; a full run with a fake
//! "java" (unix); preparation checks; mclo.gs against a mock server.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use dbl_auth::launch::LaunchAuth;
use dbl_auth::secret::Secret;
use dbl_core::instance::{Memory, Resolution};
use dbl_core::paths::DataDirs;
use dbl_download::version::VersionJson;
use dbl_download::Os;
use dbl_launch::args::{build, classpath};
use dbl_launch::{LaunchInput, QuickPlay};

const TOKEN: &str = "eyJhbGciOi.REAL-LOOKING-TOKEN.signature";
const LINUX: Os = Os { name: "linux", arch: "x86_64" };
const WINDOWS: Os = Os { name: "windows", arch: "x86_64" };
const MAC: Os = Os { name: "osx", arch: "arm64" };

fn auth() -> LaunchAuth {
    LaunchAuth {
        player_name: "DB_Tester".into(),
        uuid: "069a79f444e94726a5befca90e38aaf5".into(),
        access_token: Secret::new(TOKEN),
        xuid: "2535412345678901".into(),
        client_id: "c0ffee00-0000-4000-8000-000000000000".into(),
    }
}

const ART: &str =
    r#""sha1":"0000000000000000000000000000000000000000","size":1,"url":"https://libraries.minecraft.net/x""#;

/// Shaped like 26.4.1 (trimmed).
fn modern() -> VersionJson {
    VersionJson::parse(&format!(r#"{{
      "id":"26.4.1","type":"release","mainClass":"net.minecraft.client.main.Main",
      "downloads":{{"client":{{{ART}}}}},
      "assetIndex":{{"id":"36",{ART}}},"assets":"36",
      "javaVersion":{{"component":"java-runtime-epsilon","majorVersion":25}},
      "libraries":[
        {{"name":"com.mojang:brigadier:1.3.10","downloads":{{"artifact":{{"path":"com/mojang/brigadier/1.3.10/brigadier-1.3.10.jar",{ART}}}}}}},
        {{"name":"org.lwjgl:lwjgl:3.3.3:natives-linux","downloads":{{"artifact":{{"path":"org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar",{ART}}}}},"rules":[{{"action":"allow","os":{{"name":"linux"}}}}]}},
        {{"name":"org.lwjgl:lwjgl:3.3.3:natives-windows","downloads":{{"artifact":{{"path":"org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar",{ART}}}}},"rules":[{{"action":"allow","os":{{"name":"windows"}}}}]}},
        {{"name":"com.mojang:brigadier:1.3.10","downloads":{{"artifact":{{"path":"com/mojang/brigadier/1.3.10/brigadier-1.3.10.jar",{ART}}}}}}}
      ],
      "logging":{{"client":{{"argument":"-Dlog4j.configurationFile=${{path}}","file":{{"id":"client-1.21.2.xml",{ART}}}}}}},
      "arguments":{{
        "jvm":[
          {{"rules":[{{"action":"allow","os":{{"name":"osx"}}}}],"value":["-XstartOnFirstThread"]}},
          {{"rules":[{{"action":"allow","os":{{"name":"windows"}}}}],"value":"-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump"}},
          "-Djava.library.path=${{natives_directory}}/java",
          "-Dminecraft.launcher.brand=${{launcher_name}}","-Dminecraft.launcher.version=${{launcher_version}}",
          "-cp","${{classpath}}"],
        "game":["--username","${{auth_player_name}}","--version","${{version_name}}","--gameDir","${{game_directory}}",
          "--assetsDir","${{assets_root}}","--assetIndex","${{assets_index_name}}","--uuid","${{auth_uuid}}",
          "--accessToken","${{auth_access_token}}","--clientId","${{clientid}}","--xuid","${{auth_xuid}}","--versionType","${{version_type}}",
          {{"rules":[{{"action":"allow","features":{{"is_demo_user":true}}}}],"value":"--demo"}},
          {{"rules":[{{"action":"allow","features":{{"has_custom_resolution":true}}}}],"value":["--width","${{resolution_width}}","--height","${{resolution_height}}"]}},
          {{"rules":[{{"action":"allow","features":{{"is_quick_play_singleplayer":true}}}}],"value":["--quickPlaySingleplayer","${{quickPlaySingleplayer}}"]}}]
      }}
    }}"#)).unwrap()
}

/// Shaped like 1.12.2: `minecraftArguments` and LWJGL 2 natives.
fn legacy() -> VersionJson {
    VersionJson::parse(&format!(r#"{{
      "id":"1.12.2","type":"release","mainClass":"net.minecraft.client.main.Main",
      "downloads":{{"client":{{{ART}}}}},"assetIndex":{{"id":"1.12",{ART}}},"assets":"1.12",
      "libraries":[
        {{"name":"com.mojang:authlib:1.5.25","downloads":{{"artifact":{{"path":"com/mojang/authlib/1.5.25/authlib-1.5.25.jar",{ART}}}}}}},
        {{"name":"org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209","natives":{{"linux":"natives-linux","windows":"natives-windows"}},
          "downloads":{{"artifact":{{"path":"org/lwjgl/lwjgl/lwjgl-platform/2.9.4-nightly-20150209/lwjgl-platform-2.9.4-nightly-20150209.jar",{ART}}},
            "classifiers":{{"natives-linux":{{"path":"org/lwjgl/lwjgl/lwjgl-platform/2.9.4-nightly-20150209/lwjgl-platform-2.9.4-nightly-20150209-natives-linux.jar",{ART}}}}}}}}}
      ],
      "minecraftArguments":"--username ${{auth_player_name}} --version ${{version_name}} --gameDir ${{game_directory}} --assetsDir ${{assets_root}} --assetIndex ${{assets_index_name}} --uuid ${{auth_uuid}} --accessToken ${{auth_access_token}} --userType ${{user_type}} --versionType ${{version_type}}"
    }}"#)).unwrap()
}

/// Shaped like 1.5.2 / b1.7.3: combined session argument, `${{game_assets}}`.
fn ancient() -> VersionJson {
    VersionJson::parse(&format!(r#"{{
      "id":"1.5.2","mainClass":"net.minecraft.launchwrapper.Launch",
      "downloads":{{"client":{{{ART}}}}},"assetIndex":{{"id":"pre-1.6",{ART}}},"assets":"pre-1.6",
      "minecraftArguments":"${{auth_player_name}} ${{auth_session}} --gameDir ${{game_directory}} --assetsDir ${{game_assets}}"
    }}"#)).unwrap()
}

fn dirs() -> DataDirs {
    DataDirs::in_home(Path::new("/home/u"))
}

fn input<'a>(v: &'a VersionJson, dirs: &'a DataDirs, os: &'a Os, game: &'a Path) -> LaunchInput<'a> {
    LaunchInput {
        version: v,
        dirs,
        os,
        java: Path::new("/j/bin/java"),
        game_dir: game,
        natives_dir: Path::new("/home/u/.darkbot-launcher/instances/i/natives"),
        game_assets: PathBuf::from("/home/u/.darkbot-launcher/assets"),
        memory: Memory { min_mb: 1024, max_mb: 4096 },
        extra_jvm: &[],
        resolution: None,
        quick_play: None,
        env: Vec::new(),
    }
}

fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
    let i = args.iter().position(|a| a == flag).unwrap_or_else(|| panic!("{flag} fehlt in {args:?}"));
    &args[i + 1]
}

#[test]
fn modern_version_command() {
    let (v, d) = (modern(), dirs());
    let game = Path::new("/home/u/.darkbot-launcher/instances/i/.minecraft");
    let cmd = build(&input(&v, &d, &LINUX, game), &auth()).unwrap();
    let a = &cmd.args;
    // Memory first, then JVM arguments of the version, main class, game arguments.
    assert_eq!(&a[..2], ["-Xms1024M", "-Xmx4096M"]);
    let main = a.iter().position(|x| x == "net.minecraft.client.main.Main").unwrap();
    assert!(a.iter().position(|x| x == "-cp").unwrap() < main);
    assert!(a.iter().position(|x| x == "--username").unwrap() > main);
    assert!(!a.iter().any(|x| x == "-XstartOnFirstThread" || x.contains("HeapDumpPath")), "only for macOS/Windows");
    assert!(!a.iter().any(|x| x == "--demo" || x == "--width" || x == "--quickPlaySingleplayer"));
    assert!(a.contains(&"-Djava.library.path=/home/u/.darkbot-launcher/instances/i/natives/java".to_string()));
    assert!(a.contains(&"-Dminecraft.launcher.brand=darkbot-launcher".to_string()));

    // On Windows the same path is written with backslashes.
    let cp = after(a, "-cp").replace('\\', "/");
    let parts: Vec<&str> = cp.split(':').collect();
    assert_eq!(parts.len(), 3, "brigadier once, linux natives jar, client jar: {cp}");
    assert!(parts[1].ends_with("lwjgl-3.3.3-natives-linux.jar"));
    assert!(parts[2].ends_with("versions/26.4.1/26.4.1.jar"));

    assert_eq!(after(a, "--username"), "DB_Tester");
    assert_eq!(after(a, "--uuid"), "069a79f444e94726a5befca90e38aaf5");
    assert_eq!(after(a, "--accessToken"), TOKEN);
    assert_eq!(after(a, "--gameDir"), game.display().to_string());
    assert_eq!(after(a, "--assetsDir").replace('\\', "/"), "/home/u/.darkbot-launcher/assets");
    assert_eq!(after(a, "--assetIndex"), "36");
    assert_eq!(after(a, "--versionType"), "release");
    assert!(!a.iter().any(|x| x.contains("${")), "everything replaced: {a:?}");
    // Debug output never shows the token.
    assert!(!format!("{cmd:?}").contains("REAL-LOOKING-TOKEN"));
    assert_eq!(cmd.cwd, game);

    // The token never shows in what is displayed or logged.
    let shown = cmd.display(&auth().masker());
    assert!(!shown.contains("REAL-LOOKING-TOKEN"));
    assert!(shown.contains("--accessToken ***"));
}

#[test]
fn rules_features_and_quick_play() {
    let (v, d) = (modern(), dirs());
    let game = Path::new("/g");
    let mut i = input(&v, &d, &WINDOWS, game);
    i.resolution = Some(Resolution { width: 1280, height: 720, fullscreen: false });
    let qp = QuickPlay::Singleplayer("Meine Welt".into());
    i.quick_play = Some(&qp);
    let extra = vec!["-XX:+UseG1GC".to_string()];
    i.extra_jvm = &extra;
    let a = build(&i, &auth()).unwrap().args;
    assert!(a.iter().any(|x| x.contains("HeapDumpPath")));
    assert!(after(&a, "-cp").contains(';'), "Windows separator");
    assert!(after(&a, "-cp").contains("natives-windows"));
    assert_eq!((after(&a, "--width"), after(&a, "--height")), ("1280", "720"));
    assert_eq!(after(&a, "--quickPlaySingleplayer"), "Meine Welt");
    assert_eq!(a[2], "-XX:+UseG1GC", "own arguments right after the memory");
    assert_eq!(
        a[3], "-Dlog4j2.formatMsgNoLookups=true",
        "…and before the Log4Shell protection, so they cannot undo it"
    );

    let mac = build(&input(&v, &d, &MAC, game), &auth()).unwrap().args;
    assert!(mac.contains(&"-XstartOnFirstThread".to_string()));
}

#[test]
fn legacy_version_command() {
    let (v, d) = (legacy(), dirs());
    let mut i = input(&v, &d, &LINUX, Path::new("/g"));
    i.resolution = Some(Resolution { width: 1920, height: 1080, fullscreen: true });
    let qp = QuickPlay::Multiplayer("play.example.net:25570".into());
    i.quick_play = Some(&qp);
    let a = build(&i, &auth()).unwrap().args;
    // Classic JVM defaults.
    assert!(a.contains(&"-Djava.library.path=/home/u/.darkbot-launcher/instances/i/natives".to_string()));
    // The natives library: its artifact on the classpath (like the official launcher),
    // the native classifier jar is unpacked instead.
    let cp = after(&a, "-cp");
    assert!(cp.contains("lwjgl-platform-2.9.4-nightly-20150209.jar"), "{cp}");
    assert!(!cp.contains("natives-linux"), "{cp}");
    assert!(cp.contains("authlib-1.5.25.jar"));
    assert_eq!(after(&a, "--userType"), "msa");
    assert_eq!((after(&a, "--width"), after(&a, "--height")), ("1920", "1080"));
    assert!(a.contains(&"--fullscreen".to_string()));
    assert_eq!((after(&a, "--server"), after(&a, "--port")), ("play.example.net", "25570"));
    let natives = dbl_launch::args::native_jars(&v, &d, &LINUX).unwrap();
    assert_eq!(natives.len(), 1);
    assert!(natives[0].ends_with("lwjgl-platform-2.9.4-nightly-20150209-natives-linux.jar"));
}

#[test]
fn ancient_version_command() {
    let (v, d) = (ancient(), dirs());
    let mut i = input(&v, &d, &LINUX, Path::new("/g"));
    i.game_assets = PathBuf::from("/g/resources");
    let a = build(&i, &auth()).unwrap().args;
    let main = a.iter().position(|x| x == "net.minecraft.launchwrapper.Launch").unwrap();
    assert_eq!(a[main + 1], "DB_Tester");
    assert_eq!(a[main + 2], format!("token:{TOKEN}:069a79f444e94726a5befca90e38aaf5"));
    assert_eq!(after(&a, "--assetsDir"), "/g/resources");
    assert_eq!(classpath(&v, &d, &LINUX).unwrap().len(), 1, "only the client jar");
}

#[test]
fn own_jvm_arguments_and_server_on_1_13_to_1_19() {
    let (v, d) = (modern(), dirs());
    let extra = vec!["-Dmy.note=${auth_access_token}".to_string()];
    let mut i = input(&v, &d, &LINUX, Path::new("/g"));
    i.extra_jvm = &extra;
    let qp = QuickPlay::Multiplayer("[2001:db8::1]:25566".into());
    i.quick_play = Some(&qp);
    let a = build(&i, &auth()).unwrap().args;
    assert_eq!(a[2], "-Dmy.note=${auth_access_token}", "typed text, not searched for placeholders");
    // The trimmed "modern" file has no --quickPlayMultiplayer: falls back to --server/--port.
    assert_eq!((after(&a, "--server"), after(&a, "--port")), ("2001:db8::1", "25566"));
}

#[test]
fn placeholder_in_a_folder_name_stays_text() {
    let (v, d) = (modern(), dirs());
    let game = Path::new("/home/u/${auth_access_token}");
    let a = build(&input(&v, &d, &LINUX, game), &auth()).unwrap().args;
    assert_eq!(after(&a, "--gameDir"), "/home/u/${auth_access_token}");
    assert_eq!(a.iter().filter(|x| x.contains(TOKEN)).count(), 1, "only --accessToken");
}

#[test]
fn preparation_finds_missing_files_and_old_assets() {
    let home = std::env::temp_dir().join(format!("dbl-prep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let d = DataDirs::in_home(&home);
    let v = ancient();
    // Not installed at all.
    assert_eq!(dbl_launch::prepare::read_version(&d, "1.5.2").unwrap_err().code(), "LAUNCH_NOT_INSTALLED");
    assert!(dbl_launch::prepare::read_version(&d, "../x").is_err());
    let err = dbl_launch::prepare::check_installed(&v, &d, &LINUX).unwrap_err();
    assert_eq!(err.code(), "LAUNCH_NOT_INSTALLED");

    // Installed: client jar, index (pre-1.6 → map_to_resources), virtual folder.
    std::fs::create_dir_all(d.versions().join("1.5.2")).unwrap();
    std::fs::write(d.versions().join("1.5.2/1.5.2.jar"), "jar").unwrap();
    std::fs::create_dir_all(d.assets().join("indexes")).unwrap();
    std::fs::write(
        d.assets().join("indexes/pre-1.6.json"),
        r#"{"map_to_resources":true,"objects":{"sound/a.ogg":{"hash":"0000000000000000000000000000000000000000","size":1}}}"#,
    )
    .unwrap();
    std::fs::create_dir_all(d.assets().join("virtual/pre-1.6/sound")).unwrap();
    std::fs::write(d.assets().join("virtual/pre-1.6/sound/a.ogg"), "ogg").unwrap();
    // The download was cancelled before the sounds: the game would start without them.
    let err = dbl_launch::prepare::check_installed(&v, &d, &LINUX).unwrap_err();
    assert_eq!(err.code(), "LAUNCH_NOT_INSTALLED");
    std::fs::create_dir_all(d.assets().join("objects/00")).unwrap();
    std::fs::write(d.assets().join("objects/00/0000000000000000000000000000000000000000"), "o").unwrap();
    dbl_launch::prepare::check_installed(&v, &d, &LINUX).unwrap();
    let game = home.join("game");
    let res = dbl_launch::prepare::game_assets(&v, &d, &game).unwrap();
    assert_eq!(res, game.join("resources"));
    assert_eq!(std::fs::read_to_string(res.join("sound/a.ogg")).unwrap(), "ogg");
    std::fs::remove_dir_all(&home).unwrap();
}

#[cfg(unix)]
mod run {
    use super::*;
    use dbl_download::Cancel;
    use dbl_launch::args::LaunchCommand;
    use dbl_launch::process::{run, Stream};
    use std::os::unix::fs::PermissionsExt;

    fn script(dir: &Path, body: &str) -> PathBuf {
        let p = dir.join("java");
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("dbl-run-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[tokio::test]
    async fn crash_is_analyzed_and_token_never_logged() {
        let dir = temp("crash");
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let java = script(
            &dir,
            r#"echo "args: $*"
echo "[main/INFO]: Setting user: DB_Tester" 
echo "Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space" >&2
mkdir -p crash-reports
echo "---- Minecraft Crash Report ----" > crash-reports/crash-2026-12-29_client.txt
echo "Description: Out of memory" >> crash-reports/crash-2026-12-29_client.txt
exit 1"#,
        );
        let cmd = LaunchCommand {
            program: java,
            args: vec!["--accessToken".into(), TOKEN.into(), "--gameDir".into(), game.display().to_string()],
            cwd: game.clone(),
            env: vec![("DBL_TEST".into(), "1".into())],
        };
        let log = dir.join("logs/latest.log");
        let mut seen = Vec::new();
        let exit = run(&cmd, &auth().masker(), &log, Cancel::default(), |l| seen.push(l)).await.unwrap();
        assert_eq!(exit.code, Some(1));
        assert!(!exit.stopped_by_user);
        assert_eq!(exit.findings[0].code, "OUT_OF_MEMORY");
        assert!(seen.iter().any(|l| l.stream == Stream::Err && l.text.contains("OutOfMemoryError")));
        assert!(seen.iter().any(|l| l.text.contains("Description: Out of memory")), "crash report included");
        let all: String = seen.iter().map(|l| l.text.clone() + "\n").collect();
        let file = std::fs::read_to_string(&log).unwrap();
        for text in [&all, &file] {
            assert!(!text.contains("REAL-LOOKING-TOKEN"), "token leaked: {text}");
            assert!(text.contains("--accessToken ***"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn stop_ends_the_game_without_crash_analysis() {
        let dir = temp("stop");
        let java = script(&dir, "echo started\nexec sleep 30");
        let cmd = LaunchCommand { program: java, args: vec![], cwd: dir.clone(), env: vec![] };
        let stop = Cancel::default();
        let s2 = stop.clone();
        let mut started = false;
        let t = std::time::Instant::now();
        let exit = run(&cmd, &auth().masker(), &dir.join("l.log"), stop, move |l| {
            if l.text == "started" && !started {
                started = true;
                s2.cancel();
            }
        })
        .await
        .unwrap();
        assert!(exit.stopped_by_user);
        assert!(exit.findings.is_empty());
        assert!(t.elapsed().as_secs() < 10);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn token_across_the_16kb_split_is_still_masked() {
        let dir = temp("split");
        // A line with the token right at the 16 KB border, and one without any line end.
        let pad = 16 * 1024 - 10;
        let java = script(&dir, &format!("printf '%{pad}s{TOKEN} end\\n' x\nprintf '%40000s{TOKEN}' y\nexit 0"));
        let cmd = LaunchCommand { program: java, args: vec![], cwd: dir.clone(), env: vec![] };
        let log = dir.join("l.log");
        let mut seen = Vec::new();
        run(&cmd, &auth().masker(), &log, Cancel::default(), |l| seen.push(l.text)).await.unwrap();
        let file = std::fs::read_to_string(&log).unwrap();
        let joined_window = seen.concat();
        for text in [&file.replace('\n', ""), &joined_window] {
            assert!(!text.contains("REAL-LOOKING-TOKEN"), "token leaked over a split");
            assert!(!text.contains("signature"), "second half of the token leaked");
        }
        assert!(seen.iter().filter(|l| l.contains("***")).count() >= 2);
        assert!(seen.iter().all(|l| l.len() <= 16 * 1024), "long lines are split");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_helper_process_holding_the_pipes_does_not_hang_the_launcher() {
        let dir = temp("helper");
        // The "game" starts a helper that inherits stdout and keeps running, then ends.
        let java = script(&dir, "sleep 30 &\necho $! > helper.pid\necho bye\nexit 3");
        let cmd = LaunchCommand { program: java, args: vec![], cwd: dir.clone(), env: vec![] };
        let t = std::time::Instant::now();
        let exit = run(&cmd, &auth().masker(), &dir.join("l.log"), Cancel::default(), |_| {}).await.unwrap();
        assert_eq!(exit.code, Some(3));
        assert!(t.elapsed().as_secs() < 10, "returned after the game ended");
        // Do not leave the helper behind.
        if let Ok(pid) = std::fs::read_to_string(dir.join("helper.pid")) {
            let _ = std::process::Command::new("kill").arg(pid.trim()).status();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn two_starts_in_one_second_get_two_files() {
        let dir = temp("same-second");
        let id = uuid::Uuid::new_v4();
        let a = dbl_launch::process::new_log_file(&dir, &id, 5);
        std::fs::create_dir_all(a.parent().unwrap()).unwrap();
        std::fs::write(&a, "x").unwrap();
        assert_ne!(dbl_launch::process::new_log_file(&dir, &id, 5), a);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn missing_program_is_a_clear_error() {
        let cmd = LaunchCommand { program: "/nope/java".into(), args: vec![], cwd: std::env::temp_dir(), env: vec![] };
        let err =
            run(&cmd, &auth().masker(), &temp("missing").join("l.log"), Cancel::default(), |_| {}).await.unwrap_err();
        assert_eq!(err.code(), "LAUNCH_SPAWN");
    }

    #[test]
    fn old_logs_are_rotated() {
        let dir = temp("rotate");
        let id = uuid::Uuid::new_v4();
        for i in 0..12 {
            let p = dbl_launch::process::new_log_file(&dir, &id, 1000 + i);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "x").unwrap();
        }
        let n = std::fs::read_dir(dir.join("game").join(id.to_string())).unwrap().count();
        assert_eq!(n, dbl_launch::process::KEEP_LOGS);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

mod mclogs {
    use dbl_launch::mclogs::McLogs;
    use wiremock::matchers::{body_string_contains, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn upload_and_errors() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/1/log"))
            .and(body_string_contains("content=hello"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(r#"{"success":true,"id":"abc","url":"https://mclo.gs/abc"}"#),
            )
            .mount(&server)
            .await;
        let m = McLogs::for_tests(&server.uri());
        assert_eq!(m.upload("hello world").await.unwrap(), "https://mclo.gs/abc");

        let failing = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(400).set_body_string(r#"{"success":false,"error":"Content too large"}"#),
            )
            .mount(&failing)
            .await;
        let err = McLogs::for_tests(&failing.uri()).upload("x").await.unwrap_err();
        assert_eq!(err.code(), "LOG_UPLOAD_FAILED");
        assert!(err.to_string().contains("Content too large"));
    }
}

#[test]
fn fabric_version_runs_the_base_jar_with_the_loader_first() {
    use dbl_download::version::{merge, LoaderProfile};
    let profile = LoaderProfile::parse(
        r#"{"id":"fabric-loader-0.17.2-26.4.1","inheritsFrom":"26.4.1","type":"release",
            "mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments":{"game":[],"jvm":["-DFabricMcEmu= net.minecraft.client.main.Main "]},
            "libraries":[
              {"name":"net.fabricmc:intermediary:26.4.1","url":"https://maven.fabricmc.net/","sha1":"0000000000000000000000000000000000000000"},
              {"name":"net.fabricmc:fabric-loader:0.17.2","url":"https://maven.fabricmc.net/","sha1":"0000000000000000000000000000000000000000"}]}"#,
    )
    .unwrap();
    let (v, d) = (merge(&modern(), &profile), dirs());
    let game = Path::new("/home/u/.darkbot-launcher/instances/i/.minecraft");
    let cmd = build(&input(&v, &d, &LINUX, game), &auth()).unwrap();
    let a = &cmd.args;
    let main = a.iter().position(|x| x == "net.fabricmc.loader.impl.launch.knot.KnotClient").unwrap();
    assert!(!a.iter().any(|x| x == "net.minecraft.client.main.Main"));
    let emu = a.iter().position(|x| x == "-DFabricMcEmu= net.minecraft.client.main.Main ").unwrap();
    assert!(emu < main);
    // On Windows the same path is written with backslashes.
    let cp = after(a, "-cp").replace('\\', "/");
    let parts: Vec<&str> = cp.split(':').collect();
    assert!(parts[0].ends_with("libraries/net/fabricmc/intermediary/26.4.1/intermediary-26.4.1.jar"), "{cp}");
    assert!(parts[1].ends_with("fabric-loader-0.17.2.jar"));
    assert!(parts.last().unwrap().ends_with("versions/26.4.1/26.4.1.jar"), "{cp}");
    assert_eq!(after(a, "--version"), "fabric-loader-0.17.2-26.4.1");
    assert_eq!(classpath(&v, &d, &LINUX).unwrap().len(), 5);
}

/// Shaped like Forge 1.20.1 and NeoForge 21.1: modules, named by paths in the arguments.
#[test]
fn forge_modules_and_the_ignored_client_jar() {
    use dbl_download::version::{merge, LoaderProfile};
    let profile = LoaderProfile::parse(
        r#"{"id":"26.4.1-forge-68.0.4","inheritsFrom":"26.4.1","type":"release","logging":{},
            "mainClass":"cpw.mods.bootstraplauncher.BootstrapLauncher",
            "arguments":{"game":["--launchTarget","forgeclient"],"jvm":[
              "-DignoreList=bootstraplauncher,client-extra,${version_name}.jar","-DlibraryDirectory=${library_directory}",
              "-p","${library_directory}/a/a.jar${classpath_separator}${library_directory}/b/b.jar"]},
            "libraries":[
              {"name":"net.x:a:1","downloads":{"artifact":{"path":"net/x/a/1/a-1.jar","url":"","sha1":"0","size":1}}},
              {"name":"net.x:a:1","downloads":{"artifact":{"path":"net/x/a/1/a-1.jar","url":"","sha1":"0","size":1}}}],
            "loaderFiles":[{"path":"net/x/made.jar"}]}"#,
    )
    .unwrap();
    let d = DataDirs { root: "/home/Jörg Müller/.darkbot-launcher".into() };
    let v = merge(&modern(), &profile);
    let game = Path::new("/home/Jörg Müller/g");
    for (os, sep) in [(&LINUX, ":"), (&WINDOWS, ";")] {
        let a = build(&input(&v, &d, os, game), &auth()).unwrap().args;
        // The client jar is called like the Minecraft version, not like the loader version.
        let ignore = a.iter().find(|x| x.starts_with("-DignoreList=")).unwrap();
        assert_eq!(ignore, "-DignoreList=bootstraplauncher,client-extra,26.4.1-forge-68.0.4.jar,26.4.1.jar");
        let libs = d.libraries().display().to_string();
        assert!(a.contains(&format!("-DlibraryDirectory={libs}")), "one argument, spaces and all");
        assert_eq!(after(&a, "-p"), format!("{libs}/a/a.jar{sep}{libs}/b/b.jar"));
        assert_eq!(after(&a, "--launchTarget"), "forgeclient");
        let cp: Vec<&str> = after(&a, "-cp").split(sep).collect();
        assert_eq!(cp.iter().filter(|p| p.ends_with("a-1.jar")).count(), 1, "listed twice, there once");
        assert!(cp.last().unwrap().ends_with("26.4.1.jar"));
    }
    // What the installer made is needed as well.
    let missing = dbl_launch::prepare::missing_files(&v, &d, &LINUX).unwrap();
    assert!(missing.contains(&d.libraries().join("net/x/made.jar")), "{missing:?}");
    // Plain Minecraft and a loader without modules: nothing is added.
    let mut plain = modern();
    plain.arguments = Some(serde_json::json!({ "jvm": ["-DignoreList=x", "-cp", "${classpath}"], "game": [] }));
    let a = build(&input(&plain, &d, &LINUX, game), &auth()).unwrap().args;
    assert!(a.contains(&"-DignoreList=x".to_string()));
}

#[test]
fn read_version_merges_a_saved_loader_profile() {
    let home = std::env::temp_dir().join(format!("dbl-prep-loader-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let d = DataDirs::in_home(&home);
    let id = "quilt-loader-0.29.0-1.5.2";
    std::fs::create_dir_all(d.versions().join(id)).unwrap();
    std::fs::write(
        d.versions().join(id).join(format!("{id}.json")),
        r#"{"id":"quilt-loader-0.29.0-1.5.2","inheritsFrom":"1.5.2","mainClass":"org.quiltmc.loader.impl.launch.knot.KnotClient","libraries":[]}"#,
    )
    .unwrap();
    // Base version missing → "not installed", not a crash.
    assert_eq!(dbl_launch::prepare::read_version(&d, id).unwrap_err().code(), "LAUNCH_NOT_INSTALLED");
    std::fs::create_dir_all(d.versions().join("1.5.2")).unwrap();
    std::fs::write(
        d.versions().join("1.5.2/1.5.2.json"),
        serde_json::to_string(&serde_json::json!({
            "id": "1.5.2", "type": "release", "mainClass": "net.minecraft.client.Minecraft",
            "downloads": { "client": { "sha1": "0", "size": 1, "url": "https://x/c.jar" } },
            "assetIndex": { "id": "pre-1.6", "sha1": "0", "size": 1, "totalSize": 1, "url": "https://x/i.json" },
            "minecraftArguments": "${auth_player_name}", "libraries": []
        }))
        .unwrap(),
    )
    .unwrap();
    let v = dbl_launch::prepare::read_version(&d, id).unwrap();
    assert_eq!((v.id.as_str(), v.jar_id()), (id, "1.5.2"));
    assert_eq!(v.main_class, "org.quiltmc.loader.impl.launch.knot.KnotClient");
    assert_eq!(v.minecraft_arguments.as_deref(), Some("${auth_player_name}"));
    std::fs::remove_dir_all(&home).unwrap();
}
