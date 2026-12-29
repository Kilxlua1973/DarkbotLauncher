//! Real download from Mojang (opt-in, needs internet and ~200 MB):
//! `DBL_JAVA_TEST_HOME=/some/empty/dir cargo test -p dbl-java --test online -- --ignored`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dbl_core::paths::DataDirs;
use dbl_download::{Cancel, Options, Progress};
use dbl_java::{JavaManager, JavaRequirement};

#[tokio::test]
#[ignore = "lädt echt von Mojang"]
async fn installs_java_25_from_mojang() {
    let home = std::env::var_os("DBL_JAVA_TEST_HOME").expect("DBL_JAVA_TEST_HOME setzen");
    let m = JavaManager::new(DataDirs::in_home(std::path::Path::new(&home))).unwrap();
    let req = JavaRequirement { component: Some("java-runtime-epsilon".into()), major: 25 };
    let (tx, _rx) = tokio::sync::watch::channel(Progress::default());
    let rt = m.ensure(&req, Options::default(), tx, Cancel::default(), false).await.unwrap();
    println!("{rt:?}");
    assert_eq!(rt.major, 25);
    let info = dbl_java::probe::probe(&rt.java).await.unwrap();
    println!("{info:?}");
    // Verify mode: every file is checked again, nothing is downloaded.
    let (tx, _rx) = tokio::sync::watch::channel(Progress::default());
    let again = m.ensure(&req, Options::default(), tx, Cancel::default(), true).await.unwrap();
    assert_eq!(again, rt);
}

/// A component Mojang does not have → Temurin from Adoptium (redirect to GitHub, SHA256).
#[tokio::test]
#[ignore = "lädt echt von Adoptium"]
async fn falls_back_to_adoptium() {
    let home = std::env::var_os("DBL_JAVA_TEST_HOME").expect("DBL_JAVA_TEST_HOME setzen");
    let m = JavaManager::new(DataDirs::in_home(std::path::Path::new(&home))).unwrap();
    let req = JavaRequirement { component: Some("gibt-es-nicht".into()), major: 21 };
    let (tx, _rx) = tokio::sync::watch::channel(Progress::default());
    let rt = m.ensure(&req, Options::default(), tx, Cancel::default(), false).await.unwrap();
    println!("{rt:?}");
    assert_eq!((rt.major, rt.source), (21, dbl_java::RuntimeSource::Adoptium));
}

/// Every real Mojang runtime manifest (all platforms, all components) must pass the safety
/// checks of `plan` (only manifests are loaded, a few MB).
#[tokio::test]
#[ignore = "lädt alle Manifeste von Mojang"]
async fn every_real_manifest_passes_the_checks() {
    let http = dbl_download::Downloader::default_client(true).unwrap();
    let index = dbl_java::mojang::parse_index(
        &http.get(dbl_java::mojang::INDEX_URL).send().await.unwrap().text().await.unwrap(),
    )
    .unwrap();
    let mut checked = 0;
    for (platform, comps) in &index {
        for (component, entries) in comps {
            let Some(e) = entries.first() else { continue };
            let text = http.get(&e.manifest.url).send().await.unwrap().text().await.unwrap();
            let m = dbl_java::mojang::parse_manifest(&text).unwrap();
            let plan = dbl_java::mojang::plan(&m, std::path::Path::new("/x"), true);
            assert!(plan.is_ok(), "{platform}/{component}: {plan:?}");
            checked += 1;
        }
    }
    println!("{checked} Manifeste geprüft");
    assert!(checked > 20);
}
