//! Java installation against a local mock server: Mojang runtime, Adoptium tar.gz and zip,
//! fallback, and malicious manifests/archives. Unix only (the "java" is a small shell script).
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use dbl_core::paths::DataDirs;
use dbl_download::hash::{sha1_bytes, to_hex};
use dbl_download::{Cancel, Options, Os, Progress};
use dbl_java::{JavaError, JavaManager, JavaRequirement, RuntimeSource};
use sha2::Digest;
use tokio::sync::watch;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Tests run one after another: executing a freshly written script while another thread
/// forks can fail with "text file busy".
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn fake_java(major: u32) -> Vec<u8> {
    format!(
        "#!/bin/sh\necho '    java.version = {major}.0.5' >&2\necho '    java.vendor = Test' >&2\necho '    os.arch = amd64' >&2\n"
    )
    .into_bytes()
}

fn sha256(data: &[u8]) -> String {
    to_hex(&sha2::Sha256::digest(data))
}

fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("dbl-java-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn opts() -> Options {
    Options { retries: 0, ..Options::default() }
}

fn chan() -> watch::Sender<Progress> {
    watch::channel(Progress::default()).0
}

fn linux() -> Os {
    Os { name: "linux", arch: "x86_64" }
}

fn req(component: &str, major: u32) -> JavaRequirement {
    JavaRequirement { component: Some(component.into()), major }
}

/// Index with one component for `platform`, pointing at `/manifest.json`.
fn index_json(base: &str, platform: &str, component: &str, manifest: &[u8]) -> String {
    format!(
        r#"{{"{platform}":{{"{component}":[{{"manifest":{{"sha1":"{}","size":{},"url":"{base}/manifest.json"}},"version":{{"name":"21.0.5","released":"x"}}}}]}}}}"#,
        sha1_bytes(manifest),
        manifest.len()
    )
}

async fn mount_bytes(server: &MockServer, p: &str, body: Vec<u8>) {
    Mock::given(method("GET"))
        .and(path(p))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
        .mount(server)
        .await;
}

/// Mounts index + manifest + `bin/java` (fake, given major) for one platform/component.
async fn mount_mojang(server: &MockServer, platform: &str, component: &str, major: u32) {
    let base = server.uri();
    let java = fake_java(major);
    let manifest = format!(
        r#"{{"files":{{"bin":{{"type":"directory"}},"bin/java":{{"type":"file","executable":true,"downloads":{{"raw":{{"sha1":"{}","size":{},"url":"{base}/f/java{major}"}}}}}}}}}}"#,
        sha1_bytes(&java),
        java.len()
    )
    .into_bytes();
    mount_bytes(server, "/java/all.json", index_json(&base, platform, component, &manifest).into_bytes()).await;
    mount_bytes(server, "/manifest.json", manifest).await;
    mount_bytes(server, &format!("/f/java{major}"), java).await;
}

#[tokio::test]
async fn mojang_runtime_is_installed_and_reused_offline() {
    let _g = SERIAL.lock().await;
    let server = MockServer::start().await;
    let base = server.uri();
    let java = fake_java(21);
    let lib = b"library".to_vec();
    let manifest = format!(
        r#"{{"files":{{
            "bin":{{"type":"directory"}},
            "bin/java":{{"type":"file","executable":true,"downloads":{{"raw":{{"sha1":"{}","size":{},"url":"{base}/f/java"}}}}}},
            "lib/libx.so":{{"type":"file","executable":false,"downloads":{{"raw":{{"sha1":"{}","size":{},"url":"{base}/f/lib"}}}}}},
            "lib/java-link":{{"type":"link","target":"../bin/java"}}
        }}}}"#,
        sha1_bytes(&java),
        java.len(),
        sha1_bytes(&lib),
        lib.len()
    )
    .into_bytes();
    Mock::given(method("GET"))
        .and(path("/java/all.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(index_json(
            &base,
            "linux",
            "java-runtime-delta",
            &manifest,
        )))
        .expect(1)
        .mount(&server)
        .await;
    mount_bytes(&server, "/manifest.json", manifest).await;
    mount_bytes(&server, "/f/java", java).await;
    mount_bytes(&server, "/f/lib", lib).await;

    let home = temp("mojang");
    let m = JavaManager::for_tests(DataDirs::in_home(&home), &base, linux()).unwrap();
    let rt = m.ensure(&req("java-runtime-delta", 21), opts(), chan(), Cancel::default(), false).await.unwrap();
    assert_eq!(rt.major, 21);
    assert_eq!(rt.source, RuntimeSource::Mojang { component: "java-runtime-delta".into() });
    assert!(rt.java.ends_with("java/mojang/linux/java-runtime-delta/bin/java"));
    assert_eq!(std::fs::metadata(&rt.java).unwrap().permissions().mode() & 0o111, 0o111);
    let link = rt.java.parent().unwrap().parent().unwrap().join("lib/java-link");
    assert_eq!(std::fs::read_link(&link).unwrap(), Path::new("../bin/java"));
    assert!(rt.java.parent().unwrap().parent().unwrap().join(".dbl-runtime.json").is_file());

    // Second time: straight from the marker, no request (the index mock expects exactly 1).
    let again = m.ensure(&req("java-runtime-delta", 21), opts(), chan(), Cancel::default(), false).await.unwrap();
    assert_eq!(again, rt);
    assert_eq!(m.installed(), vec![rt]);
    std::fs::remove_dir_all(&home).unwrap();
}

