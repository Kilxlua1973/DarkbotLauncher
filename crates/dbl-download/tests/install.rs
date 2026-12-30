//! Komplette Installation einer Version gegen einen nachgebildeten Mojang-Server.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dbl_core::paths::DataDirs;
use dbl_download::hash::sha1_bytes;
use dbl_download::install::Installer;
use dbl_download::{Cancel, DownloadError, Downloader, Options, Os, Progress};
use serde_json::json;
use tokio::sync::watch;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

const LINUX: Os = Os { name: "linux", arch: "x86_64" };

async fn serve(s: &MockServer, p: &str, body: Vec<u8>) {
    Mock::given(path(p)).respond_with(ResponseTemplate::new(200).set_body_bytes(body)).mount(s).await;
}

/// Baut einen Mini-Mojang: Versionsliste, Versionsdatei, Asset-Index, Client, 2 Bibliotheken, 2 Assets.
async fn mini_mojang() -> MockServer {
    let s = MockServer::start().await;
    let b = s.uri();
    let client = b"client-jar-inhalt".to_vec();
    let lib = b"lib-inhalt".to_vec();
    let mac_lib = b"nur-mac".to_vec();
    let (asset1, asset2) = (b"sound".to_vec(), b"sprache".to_vec());
    let (h1, h2) = (sha1_bytes(&asset1), sha1_bytes(&asset2));
    let index = serde_json::to_vec(&json!({ "objects": {
        "minecraft/sounds/a.ogg": { "hash": h1, "size": asset1.len() },
        "minecraft/lang/de_de.json": { "hash": h2, "size": asset2.len() }
    }}))
    .unwrap();
    let version = serde_json::to_vec(&json!({
        "id": "1.99", "type": "release", "mainClass": "net.minecraft.client.main.Main",
        "downloads": { "client": { "sha1": sha1_bytes(&client), "size": client.len(), "url": format!("{b}/client.jar") } },
        "assetIndex": { "id": "99", "sha1": sha1_bytes(&index), "size": index.len(), "totalSize": 12, "url": format!("{b}/index.json") },
        "assets": "99",
        "javaVersion": { "component": "java-runtime-delta", "majorVersion": 21 },
        "libraries": [
            { "name": "de.test:lib:1.0", "downloads": { "artifact": {
                "path": "de/test/lib/1.0/lib-1.0.jar", "sha1": sha1_bytes(&lib), "size": lib.len(), "url": format!("{b}/lib.jar") } } },
            { "name": "de.test:mac:1.0", "rules": [{ "action": "allow", "os": { "name": "osx" } }],
              "downloads": { "artifact": {
                "path": "de/test/mac/1.0/mac-1.0.jar", "sha1": sha1_bytes(&mac_lib), "size": mac_lib.len(), "url": format!("{b}/mac.jar") } } }
        ]
    }))
    .unwrap();
    let manifest = serde_json::to_vec(&json!({
        "latest": { "release": "1.99", "snapshot": "1.99" },
        "versions": [{ "id": "1.99", "type": "release", "url": format!("{b}/version.json"),
                       "time": "t", "releaseTime": "2026-01-01T00:00:00+00:00", "sha1": sha1_bytes(&version), "complianceLevel": 1 }]
    }))
    .unwrap();
    serve(&s, "/manifest.json", manifest).await;
    serve(&s, "/version.json", version).await;
    serve(&s, "/index.json", index).await;
    serve(&s, "/client.jar", client).await;
    serve(&s, "/lib.jar", lib).await;
    serve(&s, &format!("/resources/{}/{h1}", &h1[..2]), asset1).await;
    serve(&s, &format!("/resources/{}/{h2}", &h2[..2]), asset2).await;
    // mac.jar wird absichtlich NICHT angeboten: unter Linux darf sie gar nicht angefragt werden.
    s
}

