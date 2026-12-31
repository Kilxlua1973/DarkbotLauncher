//! `dbl-auth`: Microsoft sign-in for Minecraft: Java Edition.
//!
//! ```text
//! system browser → authorization code (PKCE) → Microsoft tokens → Xbox Live token
//! → XSTS token → Minecraft token → ownership + profile → save account
//! ```
//!
//! Tokens live only in the operating system keychain (or, without one, in memory until
//! the launcher closes). `accounts.json` holds safe metadata. No offline-name mode.
//! See `docs/auth.md` for the hand-over notes.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod accounts;
pub mod cancel;
pub mod config;
pub mod error;
pub mod files;
pub mod flow;
pub mod http;
pub mod launch;
pub mod loopback;
pub mod microsoft;
pub mod minecraft;
pub mod pkce;
pub mod secret;
pub mod service;
pub mod session;
pub mod store;
pub mod wardrobe;
pub mod xbox;

pub use cancel::CancelToken;
pub use config::Endpoints;
pub use error::{AuthError, AuthResult, XboxProblem};
pub use flow::{AuthClient, LoginResult, Step};
pub use secret::Secret;
pub use service::{AccountService, LoginEvent};
pub use session::{AccountSummary, Session};
