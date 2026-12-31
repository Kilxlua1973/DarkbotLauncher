//! Fabric/Quilt version lists and profiles against a mock meta server.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dbl_core::paths::DataDirs;
use dbl_download::Cancel;
use dbl_loaders::{LoaderClient, LoaderError, LoaderKind, LoaderVersion};
use serde_json::json;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

async fn serve(s: &MockServer, p: &str, body: String, times: u64) {
    Mock::given(path(p)).respond_with(ResponseTemplate::new(200).set_body_string(body)).expect(times).mount(s).await;
}

fn home(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("dbl-loaders-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[tokio::test]
async fn version_lists_newest_first_with_stable_flag() {
    let s = MockServer::start().await;
    // Fabric marks only its newest release as "stable"; older releases are not betas.
    let fabric = json!([
        { "loader": { "version": "0.18.0-beta.1", "stable": false } },
        { "loader": { "version": "0.17.2", "stable": true } },
        { "loader": { "version": "0.17.1", "stable": false } },
        { "loader": { "version": "../evil", "stable": true } },
        { "nothing": true }
    ]);
    serve(&s, "/fabric/v2/versions/loader/1.21.4", fabric.to_string(), 1).await;
    // Quilt does not sort its list.
    let quilt = json!([
        { "loader": { "version": "0.20.0-beta.9" } },
        { "loader": { "version": "0.24.0" } },
        { "loader": { "version": "0.29.0-beta.3" } },
        { "loader": { "version": "0.28.1" } },
        { "loader": { "version": "0.28.1" } }
    ]);
    serve(&s, "/quilt/v3/versions/loader/1.21.4", quilt.to_string(), 1).await;
    let c = LoaderClient::for_tests(&s.uri());
    let cancel = Cancel::default();
    let v = |version: &str, stable| LoaderVersion { version: version.into(), stable, recommended: false };
    assert_eq!(
        c.versions(LoaderKind::Fabric, "1.21.4", &cancel).await.unwrap(),
        [v("0.18.0-beta.1", false), v("0.17.2", true), v("0.17.1", true)]
    );
    assert_eq!(
        c.versions(LoaderKind::Quilt, "1.21.4", &cancel).await.unwrap(),
        [v("0.29.0-beta.3", false), v("0.28.1", true), v("0.24.0", true), v("0.20.0-beta.9", false)]
    );
    let err = c.versions(LoaderKind::Fabric, "1.21/x", &cancel).await.unwrap_err();
    assert_eq!(err.code(), "LOADER_UNSAFE");
    // Unknown Minecraft version: Fabric answers 400, Quilt 404 → "none for this version".
    Mock::given(path("/fabric/v2/versions/loader/1.5.2"))
        .respond_with(ResponseTemplate::new(400).set_body_string("[]"))
        .mount(&s)
        .await;
    assert_eq!(c.versions(LoaderKind::Fabric, "1.5.2", &cancel).await.unwrap(), []);
    assert_eq!(c.versions(LoaderKind::Quilt, "9.9", &cancel).await.unwrap(), []);
    // Fabric's 404 is an unknown address, not "no loader": it stays an error.
    Mock::given(path("/fabric/v2/versions/loader/1.21.6")).respond_with(ResponseTemplate::new(404)).mount(&s).await;
    assert!(c.versions(LoaderKind::Fabric, "1.21.6", &cancel).await.is_err());
    // Old version names with spaces are asked for encoded.
    serve(
        &s,
        "/quilt/v3/versions/loader/1.14%20Pre-Release%205",
        json!([{ "loader": { "version": "0.17.0" } }]).to_string(),
        1,
    )
    .await;
    assert_eq!(c.versions(LoaderKind::Quilt, "1.14 Pre-Release 5", &cancel).await.unwrap(), [v("0.17.0", true)]);
    // Other server errors stay errors.
    Mock::given(path("/fabric/v2/versions/loader/1.21.5")).respond_with(ResponseTemplate::new(503)).mount(&s).await;
    let err = c.versions(LoaderKind::Fabric, "1.21.5", &cancel).await.unwrap_err();
    assert!(matches!(err, LoaderError::Http { status: 503, .. }), "{err:?}");
}

#[tokio::test]
async fn profile_is_saved_with_a_checksum_for_every_library() {
    let s = MockServer::start().await;
    let b = s.uri();
    let id = "fabric-loader-0.17.2-1.21.4";
    let profile = json!({
        "id": id, "inheritsFrom": "1.21.4", "type": "release",
        "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
        "arguments": { "game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "] },
        "libraries": [
            { "name": "org.ow2.asm:asm:9.9", "url": format!("{b}/maven/"), "sha1": SHA, "size": 5 },
            { "name": "net.fabricmc:fabric-loader:0.17.2", "url": format!("{b}/maven/") }
        ]
    });
    serve(&s, "/fabric/v2/versions/loader/1.21.4/0.17.2/profile/json", profile.to_string(), 1).await;
    // Repositories answer `<hash>` or `<hash>  <file>`.
    serve(
        &s,
        "/maven/net/fabricmc/fabric-loader/0.17.2/fabric-loader-0.17.2.jar.sha1",
        "ABCDEF0123456789ABCDEF0123456789ABCDEF01  fabric-loader-0.17.2.jar\n".into(),
        1,
    )
    .await;
    let h = home("profile");
    let dirs = DataDirs::in_home(&h);
    let c = LoaderClient::for_tests(&b);
    let got = c.install_profile(&dirs, LoaderKind::Fabric, "1.21.4", "0.17.2", &Cancel::default()).await.unwrap();
    assert_eq!(got, id);
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dirs.versions().join(id).join(format!("{id}.json"))).unwrap())
            .unwrap();
    assert_eq!(saved["libraries"][0]["sha1"], SHA);
    assert_eq!(saved["libraries"][1]["sha1"], "abcdef0123456789abcdef0123456789abcdef01");
    assert_eq!(saved["mainClass"], "net.fabricmc.loader.impl.launch.knot.KnotClient");
    assert!(!dirs.versions().join(id).join(format!("{id}.json.tmp")).exists());

    // Saved already: no second request (the mocks expect exactly one call).
    let again = c.install_profile(&dirs, LoaderKind::Fabric, "1.21.4", "0.17.2", &Cancel::default()).await.unwrap();
    assert_eq!(again, id);
    drop(s);
    std::fs::remove_dir_all(&h).unwrap();
}