#[tokio::test]
async fn mojang_link_leaving_the_folder_is_refused() {
    let _g = SERIAL.lock().await;
    let server = MockServer::start().await;
    let base = server.uri();
    let manifest = br#"{"files":{"bin/evil":{"type":"link","target":"../../../../../etc/passwd"}}}"#.to_vec();
    mount_bytes(&server, "/java/all.json", index_json(&base, "linux", "java-runtime-delta", &manifest).into_bytes())
        .await;
    mount_bytes(&server, "/manifest.json", manifest).await;
    let home = temp("evil-link");
    let m = JavaManager::for_tests(DataDirs::in_home(&home), &base, linux()).unwrap();
    let err = m.ensure(&req("java-runtime-delta", 21), opts(), chan(), Cancel::default(), false).await.unwrap_err();
    assert!(matches!(err, JavaError::Unsafe(_)), "{err:?}");
    assert!(m.installed().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}

fn tar_gz(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    for (name, data, mode) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(*mode);
        h.set_entry_type(tar::EntryType::Regular);
        b.append_data(&mut h, name, *data).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}

fn zip_file(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data, mode) in entries {
        let o = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
        w.start_file(*name, o).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

async fn mount_adoptium(
    server: &MockServer,
    major: u32,
    os: &str,
    arch: &str,
    name: &str,
    archive: &[u8],
    checksum: &str,
) {
    let base = server.uri();
    let body = format!(
        r#"[{{"binary":{{"package":{{"name":"{name}","link":"{base}/dl/{name}","checksum":"{checksum}","size":{}}}}},"version":{{"semver":"{major}.0.5+11"}}}}]"#,
        archive.len()
    );
    Mock::given(method("GET"))
        .and(path(format!("/adoptium/v3/assets/latest/{major}/hotspot")))
        .and(query_param("os", os))
        .and(query_param("architecture", arch))
        .and(query_param("image_type", "jre"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(server)
        .await;
    mount_bytes(server, &format!("/dl/{name}"), archive.to_vec()).await;
}

#[tokio::test]
async fn adoptium_tar_gz_where_mojang_has_nothing() {
    let _g = SERIAL.lock().await;
    let server = MockServer::start().await;
    let archive =
        tar_gz(&[("jdk-21.0.5+11-jre/bin/java", &fake_java(21), 0o755), ("jdk-21.0.5+11-jre/release", b"x", 0o644)]);
    mount_adoptium(&server, 21, "linux", "aarch64", "OpenJDK21U-jre.tar.gz", &archive, &sha256(&archive)).await;
    let home = temp("adoptium-tar");
    // Linux ARM: Mojang has no runtime, so the index is not even asked.
    let m =
        JavaManager::for_tests(DataDirs::in_home(&home), &server.uri(), Os { name: "linux", arch: "arm64" }).unwrap();
    let rt = m
        .ensure(&JavaRequirement { component: None, major: 21 }, opts(), chan(), Cancel::default(), false)
        .await
        .unwrap();
    assert_eq!((rt.major, rt.source.clone()), (21, RuntimeSource::Adoptium));
    assert!(rt.java.ends_with("java/adoptium/21-linux-aarch64/jdk-21.0.5+11-jre/bin/java"));
    assert!(!home.join(".darkbot-launcher/cache/java/OpenJDK21U-jre.tar.gz").exists(), "archive is cleaned up");
    // Verify mode runs it once more instead of downloading again.
    let again = m
        .ensure(&JavaRequirement { component: None, major: 21 }, opts(), chan(), Cancel::default(), true)
        .await
        .unwrap();
    assert_eq!(again, rt);
    std::fs::remove_dir_all(&home).unwrap();
}

#[tokio::test]
async fn adoptium_zip_as_fallback_on_windows_with_javaw() {
    let _g = SERIAL.lock().await;
    let server = MockServer::start().await;
    let base = server.uri();
    // Mojang's index has windows-arm64, but not this component → Adoptium.
    let other = b"{}".to_vec();
    mount_bytes(
        &server,
        "/java/all.json",
        index_json(&base, "windows-arm64", "java-runtime-epsilon", &other).into_bytes(),
    )
    .await;
    let archive = zip_file(&[
        ("jdk-8u432-jre/bin/java.exe", &fake_java(8), 0o755),
        ("jdk-8u432-jre/bin/javaw.exe", &fake_java(8), 0o755),
    ]);
    mount_adoptium(&server, 8, "windows", "aarch64", "OpenJDK8U-jre.zip", &archive, &sha256(&archive)).await;
    let home = temp("adoptium-zip");
    let m = JavaManager::for_tests(DataDirs::in_home(&home), &base, Os { name: "windows", arch: "arm64" }).unwrap();
    let rt = m.ensure(&req("jre-legacy", 8), opts(), chan(), Cancel::default(), false).await.unwrap();
    assert_eq!(rt.major, 8);
    assert!(rt.launch_binary().ends_with("bin/javaw.exe"));
    std::fs::remove_dir_all(&home).unwrap();
}

#[tokio::test]
async fn wrong_checksum_and_missing_build() {
    let _g = SERIAL.lock().await;
    let server = MockServer::start().await;
    let archive = tar_gz(&[("jdk/bin/java", &fake_java(17), 0o755)]);
    mount_adoptium(&server, 17, "linux", "aarch64", "OpenJDK17U-jre.tar.gz", &archive, &"0".repeat(64)).await;
    let home = temp("adoptium-bad");
    let m =
        JavaManager::for_tests(DataDirs::in_home(&home), &server.uri(), Os { name: "linux", arch: "arm64" }).unwrap();
    let err = m
        .ensure(&JavaRequirement { component: None, major: 17 }, opts(), chan(), Cancel::default(), false)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "JAVA_DOWNLOAD_FAILED", "{err:?}");
    assert!(m.installed().is_empty());

    // Java 11 is not offered at all (mock answers 404) → JAVA_UNAVAILABLE.
    let err = m
        .ensure(&JavaRequirement { component: None, major: 11 }, opts(), chan(), Cancel::default(), false)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "JAVA_UNAVAILABLE", "{err:?}");
    std::fs::remove_dir_all(&home).unwrap();
}

/// A tar entry whose name is written raw into the header (the builder refuses `..`).
fn tar_gz_raw(name: &str, kind: tar::EntryType, link: Option<&str>) -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    let mut h = tar::Header::new_old();
    let bytes = name.as_bytes();
    h.as_old_mut().name[..bytes.len()].copy_from_slice(bytes);
    h.set_entry_type(kind);
    h.set_mode(0o644);
    if let Some(l) = link {
        let lb = l.as_bytes();
        h.as_old_mut().linkname[..lb.len()].copy_from_slice(lb);
    }
    let data: &[u8] = if link.is_some() { b"" } else { b"evil" };
    h.set_size(data.len() as u64);
    h.set_cksum();
    b.append(&h, data).unwrap();
    b.into_inner().unwrap().finish().unwrap()
}

#[test]
fn malicious_archives_are_refused() {
    let dir = temp("evil-archives");
    let dest = dir.join("out");
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("slip.tar.gz", tar_gz_raw("../evil.txt", tar::EntryType::Regular, None)),
        ("abs.tar.gz", tar_gz_raw("/tmp/dbl-evil-abs.txt", tar::EntryType::Regular, None)),
        ("link.tar.gz", tar_gz_raw("jdk/bin/x", tar::EntryType::Symlink, Some("../../../../etc/passwd"))),
        ("hard.tar.gz", tar_gz_raw("jdk/x", tar::EntryType::Link, Some("/etc/passwd"))),
        // `../x` from `a/b` would stay inside for a symlink, but a hard link counts from the root.
        ("hard-rel.tar.gz", tar_gz_raw("a/b", tar::EntryType::Link, Some("../x"))),
        ("slip.zip", zip_file(&[("../evil.txt", b"evil", 0o644)])),
    ];
    for (name, bytes) in cases {
        let a = dir.join(name);
        std::fs::write(&a, bytes).unwrap();
        let r = dbl_java::archive::unpack(&a, &dest);
        assert!(matches!(r, Err(JavaError::Unsafe(_))), "{name} must be refused as unsafe: {r:?}");
        assert!(!dir.join("evil.txt").exists(), "{name} wrote outside");
    }
    assert!(!Path::new("/tmp/dbl-evil-abs.txt").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn java_16_falls_back_to_17_where_16_is_missing() {
    let _g = SERIAL.lock().await;
    let server = MockServer::start().await;
    // Apple Silicon: Mojang has no java-runtime-alpha there, Adoptium no 16 (mock: 404).
    mount_mojang(&server, "mac-os-arm64", "java-runtime-gamma", 17).await;
    let home = temp("j16");
    let m = JavaManager::for_tests(DataDirs::in_home(&home), &server.uri(), Os { name: "osx", arch: "arm64" }).unwrap();
    let rt = m.ensure(&req("java-runtime-alpha", 16), opts(), chan(), Cancel::default(), true).await.unwrap();
    assert_eq!((rt.major, rt.source), (17, RuntimeSource::Mojang { component: "java-runtime-gamma".into() }));

    // Offline later (server gone: connection refused), saved list present: 16 is missing and
    // Adoptium unreachable, 17 is installed → 17 without any network.
    drop(server);
    let again = m.ensure(&req("java-runtime-alpha", 16), opts(), chan(), Cancel::default(), true).await.unwrap();
    assert_eq!(again.major, 17);
    std::fs::remove_dir_all(&home).unwrap();
}

#[tokio::test]
async fn offline_fallback_then_mojang_takes_over_then_offline_uses_installed() {
    let _g = SERIAL.lock().await;
    let server = MockServer::start().await;
    let home = temp("takeover");
    let m = JavaManager::for_tests(DataDirs::in_home(&home), &server.uri(), linux()).unwrap();
    let r = req("java-runtime-delta", 21);

    // 1. Mojang's list is unreachable (404, no saved copy) → Adoptium.
    let archive = tar_gz(&[("jdk/bin/java", &fake_java(21), 0o755)]);
    mount_adoptium(&server, 21, "linux", "x64", "OpenJDK21U-jre.tar.gz", &archive, &sha256(&archive)).await;
    let rt = m.ensure(&r, opts(), chan(), Cancel::default(), true).await.unwrap();
    assert_eq!(rt.source, RuntimeSource::Adoptium);

    // 2. Mojang is back: "Install / Repair" switches to Mojang.
    mount_mojang(&server, "linux", "java-runtime-delta", 21).await;
    let rt = m.ensure(&r, opts(), chan(), Cancel::default(), true).await.unwrap();
    assert_eq!(rt.source, RuntimeSource::Mojang { component: "java-runtime-delta".into() });
    assert!(!home.join(".darkbot-launcher/java/adoptium/21-linux-x64").exists(), "old fallback removed");
    assert_eq!(m.installed().len(), 1);

    // 3. Offline and the saved list is gone: the installed Mojang runtime is used.
    server.reset().await;
    std::fs::remove_file(home.join(".darkbot-launcher/cache/java/all.json")).unwrap();
    let again = m.ensure(&r, opts(), chan(), Cancel::default(), true).await.unwrap();
    assert_eq!(again, rt);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn tar_link_chains_are_refused() {
    let dir = temp("tar-chain");
    // x → . then x/y → .. : y would really sit in the root and point above it.
    let chain =
        tar_gz_raw_many(&[("x", tar::EntryType::Symlink, Some(".")), ("x/y", tar::EntryType::Symlink, Some(".."))]);
    let a = dir.join("chain.tar.gz");
    std::fs::write(&a, chain).unwrap();
    let r = dbl_java::archive::unpack(&a, &dir.join("out"));
    assert!(matches!(r, Err(JavaError::Unsafe(_))), "{r:?}");

    // A link to a folder, then a file written through it.
    let through =
        tar_gz_raw_many(&[("l", tar::EntryType::Symlink, Some("lib")), ("l/evil", tar::EntryType::Regular, None)]);
    let a = dir.join("through.tar.gz");
    std::fs::write(&a, through).unwrap();
    let r = dbl_java::archive::unpack(&a, &dir.join("out2"));
    assert!(matches!(r, Err(JavaError::Unsafe(_))), "{r:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn tar_gz_raw_many(entries: &[(&str, tar::EntryType, Option<&str>)]) -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    for (name, kind, link) in entries {
        let mut h = tar::Header::new_old();
        h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        h.set_entry_type(*kind);
        h.set_mode(0o644);
        if let Some(l) = link {
            h.as_old_mut().linkname[..l.len()].copy_from_slice(l.as_bytes());
        }
        let data: &[u8] = if link.is_some() { b"" } else { b"evil" };
        h.set_size(data.len() as u64);
        h.set_cksum();
        b.append(&h, data).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}
