//! Entwickler-Werkzeug: eine Version echt von Mojang installieren.
//! `cargo run -p dbl-download --example install -- <version> <zielordner>`

use std::path::PathBuf;
use std::time::Instant;

use dbl_core::paths::DataDirs;
use dbl_download::install::Installer;
use dbl_download::{Cancel, Downloader, Options, Progress};
use tokio::sync::watch;

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(version), Some(dir)) = (args.next(), args.next()) else {
        eprintln!("Aufruf: install <version> <zielordner>");
        std::process::exit(2);
    };
    let http = match Downloader::default_client(true) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let inst = Installer::new(http, DataDirs::in_home(&PathBuf::from(dir)));
    let (tx, mut rx) = watch::channel(Progress::default());
    let printer = tokio::spawn(async move {
        while rx.changed().await.is_ok() {
            let p = rx.borrow().clone();
            if p.done_files % 200 == 0 || p.done_files == p.total_files {
                println!(
                    "  {}/{} Dateien, {:.1}/{:.1} MB",
                    p.done_files,
                    p.total_files,
                    p.done_bytes as f64 / 1e6,
                    p.total_bytes as f64 / 1e6
                );
            }
        }
    });
    let start = Instant::now();
    match inst.install(&version, Options::default(), tx, Cancel::default()).await {
        Ok(s) => println!(
            "Fertig in {:.1} s: {} geladen, {} übersprungen, {:.1} MB, Java {:?}",
            start.elapsed().as_secs_f64(),
            s.downloaded,
            s.skipped,
            s.bytes as f64 / 1e6,
            s.java.map(|j| j.major_version)
        ),
        Err(e) => {
            eprintln!("Fehler: {e}");
            std::process::exit(1);
        }
    }
    let _ = printer.await;
}