fn home(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("dbl-install-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[tokio::test]
async fn version_komplett_installieren_und_reparieren() {
    let s = mini_mojang().await;
    let h = home("komplett");
    let dirs = DataDirs::in_home(&h);
    let inst = Installer::for_tests(Downloader::default_client(false).unwrap(), dirs.clone(), &s.uri(), LINUX);

    let (tx, rx) = watch::channel(Progress::default());
    let sum = inst.install("1.99", Options::default(), tx, Cancel::default()).await.unwrap();
    assert_eq!(sum.java.as_ref().unwrap().major_version, 21);
    // Client + 1 Bibliothek (die Mac-Bibliothek nicht) + 2 Assets
    assert_eq!((sum.downloaded, sum.skipped), (4, 0));
    assert_eq!(rx.borrow().done_files, 4);
    let root = dirs.root.clone();
    for f in [
        "versions/1.99/1.99.json",
        "versions/1.99/1.99.jar",
        "libraries/de/test/lib/1.0/lib-1.0.jar",
        "assets/indexes/99.json",
        "cache/version_manifest_v2.json",
    ] {
        assert!(root.join(f).is_file(), "{f} fehlt");
    }
    assert!(!root.join("libraries/de/test/mac").exists());

    // Zweiter Lauf: alles schon da → nichts laden („Reparieren“ ist derselbe Aufruf)
    let (tx, _) = watch::channel(Progress::default());
    let again = inst.install("1.99", Options::default(), tx, Cancel::default()).await.unwrap();
    assert_eq!((again.downloaded, again.skipped), (0, 4));

    // Eine Datei kaputt machen → wird beim nächsten Lauf ersetzt
    std::fs::write(root.join("versions/1.99/1.99.jar"), b"kaputt").unwrap();
    let (tx, _) = watch::channel(Progress::default());
    let fixed = inst.install("1.99", Options::default(), tx, Cancel::default()).await.unwrap();
    assert_eq!(fixed.downloaded, 1);
    assert_eq!(std::fs::read(root.join("versions/1.99/1.99.jar")).unwrap(), b"client-jar-inhalt");
    std::fs::remove_dir_all(&h).unwrap();
}

#[tokio::test]
async fn versionsliste_auch_offline_und_unbekannte_version() {
    let s = mini_mojang().await;
    let h = home("offline");
    let dirs = DataDirs::in_home(&h);
    let inst = Installer::for_tests(Downloader::default_client(false).unwrap(), dirs.clone(), &s.uri(), LINUX);
    assert_eq!(inst.manifest().await.unwrap().latest.release, "1.99");

    let (tx, _) = watch::channel(Progress::default());
    let err = inst.install("2.0", Options::default(), tx, Cancel::default()).await.unwrap_err();
    assert!(matches!(err, DownloadError::UnknownVersion(_)));

    // Server weg → Liste kommt aus dem Zwischenspeicher
    drop(s);
    let offline = Installer::for_tests(Downloader::default_client(false).unwrap(), dirs, "http://127.0.0.1:9", LINUX);
    assert_eq!(offline.manifest().await.unwrap().latest.release, "1.99");
    std::fs::remove_dir_all(&h).unwrap();
}

#[tokio::test]
async fn alte_versionen_bekommen_assets_unter_ihrem_namen() {
    use dbl_download::assets::AssetIndex;
    use dbl_download::install::link_virtual_assets;
    let h = home("virtual");
    let objects = h.join("objects");
    let content = b"altes-sound".to_vec();
    let hash = sha1_bytes(&content);
    std::fs::create_dir_all(objects.join(&hash[..2])).unwrap();
    std::fs::write(objects.join(&hash[..2]).join(&hash), &content).unwrap();
    let index = AssetIndex::parse(&format!(
        r#"{{"virtual":true,"objects":{{"sound/step/grass1.ogg":{{"hash":"{hash}","size":{}}}}}}}"#,
        content.len()
    ))
    .unwrap();
    let target = h.join("virtual/legacy");
    link_virtual_assets(&index, &objects, &target).unwrap();
    assert_eq!(std::fs::read(target.join("sound/step/grass1.ogg")).unwrap(), content);
    // Zweimal ist harmlos
    link_virtual_assets(&index, &objects, &target).unwrap();

    let evil = AssetIndex::parse(&format!(
        r#"{{"virtual":true,"objects":{{"../../ausbruch":{{"hash":"{hash}","size":1}}}}}}"#
    ))
    .unwrap();
    assert!(link_virtual_assets(&evil, &objects, &target).is_err());
    std::fs::remove_dir_all(&h).unwrap();
}

#[tokio::test]
async fn loader_profile_on_top_of_base_version() {
    use dbl_download::install::read_merged;
    let s = mini_mojang().await;
    let b = s.uri();
    let loader = b"fabric-loader-jar".to_vec();
    let newer_lib = b"lib-2-inhalt".to_vec();
    serve(&s, "/maven/net/fabricmc/fabric-loader/0.1/fabric-loader-0.1.jar", loader.clone()).await;
    serve(&s, "/maven/de/test/lib/2.0/lib-2.0.jar", newer_lib.clone()).await;
    let h = home("loader");
    let dirs = DataDirs::in_home(&h);
    let id = "fabric-loader-0.1-1.99";
    let profile = json!({
        "id": id, "inheritsFrom": "1.99", "type": "release", "mainClass": "net.fabricmc.Knot",
        "arguments": { "game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "] },
        "libraries": [
            { "name": "net.fabricmc:fabric-loader:0.1", "url": format!("{b}/maven/"), "sha1": sha1_bytes(&loader) },
            { "name": "de.test:lib:2.0", "url": format!("{b}/maven"), "sha1": sha1_bytes(&newer_lib), "size": newer_lib.len() }
        ]
    });
    std::fs::create_dir_all(dirs.versions().join(id)).unwrap();
    std::fs::write(dirs.versions().join(id).join(format!("{id}.json")), profile.to_string()).unwrap();
    let inst = Installer::for_tests(Downloader::default_client(false).unwrap(), dirs.clone(), &b, LINUX);

    assert_eq!(inst.profile_base(id).await.unwrap(), "1.99");
    let (tx, _) = watch::channel(Progress::default());
    let sum = inst.install_profile(id, Options::default(), tx, Cancel::default()).await.unwrap();
    assert_eq!(sum.version, id);
    assert_eq!(sum.java.as_ref().unwrap().major_version, 21);
    // Base: client + lib + 2 assets; loader: 2 libraries (base files are not checked twice).
    assert_eq!((sum.downloaded, sum.skipped), (6, 0));
    let root = dirs.root.clone();
    assert!(root.join("libraries/net/fabricmc/fabric-loader/0.1/fabric-loader-0.1.jar").is_file());
    assert!(root.join("libraries/de/test/lib/2.0/lib-2.0.jar").is_file());

    let v = read_merged(&dirs, id).unwrap();
    assert_eq!((v.id.as_str(), v.jar_id(), v.main_class.as_str()), (id, "1.99", "net.fabricmc.Knot"));
    let names: Vec<&str> = v.libraries.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["net.fabricmc:fabric-loader:0.1", "de.test:lib:2.0", "de.test:mac:1.0"]);

    // Second run: everything is there.
    let (tx, _) = watch::channel(Progress::default());
    let again = inst.install_profile(id, Options::default(), tx, Cancel::default()).await.unwrap();
    assert_eq!((again.downloaded, again.skipped), (0, 6));

    // A profile whose base itself inherits is refused; so is a wrong id.
    let nested = json!({ "id": "x", "inheritsFrom": id, "mainClass": "m", "libraries": [] });
    std::fs::create_dir_all(dirs.versions().join("x")).unwrap();
    std::fs::write(dirs.versions().join("x/x.json"), nested.to_string()).unwrap();
    assert!(matches!(read_merged(&dirs, "x"), Err(DownloadError::Unsafe(_))));
    std::fs::create_dir_all(dirs.versions().join("y")).unwrap();
    std::fs::write(dirs.versions().join("y/y.json"), profile.to_string()).unwrap();
    assert!(matches!(read_merged(&dirs, "y"), Err(DownloadError::Unsafe(_))));
    assert!(matches!(read_merged(&dirs, "nope"), Err(DownloadError::UnknownVersion(_))));

    // A loader library without a checksum is never downloaded.
    let no_sum = json!({ "id": "z", "inheritsFrom": "1.99", "mainClass": "m",
        "libraries": [{ "name": "de.test:other:1.0", "url": format!("{b}/maven/") }] });
    std::fs::create_dir_all(dirs.versions().join("z")).unwrap();
    std::fs::write(dirs.versions().join("z/z.json"), no_sum.to_string()).unwrap();
    let (tx, _) = watch::channel(Progress::default());
    let err = inst.install_profile("z", Options::default(), tx, Cancel::default()).await.unwrap_err();
    assert!(matches!(err, DownloadError::Unsafe(_)), "{err:?}");
    std::fs::remove_dir_all(&h).unwrap();
}
