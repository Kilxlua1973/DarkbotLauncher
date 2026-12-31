//! `darkbot.json` neben der Kontoliste: Name und Kennungen, nie Tokens.

use std::fs;
use std::path::Path;

use dbl_auth::{files, AuthError, AuthResult};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::EndReason;

pub const DARKBOT_FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DarkbotFile {
    pub format: u32,
    /// Gerätekennung: einmal gewürfelt, bleibt auch nach dem Abmelden. Daran erkennt DarkBot, dass
    /// sich ein bekanntes Gerät wieder anmeldet. Allein öffnet sie nichts.
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub account: Option<SavedAccount>,
    /// Warum zuletzt abgemeldet wurde, wenn es nicht der Nutzer selbst war.
    #[serde(default)]
    pub signed_out: Option<SignedOut>,
}

/// Das angemeldete Konto. Die Rolle steht hier bewusst nicht: Sie gilt nur frisch vom Server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAccount {
    /// Interne ID dieses Launchers (Teil des Schlüssels im Schlüsselbund), je Anmeldung neu.
    pub id: String,
    pub name: String,
    pub username: String,
    #[serde(default)]
    pub darkbot_id: Option<String>,
    pub signed_in_at: i64,
    /// Liegt das Token im Schlüsselbund? Sonst galt die Anmeldung nur bis zum Schließen.
    pub in_keychain: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedOut {
    pub reason: EndReason,
    pub at: i64,
}

impl Default for DarkbotFile {
    fn default() -> Self {
        Self { format: DARKBOT_FORMAT, device_id: None, account: None, signed_out: None }
    }
}

impl DarkbotFile {
    /// Liest die Datei; keine Datei heißt „nicht angemeldet“. Eine beschädigte wird beiseitegelegt
    /// (dann meldet man sich neu an), eine von einem neueren Launcher nie angefasst.
    pub fn load_or_recover(path: &Path, now: i64) -> AuthResult<Self> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => String::new(),
            Err(e) => return Err(AuthError::Storage(e.to_string())),
        };
        #[derive(Deserialize)]
        struct Head {
            format: u32,
        }
        if serde_json::from_str::<Head>(&text).is_ok_and(|h| h.format > DARKBOT_FORMAT) {
            return Err(AuthError::Storage("neueres Format, bitte Launcher aktualisieren".into()));
        }
        match serde_json::from_str(&text) {
            Ok(f) => Ok(f),
            Err(_) => {
                files::set_aside(path, now)?;
                Ok(Self::default())
            }
        }
    }

    pub fn save(&self, path: &Path) -> AuthResult<()> {
        let json = serde_json::to_string_pretty(self).map_err(|e| AuthError::Storage(e.to_string()))?;
        files::write_atomic(path, &json)
    }

    /// Die Gerätekennung, beim ersten Mal (oder wenn sie unbrauchbar ist) neu gewürfelt.
    pub fn device_id(&mut self) -> String {
        let known = self.device_id.as_deref().and_then(|s| Uuid::parse_str(s).ok());
        let id = known.unwrap_or_else(Uuid::new_v4).to_string();
        self.device_id = Some(id.clone());
        id
    }

    pub fn is_account(&self, id: &str) -> bool {
        self.account.as_ref().is_some_and(|a| a.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dbl-darkbot-file-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_device_keeps_its_identity() {
        let dir = temp("device");
        let path = dir.join("darkbot.json");
        let mut f = DarkbotFile::load_or_recover(&path, 0).unwrap();
        let id = f.device_id();
        assert_eq!(Uuid::parse_str(&id).unwrap().get_version_num(), 4);
        f.save(&path).unwrap();
        assert_eq!(DarkbotFile::load_or_recover(&path, 0).unwrap().device_id(), id);
        // Von Hand verdreht: lieber eine neue als eine, die der Server verwirft.
        f.device_id = Some("../x".into());
        assert_ne!(f.device_id(), "../x");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn damaged_files_are_kept_aside_newer_ones_untouched() {
        let dir = temp("recover");
        let path = dir.join("darkbot.json");
        fs::write(&path, "{kaputt").unwrap();
        assert_eq!(DarkbotFile::load_or_recover(&path, 42).unwrap(), DarkbotFile::default());
        assert_eq!(fs::read_to_string(dir.join("darkbot.json.damaged-42")).unwrap(), "{kaputt");
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(DarkbotFile::load_or_recover(&path, 43).unwrap(), DarkbotFile::default());
        assert!(dir.join("darkbot.json.damaged-43").exists());
        fs::write(&path, r#"{"format":99,"neu":true}"#).unwrap();
        assert!(DarkbotFile::load_or_recover(&path, 44).is_err());
        assert!(path.exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
