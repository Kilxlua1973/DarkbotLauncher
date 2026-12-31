//! Really installs Forge and NeoForge and starts the game once with them. Opt-in, needs internet
//! and some hundred MB for each version:
//! `DBL_FORGE_HOME=/some/empty/dir cargo test -p dbl-loaders --test real_installers -- --ignored --nocapture`
//! `DBL_FORGE_VERSIONS` = e.g. `forge/1.20.1 neo-forge/1.21.1/21.1.269`, `DBL_FORGE_ASSETS=1` also
//! loads the sounds and languages of the game.
//!
//! Without a screen the game ends when it wants to open its window. Until then the loader has to
//! start and find Minecraft; its whole output is in `<home>/start-<version>.log`. The loaders open
//! a window of their own even earlier, for the progress. Without a screen they ask on the console
//! what to do, so it is switched off (`DBL_FORGE_WINDOW=1` leaves it on).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dbl_auth::launch::LaunchAuth;
use dbl_auth::secret::Secret;
use dbl_core::instance::Memory;
use dbl_core::paths::DataDirs;
use dbl_download::assets::AssetIndex;
use dbl_download::install::Installer;
use dbl_download::plan::{is_allowed_url, plan_version, UrlPolicy};
use dbl_download::version::VersionJson;
use dbl_download::{Cancel, Downloader, Options, Os, Progress, Task};
use dbl_java::{JavaManager, JavaRequirement};
use dbl_launch::{args, natives, prepare, process, LaunchInput};
use dbl_loaders::{compare_versions, profile_id, LoaderClient, LoaderKind};
use tokio::sync::watch;