#[tokio::test]
async fn a_stale_saved_profile_is_loaded_again() {
    let s = MockServer::start().await;
    let b = s.uri();
    // Old Fabric versions carry a build part: `0.10.6+build.214`.
    let id = "fabric-loader-0.10.6+build.214-1.14.4";
    let fresh = json!({ "id": id, "inheritsFrom": "1.14.4", "mainClass": "m",
        "libraries": [{ "name": "net.fabricmc:fabric-loader:0.10.6+build.214", "url": format!("{b}/maven/"), "sha1": SHA }] });
    serve(&s, "/fabric/v2/versions/loader/1.14.4/0.10.6+build.214/profile/json", fresh.to_string(), 1).await;
    let h = home("stale");
    // forget_profile removes a saved profile (nothing there: no error).
    LoaderClient::forget_profile(&DataDirs::in_home(&h), LoaderKind::Fabric, "1.14.4", "0.10.6+build.214");
    let dirs = DataDirs::in_home(&h);
    let file = dirs.versions().join(id).join(format!("{id}.json"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    // Saved earlier, but a library has no checksum (changed by hand or an old launcher).
    let stale = json!({ "id": id, "inheritsFrom": "1.14.4", "mainClass": "m",
        "libraries": [{ "name": "net.fabricmc:fabric-loader:0.10.6+build.214", "url": format!("{b}/maven/") }] });
    std::fs::write(&file, stale.to_string()).unwrap();
    let c = LoaderClient::for_tests(&b);
    let got =
        c.install_profile(&dirs, LoaderKind::Fabric, "1.14.4", "0.10.6+build.214", &Cancel::default()).await.unwrap();
    assert_eq!(got, id);
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["libraries"][0]["sha1"], SHA);
    // The id with `+` is a valid version folder for download and start.
    assert!(dbl_download::plan::safe_id(id).is_ok());
    LoaderClient::forget_profile(&dirs, LoaderKind::Fabric, "1.14.4", "0.10.6+build.214");
    assert!(!file.exists());
    drop(s);
    std::fs::remove_dir_all(&h).unwrap();
}

#[tokio::test]
async fn wrong_or_unsafe_profiles_are_refused() {
    let s = MockServer::start().await;
    let b = s.uri();
    let h = home("refused");
    let dirs = DataDirs::in_home(&h);
    let c = LoaderClient::for_tests(&b);
    let cancel = Cancel::default();

    // Profile for another Minecraft version.
    let other =
        json!({ "id": "quilt-loader-0.28.1-1.20.1", "inheritsFrom": "1.20.1", "mainClass": "m", "libraries": [] });
    serve(&s, "/quilt/v3/versions/loader/1.21.4/0.28.1/profile/json", other.to_string(), 1).await;
    let err = c.install_profile(&dirs, LoaderKind::Quilt, "1.21.4", "0.28.1", &cancel).await.unwrap_err();
    assert_eq!(err.code(), "LOADER_UNSAFE");

    // Library name that climbs out of the libraries folder.
    let climb = json!({ "id": "quilt-loader-0.28.2-1.21.4", "inheritsFrom": "1.21.4", "mainClass": "m",
        "libraries": [{ "name": "..:..:1", "url": format!("{b}/maven/") }] });
    serve(&s, "/quilt/v3/versions/loader/1.21.4/0.28.2/profile/json", climb.to_string(), 1).await;
    let err = c.install_profile(&dirs, LoaderKind::Quilt, "1.21.4", "0.28.2", &cancel).await.unwrap_err();
    assert_eq!(err.code(), "LOADER_UNSAFE");

    // Checksum file that is not a checksum.
    let bad = json!({ "id": "quilt-loader-0.28.3-1.21.4", "inheritsFrom": "1.21.4", "mainClass": "m",
        "libraries": [{ "name": "org.quiltmc:quilt-loader:0.28.3", "url": format!("{b}/maven/") }] });
    serve(&s, "/quilt/v3/versions/loader/1.21.4/0.28.3/profile/json", bad.to_string(), 1).await;
    serve(&s, "/maven/org/quiltmc/quilt-loader/0.28.3/quilt-loader-0.28.3.jar.sha1", "<html>".into(), 1).await;
    let err = c.install_profile(&dirs, LoaderKind::Quilt, "1.21.4", "0.28.3", &cancel).await.unwrap_err();
    assert_eq!(err.code(), "LOADER_FAILED");

    // This loader version does not exist for the Minecraft version (meta server: 400/404).
    Mock::given(path("/quilt/v3/versions/loader/1.21.4/0.1.0/profile/json"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&s)
        .await;
    let err = c.install_profile(&dirs, LoaderKind::Quilt, "1.21.4", "0.1.0", &cancel).await.unwrap_err();
    assert_eq!(err.code(), "LOADER_NOT_AVAILABLE");

    // Unsafe input, cancelled request.
    let err = c.install_profile(&dirs, LoaderKind::Fabric, "1.21.4", "../../x", &cancel).await.unwrap_err();
    assert_eq!(err.code(), "LOADER_UNSAFE");
    let stopped = Cancel::default();
    stopped.cancel();
    let err = c.install_profile(&dirs, LoaderKind::Fabric, "1.21.4", "0.1.0", &stopped).await.unwrap_err();
    assert!(matches!(err, LoaderError::Cancelled));
    // Nothing was saved for any of them.
    assert!(!dirs.versions().exists() || std::fs::read_dir(dirs.versions()).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn official_hosts_only() {
    use dbl_download::plan::is_allowed_url;
    assert!(is_allowed_url("https://meta.fabricmc.net/v2/versions/loader/1.21.4"));
    assert!(is_allowed_url("https://maven.quiltmc.org/repository/release/x.jar"));
    assert!(!is_allowed_url("http://maven.fabricmc.net/x.jar"));
    assert!(!is_allowed_url("https://maven.fabricmc.net.evil.example/x.jar"));
}
