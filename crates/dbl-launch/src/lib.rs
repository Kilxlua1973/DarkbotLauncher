//! `dbl-launch`: starting Minecraft.
//!
//! - [`args`] – the launch command from Mojang's version file (modern `arguments` and old
//!   `minecraftArguments`), classpath, placeholders in one pass
//! - [`prepare`] – checks that everything is installed, unpacks natives, old asset layouts
//! - [`process`] – runs the game (no shell), live log with masked tokens, log file
//! - [`crash`] – finds the likely cause of a crash and a fix ("zu wenig RAM", "falsches Java" …)
//! - [`link`] – the line to our menu in the running game: switching the account
//! - [`mclogs`] – uploads a log to mclo.gs, only when the user clicks it

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod args;
pub mod crash;
pub mod error;
pub mod link;
pub mod mclogs;
pub mod natives;
pub mod prepare;
pub mod process;

pub use args::{LaunchCommand, LaunchInput, QuickPlay};
pub use crash::Finding;
pub use error::{LaunchError, LaunchResult};
pub use process::{GameExit, LogLine, Stream};
