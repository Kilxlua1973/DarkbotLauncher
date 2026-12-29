//! `dbl-core`: die gemeinsame Grundlage aller Launcher-Module.
//!
//! Hier liegen nur Typen und reine Logik ohne Netzwerk, Dateisystem-Schreibzugriffe oder Tauri.
//! Dadurch ist alles mit `cargo test` prüfbar und kann von jedem anderen Baustein
//! (auth, download, launch, …) und später auch vom Backend genutzt werden.

// In Tests sind unwrap/expect/panic erlaubt, im Produktivcode verbietet sie die Workspace-Lint.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod account;
pub mod brand;
pub mod error;
pub mod instance;
pub mod paths;
pub mod role;
pub mod settings;
pub mod theme;

pub use error::{CoreError, CoreResult};
