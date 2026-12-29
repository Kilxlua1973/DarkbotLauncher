//! Builds the launch command from real Mojang version files (opt-in, needs internet):
//! `cargo test -p dbl-launch --test online -- --ignored --nocapture`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use dbl_auth::launch::LaunchAuth;
use dbl_auth::secret::Secret;
use dbl_core::instance::{Memory, Resolution};
use dbl_core::paths::DataDirs;
use dbl_download::manifest::VersionManifest;
use dbl_download::version::VersionJson;
use dbl_download::Os;
use dbl_launch::args::build;
use dbl_launch::LaunchInput;

#[tokio::test]
#[ignore = "lädt Versionsdateien von Mojang"]
async fn real_version_files_give_complete_commands() {
    let http = dbl_download::Downloader::default_client(true).unwrap();
    let text = |url: String| {
        let http = http.clone();
        async move { http.get(url).send().await.unwrap().text().await.unwrap() }
    };
    let manifest =
        VersionManifest::parse(&text("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json".into()).await)
            .unwrap();
    let mut wanted = vec![manifest.latest.release.clone(), manifest.latest.snapshot.clone()];
    wanted.extend(
        [
            "1.21.4",
            "1.20.4",
            "1.19.2",
            "1.16.5",
            "1.13.2",
            "1.12.2",
            "1.8.9",
            "1.7.10",
            "1.6.4",
            "1.5.2",
            "1.2.5",
            "b1.7.3",
            "a1.2.6",
            "rd-132211",
        ]
        .map(String::from),
    );
    let auth = LaunchAuth {
        player_name: "DB_Tester".into(),
        uuid: "069a79f444e94726a5befca90e38aaf5".into(),
        access_token: Secret::new("eyJhbGciOi.TOKEN.signature"),
        xuid: "1".into(),
        client_id: "c".into(),
    };
    let dirs = DataDirs::in_home(Path::new("/home/u"));
    let systems = [
        Os { name: "linux", arch: "x86_64" },
        Os { name: "windows", arch: "x86_64" },
        Os { name: "osx", arch: "arm64" },
        Os { name: "osx", arch: "x86_64" },
        Os { name: "windows", arch: "x86" },
    ];
    let mut n = 0;
    for id in &wanted {
        let entry = manifest.find(id).unwrap_or_else(|| panic!("{id} fehlt in der Liste"));
        let v = VersionJson::parse(&text(entry.url.clone()).await).unwrap();
        let rosetta = dbl_launch::args::needs_rosetta(&v, &systems[2]);
        if ["26.4.1", "1.21.4", "1.20.4", "1.19.2"].contains(&id.as_str()) {
            assert!(!rosetta, "{id} hat ARM-Natives");
        }
        if ["1.16.5", "1.13.2", "1.12.2", "1.8.9"].contains(&id.as_str()) {
            assert!(rosetta, "{id} braucht Rosetta");
        }
        for os in &systems {
            let input = LaunchInput {
                version: &v,
                dirs: &dirs,
                os,
                java: Path::new("/j/bin/java"),
                game_dir: Path::new("/g"),
                natives_dir: Path::new("/n"),
                game_assets: PathBuf::from("/a"),
                memory: Memory::default(),
                extra_jvm: &[],
                resolution: Some(Resolution { width: 1280, height: 720, fullscreen: false }),
                quick_play: None,
                env: vec![],
            };
            let cmd = build(&input, &auth).unwrap_or_else(|e| panic!("{id} {}: {e}", os.name));
            let a = &cmd.args;
            let left: Vec<&String> = a.iter().filter(|x| x.contains("${")).collect();
            assert!(left.is_empty(), "{id} {}/{}: offene Platzhalter {left:?}", os.name, os.arch);
            assert!(a.contains(&v.main_class), "{id}");
            assert!(a.iter().any(|x| x == "-cp"), "{id}");
            assert!(a.iter().any(|x| x.contains("eyJhbGciOi.TOKEN.signature")), "{id}: Token fehlt");
            n += 1;
        }
        println!("{id}: {} Argumente (linux)", {
            let input = LaunchInput {
                version: &v,
                dirs: &dirs,
                os: &systems[0],
                java: Path::new("/j/bin/java"),
                game_dir: Path::new("/g"),
                natives_dir: Path::new("/n"),
                game_assets: PathBuf::from("/a"),
                memory: Memory::default(),
                extra_jvm: &[],
                resolution: None,
                quick_play: None,
                env: vec![],
            };
            build(&input, &auth).unwrap().args.len()
        });
    }
    println!("{n} Startbefehle geprüft");
}
