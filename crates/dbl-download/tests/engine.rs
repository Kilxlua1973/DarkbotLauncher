//! Download-Motor gegen einen lokalen Testserver: parallel, Prüfsumme, Fortsetzen,
//! Ersatzadresse, Abbrechen.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::time::Duration;

use dbl_download::hash::sha1_bytes;
use dbl_download::{Cancel, DownloadError, Downloader, Options, Progress, Task};
use tokio::sync::watch;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dbl-dl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fast() -> Options {
    Options { parallel: 4, speed_limit: None, retries: 2, retry_delay: Duration::from_millis(5) }
}

fn downloader() -> Downloader {
    Downloader::new(Downloader::default_client(false).unwrap())
}

fn data(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

#[tokio::test]
async fn laedt_parallel_und_prueft_jede_datei() {
    let s = MockServer::start().await;
    let dir = temp_dir("parallel");
    let mut tasks = Vec::new();
    for i in 0..6u8 {
        let body = data(10_000 + usize::from(i) * 100, i);
        Mock::given(path(format!("/f{i}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
            .mount(&s)
            .await;
        tasks.push(Task::new(
            format!("{}/f{i}", s.uri()),
            dir.join(format!("sub/f{i}.bin")),
            Some(sha1_bytes(&body)),
            Some(body.len() as u64),
        ));
    }
    let total: u64 = tasks.iter().filter_map(|t| t.size).sum();
    let (tx, rx) = watch::channel(Progress::default());
    let report = downloader().run(tasks, fast(), tx, Cancel::default()).await.unwrap();
    assert_eq!(report.downloaded, 6);
    assert_eq!(report.bytes, total);
    let p = rx.borrow().clone();
    assert_eq!((p.done_files, p.total_files, p.done_bytes, p.total_bytes), (6, 6, total, total));
    for i in 0..6 {
        assert!(dir.join(format!("sub/f{i}.bin")).is_file());
        assert!(!dir.join(format!("sub/f{i}.bin.part")).exists(), "keine Reste");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn vorhandene_richtige_dateien_werden_uebersprungen() {
    let s = MockServer::start().await;
    let dir = temp_dir("skip");
    let body = data(500, 7);
    std::fs::write(dir.join("ok.bin"), &body).unwrap();
    Mock::given(path("/ok"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
        .expect(0)
        .mount(&s)
        .await;
    let t = Task::new(format!("{}/ok", s.uri()), dir.join("ok.bin"), Some(sha1_bytes(&body)), Some(500));
    let (tx, _) = watch::channel(Progress::default());
    let r = downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap();
    assert_eq!((r.downloaded, r.skipped), (0, 1));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn kaputte_datei_wird_nie_uebernommen() {
    let s = MockServer::start().await;
    let dir = temp_dir("hash");
    // Server liefert immer etwas anderes als erwartet
    Mock::given(path("/x"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(data(100, 1)))
        .expect(3)
        .mount(&s)
        .await;
    let t = Task::new(format!("{}/x", s.uri()), dir.join("x.bin"), Some(sha1_bytes(&data(100, 2))), Some(100));
    let (tx, _) = watch::channel(Progress::default());
    let err = downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap_err();
    assert!(matches!(err, DownloadError::Failed { fehler: 1, gesamt: 1, .. }), "{err:?}");
    assert!(err.to_string().contains("beschädigt"));
    assert!(!dir.join("x.bin").exists() && !dir.join("x.bin.part").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn setzt_abgebrochenen_download_fort() {
    let s = MockServer::start().await;
    let dir = temp_dir("resume");
    let body = data(20_000, 3);
    // Die erste Hälfte liegt schon da (früherer, abgebrochener Download)
    std::fs::write(dir.join("big.bin.part"), &body[..8000]).unwrap();
    Mock::given(path("/big"))
        .and(header("range", "bytes=8000-"))
        .respond_with(
            ResponseTemplate::new(206)
                .insert_header("content-range", "bytes 8000-19999/20000")
                .set_body_bytes(body[8000..].to_vec()),
        )
        .expect(1)
        .mount(&s)
        .await;
    let t = Task::new(format!("{}/big", s.uri()), dir.join("big.bin"), Some(sha1_bytes(&body)), Some(20_000));
    let (tx, rx) = watch::channel(Progress::default());
    let r = downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap();
    assert_eq!(r.downloaded, 1);
    assert_eq!(std::fs::read(dir.join("big.bin")).unwrap(), body);
    assert_eq!(rx.borrow().done_bytes, 20_000);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn server_ohne_fortsetzen_liefert_trotzdem_richtig() {
    let s = MockServer::start().await;
    let dir = temp_dir("norange");
    let body = data(3000, 9);
    std::fs::write(dir.join("f.bin.part"), b"alter unsinn").unwrap();
    // Server ignoriert Range und schickt die ganze Datei (200)
    Mock::given(path("/f")).respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone())).mount(&s).await;
    let t = Task::new(format!("{}/f", s.uri()), dir.join("f.bin"), Some(sha1_bytes(&body)), Some(3000));
    let (tx, _) = watch::channel(Progress::default());
    downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap();
    assert_eq!(std::fs::read(dir.join("f.bin")).unwrap(), body);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn ersatzadresse_und_nicht_wiederholbare_fehler() {
    let s = MockServer::start().await;
    let dir = temp_dir("fallback");
    let body = data(1000, 4);
    Mock::given(path("/kaputt")).respond_with(ResponseTemplate::new(503)).mount(&s).await;
    Mock::given(path("/gut")).respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone())).mount(&s).await;
    let t = Task {
        urls: vec![format!("{}/kaputt", s.uri()), format!("{}/gut", s.uri())],
        dest: dir.join("f.bin"),
        sha1: Some(sha1_bytes(&body)),
        sha256: None,
        sha512: None,
        size: Some(1000),
    };
    let (tx, _) = watch::channel(Progress::default());
    downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap();
    assert!(dir.join("f.bin").is_file());

    // 404 ist endgültig: genau ein Versuch, kein Hämmern auf den Server
    Mock::given(path("/weg")).respond_with(ResponseTemplate::new(404)).expect(1).mount(&s).await;
    let t = Task::new(format!("{}/weg", s.uri()), dir.join("weg.bin"), None, None);
    let (tx, _) = watch::channel(Progress::default());
    let err = downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap_err();
    assert!(err.to_string().contains("HTTP 404"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn sha512_wird_geprueft() {
    let s = MockServer::start().await;
    let dir = temp_dir("sha512");
    Mock::given(path("/mod.jar"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"abc".to_vec()))
        .mount(&s)
        .await;
    let run = |sha512: String| {
        let t = Task::new(format!("{}/mod.jar", s.uri()), dir.join("mod.jar"), None, Some(3)).with_sha512(sha512);
        let (tx, _) = watch::channel(Progress::default());
        async move { downloader().run(vec![t], fast(), tx, Cancel::default()).await }
    };
    assert!(run("0".repeat(128)).await.is_err());
    assert!(!dir.join("mod.jar").exists(), "eine falsche Datei kommt nie ans Ziel");
    let good = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";
    assert_eq!(run(good.to_string()).await.unwrap().downloaded, 1);
    assert_eq!(run(good.to_string()).await.unwrap().skipped, 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn abbrechen() {
    let s = MockServer::start().await;
    let dir = temp_dir("cancel");
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(data(10, 0)))
        .expect(0)
        .mount(&s)
        .await;
    let cancel = Cancel::default();
    cancel.cancel();
    let t = Task::new(format!("{}/x", s.uri()), dir.join("x.bin"), None, None);
    let (tx, _) = watch::channel(Progress::default());
    assert!(matches!(downloader().run(vec![t], fast(), tx, cancel).await, Err(DownloadError::Cancelled)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn fertige_part_datei_wird_ohne_download_uebernommen() {
    let s = MockServer::start().await;
    let dir = temp_dir("fullpart");
    let body = data(4000, 5);
    std::fs::write(dir.join("f.bin.part"), &body).unwrap();
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
        .expect(0)
        .mount(&s)
        .await;
    let t = Task::new(format!("{}/f", s.uri()), dir.join("f.bin"), Some(sha1_bytes(&body)), Some(4000));
    let (tx, rx) = watch::channel(Progress::default());
    downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap();
    assert_eq!(std::fs::read(dir.join("f.bin")).unwrap(), body);
    assert_eq!(rx.borrow().done_bytes, 4000);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn unpassende_part_datei_wird_neu_geladen() {
    let s = MockServer::start().await;
    let dir = temp_dir("416");
    let body = data(3000, 6);
    std::fs::write(dir.join("f.bin.part"), data(1000, 99)).unwrap();
    // Server lehnt den Bereich ab (416) …
    Mock::given(path("/f"))
        .and(header("range", "bytes=1000-"))
        .respond_with(ResponseTemplate::new(416))
        .expect(1)
        .mount(&s)
        .await;
    // … beim nächsten Versuch kommt die ganze Datei ohne Range
    Mock::given(path("/f")).respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone())).mount(&s).await;
    let t = Task::new(format!("{}/f", s.uri()), dir.join("f.bin"), Some(sha1_bytes(&body)), Some(3000));
    let (tx, _) = watch::channel(Progress::default());
    downloader().run(vec![t], fast(), tx, Cancel::default()).await.unwrap();
    assert_eq!(std::fs::read(dir.join("f.bin")).unwrap(), body);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn abbrechen_wirkt_sofort_auch_bei_langsamer_antwort() {
    let s = MockServer::start().await;
    let dir = temp_dir("slow");
    Mock::given(path("/langsam"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(data(10, 1)).set_delay(Duration::from_secs(20)))
        .mount(&s)
        .await;
    let cancel = Cancel::default();
    let t = Task::new(format!("{}/langsam", s.uri()), dir.join("x.bin"), None, None);
    let (tx, _) = watch::channel(Progress::default());
    let c = cancel.clone();
    let started = std::time::Instant::now();
    let run = tokio::spawn(async move { downloader().run(vec![t], fast(), tx, c).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    cancel.cancel();
    let r = run.await.unwrap();
    assert!(matches!(r, Err(DownloadError::Cancelled)), "{r:?}");
    assert!(started.elapsed() < Duration::from_secs(5), "Abbruch dauerte {:?}", started.elapsed());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn ursache_eines_sammelfehlers_bleibt_erkennbar() {
    let s = MockServer::start().await;
    let dir = temp_dir("root");
    let t = Task::new("http://127.0.0.1:9/nichts".to_string(), dir.join("x.bin"), None, None);
    let (tx, _) = watch::channel(Progress::default());
    let opts = Options { retries: 0, ..fast() };
    let err = downloader().run(vec![t], opts, tx, Cancel::default()).await.unwrap_err();
    assert!(matches!(err.root(), DownloadError::Network { .. }), "{err:?}");
    drop(s);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn sha256_is_checked_too() {
    use sha2::{Digest, Sha256};
    let s = MockServer::start().await;
    let dir = temp_dir("sha256");
    let body = data(2000, 8);
    let good = dbl_download::hash::to_hex(&Sha256::digest(&body));
    Mock::given(path("/a")).respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone())).mount(&s).await;
    let ok = Task::new(format!("{}/a", s.uri()), dir.join("a.bin"), None, Some(2000)).with_sha256(good);
    let bad = Task::new(format!("{}/a", s.uri()), dir.join("b.bin"), None, Some(2000)).with_sha256("0".repeat(64));
    let (tx, _) = watch::channel(Progress::default());
    downloader().run(vec![ok], fast(), tx, Cancel::default()).await.unwrap();
    assert_eq!(std::fs::read(dir.join("a.bin")).unwrap(), body);
    let (tx, _) = watch::channel(Progress::default());
    assert!(downloader().run(vec![bad], fast(), tx, Cancel::default()).await.is_err());
    assert!(!dir.join("b.bin").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
