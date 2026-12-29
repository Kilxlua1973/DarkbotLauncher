//! Planung mit echten (gekürzten) Versionsdaten von Mojang: welche Dateien je System.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use dbl_core::paths::DataDirs;
use dbl_download::plan::{plan_assets, plan_version, UrlPolicy};
use dbl_download::version::VersionJson;
use dbl_download::{DownloadError, Os};

fn load(name: &str) -> VersionJson {
    VersionJson::parse(
        &std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap(),
    )
    .unwrap()
}

const LINUX: Os = Os { name: "linux", arch: "x86_64" };
const MAC: Os = Os { name: "osx", arch: "arm64" };
const WIN: Os = Os { name: "windows", arch: "x86_64" };

fn dirs() -> DataDirs {
    DataDirs::in_home(Path::new("/home/test"))
}

#[test]
fn alte_version_mit_nativen_klassifikatoren() {
    let v = load("1.12.2-gekuerzt.json");
    assert_eq!(v.java_version.as_ref().unwrap().major_version, 8);

    let linux = plan_version(&v, &dirs(), &LINUX, UrlPolicy::Official).unwrap();
    // Client, authlib, lwjgl 2.9.4 + platform, 3 × natives-linux, text2speech (doppelt gelistet → 1×), Logging
    assert_eq!(linux.tasks.len(), 9, "{:#?}", linux.tasks.iter().map(|t| &t.dest).collect::<Vec<_>>());
    assert_eq!(linux.natives.len(), 3);
    assert!(linux.natives.iter().all(|p| p.to_string_lossy().ends_with("-natives-linux.jar")));
    // macOS: andere lwjgl-Version, text2speech hat keine macOS-Natives
    let mac = plan_version(&v, &dirs(), &MAC, UrlPolicy::Official).unwrap();
    assert_eq!(mac.tasks.len(), 7);
    assert_eq!(mac.natives.len(), 2);
    assert!(mac.tasks.iter().any(|t| t.dest.to_string_lossy().contains("lwjgl/2.9.2-nightly-20140822")));
    assert!(!mac.tasks.iter().any(|t| t.dest.to_string_lossy().contains("lwjgl/2.9.4")));

    let client = &linux.tasks[0];
    assert_eq!(client.dest, Path::new("/home/test/.darkbot-launcher/versions/1.12.2/1.12.2.jar"));
    assert_eq!(client.sha1.as_deref(), Some("0f275bc1547d01fa5f56ba34bdc87d981ee12daf"));
    assert!(linux.tasks.iter().any(|t| t.dest.ends_with("assets/log_configs/client-1.12.xml")));
}

#[test]
fn neue_version_mit_natives_als_eigene_bibliotheken() {
    let v = load("26.4.1-gekuerzt.json");
    assert_eq!(v.java_version.as_ref().unwrap().major_version, 25);
    let count = |os: &Os| plan_version(&v, &dirs(), os, UrlPolicy::Official).unwrap();
    assert_eq!(count(&LINUX).tasks.len(), 7);
    assert_eq!(count(&MAC).tasks.len(), 9, "macOS lädt Intel- und Apple-Silicon-Natives");
    assert_eq!(count(&WIN).tasks.len(), 8);
    assert!(count(&LINUX).natives.is_empty(), "neue Versionen entpacken keine Klassifikatoren");
    let total: u64 = count(&LINUX).total_bytes();
    assert!(total > 42_000_000, "Client-JAR allein hat ~42 MB");
}

#[test]
fn fremde_adressen_und_boese_pfade_werden_abgelehnt() {
    let mut v = load("26.4.1-gekuerzt.json");
    v.libraries[0].downloads.as_mut().unwrap().artifact.as_mut().unwrap().url = "https://evil.example/x.jar".into();
    assert!(matches!(plan_version(&v, &dirs(), &LINUX, UrlPolicy::Official), Err(DownloadError::Unsafe(_))));

    let mut v = load("26.4.1-gekuerzt.json");
    v.libraries[0].downloads.as_mut().unwrap().artifact.as_mut().unwrap().path = Some("../../../.bashrc".into());
    assert!(matches!(plan_version(&v, &dirs(), &LINUX, UrlPolicy::Official), Err(DownloadError::Unsafe(_))));

    let mut v = load("26.4.1-gekuerzt.json");
    v.id = "../ausbruch".into();
    assert!(matches!(plan_version(&v, &dirs(), &LINUX, UrlPolicy::Official), Err(DownloadError::Unsafe(_))));
}

#[test]
fn assets_einmal_je_hash() {
    let index = dbl_download::assets::AssetIndex::parse(
        r#"{"objects":{
            "a.ogg":{"hash":"bdf48ef6b5d0d23bbb02e17d04865216179f510a","size":10},
            "b.ogg":{"hash":"bdf48ef6b5d0d23bbb02e17d04865216179f510a","size":10},
            "c.png":{"hash":"0d000710b71ca9aafabd8f587768431d0b560b32","size":5}}}"#,
    )
    .unwrap();
    let tasks = plan_assets(&index, &dirs(), "https://resources.download.minecraft.net").unwrap();
    assert_eq!(tasks.len(), 2);
    let t = tasks.iter().find(|t| t.sha1.as_deref() == Some("bdf48ef6b5d0d23bbb02e17d04865216179f510a")).unwrap();
    assert_eq!(t.urls[0], "https://resources.download.minecraft.net/bd/bdf48ef6b5d0d23bbb02e17d04865216179f510a");
    assert!(t.dest.ends_with("assets/objects/bd/bdf48ef6b5d0d23bbb02e17d04865216179f510a"));

    let bad = dbl_download::assets::AssetIndex::parse(r#"{"objects":{"x":{"hash":"../../x","size":1}}}"#).unwrap();
    assert!(plan_assets(&bad, &dirs(), "https://resources.download.minecraft.net").is_err());
}
