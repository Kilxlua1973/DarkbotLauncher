//! `dbl-darkbot`: das DarkBot-Konto im Launcher.
//!
//! Der Launcher ist nur ein weiteres Gerät des vorhandenen DarkBot-Kontos. Er spricht mit derselben
//! API wie die DarkBot-App; ein eigenes Backend oder eine eigene Datenbank gibt es nicht.
//!
//! ```text
//! Browser + Prüfzahl ─┐
//!                     ├→ zweiter Schritt (falls nötig) → „Bist du das?“ → speichern
//! Code aus \login ────┘
//! ```
//!
//! Das Erneuerungstoken liegt nur im Schlüsselbund, das Zugriffstoken nur im Arbeitsspeicher, in
//! `darkbot.json` stehen Name und Kennungen. Rechte vergibt allein der Server. Mehr in `docs/KONTO.md`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod api;
pub mod config;
pub mod error;
pub mod file;
pub mod login;
pub mod service;
pub mod view;

pub use api::{DarkbotClient, SecondWay};
pub use error::{DarkbotError, DarkbotResult, EndReason, Problem};
pub use login::{CodeResent, LoginStep, LoginUpdate};
pub use service::{AccountState, DarkbotService, DeviceEnded, LoggedOut, Overview, Part};
