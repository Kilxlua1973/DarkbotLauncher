//! Against the real Fabric/Quilt servers (opt-in, needs internet):
//! `cargo test -p dbl-loaders --test online -- --ignored --nocapture`
//! Loads only the small profiles, the Mojang version file and one loader jar.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dbl_core::paths::DataDirs;
use dbl_download::hash::sha1_bytes;
use dbl_download::install::read_merged;
use dbl_download::manifest::VersionManifest;
use dbl_download::plan::{is_allowed_url, plan_version, UrlPolicy};
use dbl_download::{Cancel, Os};
use dbl_loaders::{LoaderClient, LoaderKind};

#[tokio::test]
#[ignore = "lädt Profile von meta.fabricmc.net und meta.quiltmc.org"]
async fn real_profiles_give_a_complete_checked_plan() {
    let home = std::env::temp_dir().join(format!("dbl-loaders-online-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let dirs = DataDirs::in_home(&home);
    let http = dbl_download::Downloader::default_client(true).unwrap();
    let get = |url: String| {
        let http = http.clone();
        async move { http.get(url).send().await.unwrap().bytes().await.unwrap().to_vec() }
    };
    // The base version file from Mojang (no game files).
    let manifest = VersionManifest::parse(
        &String::from_utf8(get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json".into()).await)
            .unwrap(),
    )
    .unwrap();
    for mc in ["1.21.4", "1.14.4"] {
        let entry = manifest.versions.iter().find(|v| v.id == mc).unwrap();
        let base = get(entry.url.clone()).await;
        std::fs::create_dir_all(dirs.versions().join(mc)).unwrap();
        std::fs::write(dirs.versions().join(mc).join(format!("{mc}.json")), base).unwrap();
    }

    let client = LoaderClient::new().unwrap();
    let cancel = Cancel::default();
    // No loader for very old versions: an empty list, not an error.
    for kind in [LoaderKind::Fabric, LoaderKind::Quilt] {
        assert!(client.versions(kind, "1.5.2", &cancel).await.unwrap().is_empty(), "{kind:?}");
    }
    // Old version names with a space are asked for encoded (Fabric has loaders for this one).
    let pre = client.versions(LoaderKind::Fabric, "1.14 Pre-Release 5", &cancel).await.unwrap();
    println!("Fabric für 1.14 Pre-Release 5: {} Versionen", pre.len());
    assert!(!pre.is_empty());
    // A loader version that does not exist for this Minecraft version.
    let err = client.install_profile(&dirs, LoaderKind::Fabric, "1.21.4", "0.1.0", &cancel).await.unwrap_err();
    assert_eq!(err.code(), "LOADER_NOT_AVAILABLE", "{err:?}");
    // Newest stable for 1.21.4, and an old `+build` version for 1.14.4.
    for (kind, mc, fixed) in [
        (LoaderKind::Fabric, "1.21.4", None),
        (LoaderKind::Quilt, "1.21.4", None),
        (LoaderKind::Fabric, "1.14.4", Some("0.10.6+build.214")),
    ] {
        let list = client.versions(kind, mc, &cancel).await.unwrap();
        let pick =
            fixed.map_or_else(|| list.iter().find(|v| v.stable).unwrap_or(&list[0]).version.clone(), str::to_string);
        assert!(list.iter().any(|v| v.version == pick && v.stable), "{pick}");
        println!("{kind:?}: {} Versionen, gewählt {pick}, neueste: {:?}", list.len(), &list[..3]);
        // Newest first, also where the server does not sort.
        assert!(list.windows(2).all(|w| dbl_loaders::compare_versions(&w[0].version, &w[1].version).is_ge()));
        let id = client.install_profile(&dirs, kind, mc, &pick, &cancel).await.unwrap();
        let merged = read_merged(&dirs, &id).unwrap();
        assert_eq!(merged.jar_id(), mc);
        assert!(merged.main_class.contains("KnotClient"), "{}", merged.main_class);
        for os in [Os { name: "windows", arch: "x86_64" }, Os { name: "osx", arch: "arm64" }, Os::current()] {
            let plan = plan_version(&merged, &dirs, &os, UrlPolicy::Official).unwrap();
            for t in &plan.tasks {
                assert!(t.sha1.is_some(), "{:?}", t.urls);
                assert!(t.urls.iter().all(|u| is_allowed_url(u)), "{:?}", t.urls);
            }
        }
        // The checksum taken from the repository's `.sha1` file matches the real file.
        let saved: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dirs.versions().join(&id).join(format!("{id}.json"))).unwrap(),
        )
        .unwrap();
        let loader = saved["libraries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"].as_str().unwrap().contains("-loader:"))
            .unwrap();
        let name = loader["name"].as_str().unwrap();
        let url = format!(
            "{}/{}",
            loader["url"].as_str().unwrap().trim_end_matches('/'),
            dbl_download::version::maven_path(name).unwrap()
        );
        let jar = get(url).await;
        assert_eq!(sha1_bytes(&jar), loader["sha1"].as_str().unwrap(), "{name}");
        println!("{name}: {} Byte, Prüfsumme stimmt", jar.len());
    }
    std::fs::remove_dir_all(&home).unwrap();
}
