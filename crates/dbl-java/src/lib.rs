//! `dbl-java`: the right Java for every Minecraft version.
//!
//! - [`mojang`] – Mojang's own Java runtimes (first choice: official and matched to the game)
//! - [`adoptium`] – Eclipse Temurin from Adoptium where Mojang has nothing for this computer
//!   (e.g. Linux on ARM, Java 8 on Apple Silicon)
//! - [`probe`] – read version, vendor and architecture of any `java` binary
//! - [`detect`] – Java installations already on this computer
//! - [`manager`] – everything together: "make sure Java X is ready"

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod adoptium;
pub mod archive;
pub mod detect;
pub mod error;
pub mod manager;
pub mod mojang;
pub mod platform;
pub mod probe;

pub use error::{JavaError, JavaResult};
pub use manager::{JavaManager, JavaRequirement, JavaRuntime, RuntimeSource};
pub use probe::JavaInfo;
