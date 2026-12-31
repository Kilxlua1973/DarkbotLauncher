//! `dbl-content`: what is in a profile, and where more of it comes from.
//!
//! - [`mods`]: mods, resource packs, shaders and data packs on the disk: what they are, what they
//!   need, switch on and off, add, remove
//! - [`worlds`] and [`shots`]: worlds and screenshots
//! - [`modrinth`]: search and versions from the official Modrinth server
//! - [`plan`]: which files an addition or update means, with everything it needs
//! - [`known`]: which project a file belongs to
//! - [`take`]: things from another profile
//! - [`pack`]: `.mrpack` modpacks
//!
//! Files from the internet are only ever loaded from the hosts in [`pack::HOSTS`], and never without
//! a checksum. Names from outside become paths only through [`names`].

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod known;
pub mod modrinth;
pub mod mods;
pub mod names;
mod nbt;
pub mod pack;
pub mod plan;
pub mod shots;
pub mod take;
pub mod worlds;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ContentError {
    #[error("Modrinth ist nicht erreichbar: {0}")]
    Network(String),
    #[error("Modrinth antwortet gerade nicht (Fehler {0}).")]
    Down(u16),
    #[error("Zu viele Anfragen in kurzer Zeit.")]
    Limited,
    #[error("Das gibt es bei Modrinth nicht (mehr).")]
    Unknown,
    #[error("Modrinth hat unerwartet geantwortet: {0}")]
    Response(String),
    #[error("Diese Datei gibt es nicht (mehr).")]
    NotFound,
    #[error("„{0}“ ist schon da.")]
    Exists(String),
    #[error("„{0}“ geht hier nicht.")]
    BadFile(String),
    #[error("Dieses Paket geht nicht: {0}.")]
    BadPack(String),
    #[error("„{0}“ gibt es für diese Minecraft-Version und diesen Loader nicht.")]
    NoVersion(String),
    #[error("Datei konnte nicht gelesen oder geschrieben werden: {0}")]
    Io(String),
    #[error("Eine Datei ist gerade in einem anderen Programm geöffnet.")]
    InUse,
}

impl ContentError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Network(_) => "network",
            Self::Down(_) | Self::Response(_) => "MODRINTH_DOWN",
            Self::Limited => "MODRINTH_LIMITED",
            Self::Unknown => "MODRINTH_UNKNOWN",
            Self::NotFound => "CONTENT_NOT_FOUND",
            Self::Exists(_) => "CONTENT_EXISTS",
            Self::BadFile(_) => "CONTENT_BAD_FILE",
            Self::BadPack(_) => "PACK_INVALID",
            Self::NoVersion(_) => "CONTENT_NO_VERSION",
            Self::Io(_) => "CONTENT_IO",
            Self::InUse => "INSTANCE_IN_USE",
        }
    }
}

impl From<std::io::Error> for ContentError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::NotFound => Self::NotFound,
            // 32 and 33: Windows, another program has the file open.
            _ if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) => Self::InUse,
            _ => Self::Io(e.to_string()),
        }
    }
}

pub type ContentResult<T> = Result<T, ContentError>;

/// Seconds since 1970 of a file's last change.
fn changed(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

/// Text from a file somebody else made: one line, without Minecraft's colour codes, not endless.
fn clean(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut code = false;
    for c in text.chars() {
        if std::mem::take(&mut code) {
            continue;
        }
        match c {
            '§' => code = true,
            c if c.is_whitespace() => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    let out = out.trim_end();
    if out.chars().count() <= max {
        return out.to_string();
    }
    out.chars().take(max.saturating_sub(1)).chain(['…']).collect()
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn foreign_text_is_one_plain_line() {
        assert_eq!(clean("  §cRot§r\n\tund   gut\u{7} ", 40), "Rot und gut");
        assert_eq!(clean("abcdef", 4), "abc…");
        assert_eq!(clean("§", 4), "");
    }
}
