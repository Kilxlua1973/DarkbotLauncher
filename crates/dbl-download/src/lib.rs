//! `dbl-download`: alles, was der Launcher herunterlädt.
//!
//! - [`manifest`] – Liste aller Minecraft-Versionen von Mojang
//! - [`version`] – Versionsdatei (Client-JAR, Bibliotheken, Assets, Java-Version)
//! - [`rules`] – welche Bibliotheken auf diesem Betriebssystem gebraucht werden
//! - [`plan`] – aus einer Versionsdatei die Liste der Dateien machen
//! - [`engine`] – parallel laden, SHA1 prüfen, nach Abbruch fortsetzen, Geschwindigkeit begrenzen
//! - [`install`] – alles zusammen: „Version X installieren“
//!
//! Spieldateien kommen ausschließlich von offiziellen Mojang-Servern (geprüft in [`plan`]).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod assets;
pub mod engine;
pub mod error;
pub mod hash;
pub mod install;
pub mod manifest;
pub mod plan;
pub mod rules;
pub mod version;

pub use engine::{Cancel, Downloader, Options, Progress, Report, Task};
pub use error::{DownloadError, DownloadResult};
pub use rules::Os;