fn text(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

fn quiet() -> watch::Sender<Progress> {
    watch::channel(Progress::default()).0
}

/// Minecraft itself, without the several hundred MB of sounds and languages.
async fn game_without_assets(dirs: &DataDirs, minecraft: &str) -> Result<(), String> {
    let http = Downloader::default_client(true).map_err(text)?;
    let manifest = Installer::new(http.clone(), dirs.clone()).manifest().await.map_err(text)?;
    let entry = manifest.find(minecraft).ok_or("unbekannte Version")?;
    let file = dirs.versions().join(minecraft).join(format!("{minecraft}.json"));
    let load = |tasks: Vec<Task>| {
        let http = http.clone();
        async move { Downloader::new(http).run(tasks, Options::default(), quiet(), Cancel::default()).await.map_err(text) }
    };
    load(vec![Task::new(&entry.url, &file, Some(entry.sha1.clone()), None)]).await?;
    let version = VersionJson::parse(&std::fs::read_to_string(&file).map_err(text)?).map_err(text)?;
    let index = &version.asset_index;
    let mut tasks = plan_version(&version, dirs, &Os::current(), UrlPolicy::Official).map_err(text)?.tasks;
    let to = dirs.assets().join("indexes").join(format!("{}.json", index.id));
    tasks.push(Task::new(&index.url, &to, Some(index.sha1.clone()), Some(index.size)));
    load(tasks).await?;
    AssetIndex::parse(&std::fs::read_to_string(to).map_err(text)?).map_err(text)?;
    Ok(())
}

async fn try_out(home: &Path, client: &LoaderClient, spec: &str) -> Result<(), String> {
    let mut parts = spec.split('/');
    let kind: LoaderKind = serde_json::from_value(parts.next().unwrap().into()).map_err(text)?;
    let minecraft = parts.next().ok_or("Minecraft-Version fehlt")?;
    let dirs = DataDirs::in_home(home);
    let (cancel, os) = (Cancel::default(), Os::current());

    let list = client.versions(kind, minecraft, &cancel).await.map_err(text)?;
    let version = match parts.next() {
        Some(v) => v.to_string(),
        None => list.iter().find(|v| v.recommended).or(list.first()).ok_or("keine Version")?.version.clone(),
    };
    println!("== {kind:?} {version} für Minecraft {minecraft} ({} Versionen)", list.len());

    let began = Instant::now();
    if std::env::var_os("DBL_FORGE_ASSETS").is_some() {
        let http = Downloader::default_client(true).map_err(text)?;
        let installer = Installer::new(http, dirs.clone());
        installer.install(minecraft, Options::default(), quiet(), cancel.clone()).await.map_err(text)?;
    } else {
        game_without_assets(&dirs, minecraft).await?;
    }
    let base = prepare::read_version(&dirs, minecraft).map_err(text)?;
    let java = JavaManager::new(dirs.clone())
        .map_err(text)?
        .ensure(
            &JavaRequirement::from_version_json(base.java_version.as_ref()),
            Options::default(),
            quiet(),
            cancel.clone(),
            false,
        )
        .await
        .map_err(text)?;
    println!("   Minecraft und Java {} geladen: {} s", java.version, began.elapsed().as_secs());

    let began = Instant::now();
    let id = profile_id(kind, minecraft, &version);
    let log = dirs.logs().join("loader").join(format!("{id}.log"));
    match client.prepare(&dirs, kind, minecraft, &version, &cancel).await.map_err(text)? {
        None => println!("   war schon installiert"),
        Some(installer) => {
            let done = client.run_installer(&dirs, &installer, &java.java, Options::default(), quiet(), &cancel).await;
            let done = done.map_err(|e| {
                let log = std::fs::read_to_string(&log).unwrap_or_default();
                let end: Vec<&str> = log.lines().rev().take(40).collect();
                format!("{e}\n{}", end.into_iter().rev().collect::<Vec<_>>().join("\n"))
            })?;
            println!("   installiert: {} s, {done:?}", began.elapsed().as_secs());
        }
    }
    let again = Instant::now();
    assert!(client.prepare(&dirs, kind, minecraft, &version, &cancel).await.map_err(text)?.is_none());
    println!("   noch einmal geprüft: {} ms", again.elapsed().as_millis());

    let v = prepare::read_version(&dirs, &id).map_err(text)?;
    assert_eq!(prepare::missing_files(&v, &dirs, &os).map_err(text)?, Vec::<std::path::PathBuf>::new());
    for other in [Os { name: "windows", arch: "x86_64" }, Os { name: "osx", arch: "arm64" }, Os::current()] {
        for t in plan_version(&v, &dirs, &other, UrlPolicy::Official).map_err(text)?.tasks {
            assert!(t.sha1.is_some() && t.urls.iter().all(|u| is_allowed_url(u)), "{t:?}");
        }
    }
    for f in &v.loader_files {
        let from = if f.url.is_some() { "geladen" } else { "erzeugt" };
        println!("   {from}: {}{}", f.path, if f.sha1.is_some() { "" } else { " (ohne Angabe der Prüfsumme)" });
    }

    let game_dir = home.join("Meine Spiele äöü").join(&id);
    let natives_dir = home.join("natives").join(&id);
    std::fs::create_dir_all(game_dir.join("config")).map_err(text)?;
    let mut extra_jvm = Vec::new();
    if std::env::var_os("DBL_FORGE_WINDOW").is_none() {
        // Each has its own way: 1.15 and 1.16, the others up to 1.19.3, those after that.
        extra_jvm.push("-Dfml.earlyprogresswindow=false".to_string());
        let old = compare_versions(minecraft, "1.19.4").is_lt();
        let key = if old { "splashscreen" } else { "earlyWindowControl" };
        std::fs::write(game_dir.join("config/fml.toml"), format!("{key} = false\n")).map_err(text)?;
    }
    natives::unpack_all(&args::native_jars(&v, &dirs, &os).map_err(text)?, &natives_dir).map_err(text)?;
    let auth = LaunchAuth {
        player_name: "Tester".into(),
        uuid: "00000000000040008000000000000001".into(),
        access_token: Secret::new("nur-ein-test-ohne-konto"),
        xuid: String::new(),
        client_id: String::new(),
    };
    let input = LaunchInput {
        version: &v,
        dirs: &dirs,
        os: &os,
        java: java.launch_binary(),
        game_dir: &game_dir,
        natives_dir: &natives_dir,
        game_assets: prepare::game_assets(&v, &dirs, &game_dir).map_err(text)?,
        memory: Memory { min_mb: 256, max_mb: 1536 },
        extra_jvm: &extra_jvm,
        resolution: None,
        quick_play: None,
        env: vec![],
    };
    let cmd = args::build(&input, &auth).map_err(text)?;

    let stop = Cancel::default();
    let limit = tokio::spawn({
        let stop = stop.clone();
        async move {
            tokio::time::sleep(Duration::from_secs(240)).await;
            stop.cancel();
        }
    });
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let (keep, enough) = (lines.clone(), stop.clone());
    let output = home.join(format!("start-{id}.log"));
    let began = Instant::now();
    let exit = process::run(&cmd, &auth.masker(), &output, stop, move |line| {
        let mut keep = keep.lock().unwrap();
        keep.push(line.text);
        // It asks the same question again and again.
        if keep.len() == 20_000 {
            enough.cancel();
        }
    })
    .await;
    limit.abort();
    let exit = exit.map_err(text)?;
    let lines = lines.lock().unwrap();
    println!("   Start: {} s, {} Zeilen, Ende {:?}", began.elapsed().as_secs(), lines.len(), exit.code);
    let bad =
        ["ClassNotFound", "NoClassDefFound", "ResolutionException", "LayerInstantiationException", "NoSuchMethod"];
    for line in lines.iter().filter(|l| bad.iter().any(|b| l.contains(b))) {
        println!("   !! {}", line.chars().take(300).collect::<String>());
    }
    let (start, end) = (lines.iter().skip(1).take(25), lines.iter().skip(26));
    let skip = end.len().saturating_sub(45);
    for line in start.chain(end.skip(skip)) {
        println!("   | {}", line.chars().take(220).collect::<String>());
    }
    Ok(())
}

#[tokio::test]
#[ignore = "installiert und startet Minecraft mit Forge und NeoForge"]
async fn real_installers() {
    let home = std::env::var_os("DBL_FORGE_HOME").expect("DBL_FORGE_HOME fehlt");
    let versions = std::env::var("DBL_FORGE_VERSIONS")
        .unwrap_or_else(|_| "forge/1.20.1 forge/1.12.2 neo-forge/1.21.1 neo-forge/26.4.1".into());
    let client = LoaderClient::new().unwrap();
    let mut failed = Vec::new();
    for spec in versions.split_whitespace() {
        if let Err(e) = try_out(Path::new(&home), &client, spec).await {
            println!("   FEHLER {spec}: {e}");
            failed.push(spec);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
