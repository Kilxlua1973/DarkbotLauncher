//! Account list `accounts.json`: safe metadata only (UUID, name, skin, status), no tokens.
//!
//! Versioned: format 1 (first launcher builds) is migrated to format 2 on load, so an
//! update never signs anybody out. Migrated accounts keep their Minecraft UUID as internal
//! ID, which is exactly the key their keychain entries already use.

use std::fs;
use std::io::Write;
use std::path::Path;

use dbl_core::account::{normalize_uuid, Account, AccountStatus};
use serde::{Deserialize, Serialize};

use crate::{AuthError, AuthResult};

pub const ACCOUNTS_FORMAT: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountsFile {
    pub format: u32,
    /// Internal ID of the active account.
    #[serde(default)]
    pub active: Option<String>,
    pub accounts: Vec<Account>,
}

impl Default for AccountsFile {
    fn default() -> Self {
        Self { format: ACCOUNTS_FORMAT, active: None, accounts: Vec::new() }
    }
}

/// Format 1 (before internal IDs).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct V1File {
    #[serde(default)]
    accounts: Vec<V1Account>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct V1Account {
    mc_uuid: String,
    name: String,
    #[serde(default)]
    skin_url: Option<String>,
    #[serde(default)]
    token_expires_at: Option<i64>,
    #[serde(default)]
    last_used_at: Option<i64>,
    #[serde(default)]
    is_default: bool,
}

enum Read {
    Ok(AccountsFile),
    Corrupt(String),
}

fn migrate_v1(text: &str, now: i64) -> Result<AccountsFile, String> {
    let v1: V1File = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut file = AccountsFile::default();
    for a in v1.accounts {
        let Some(uuid) = normalize_uuid(&a.mc_uuid) else { continue };
        if a.is_default {
            file.active = Some(a.mc_uuid.clone());
        }
        file.accounts.push(Account {
            // Same as the old keychain key, so the stored tokens stay reachable.
            id: a.mc_uuid,
            mc_uuid: uuid,
            name: a.name,
            skin_url: a.skin_url,
            skin_model: Default::default(),
            cape_url: None,
            added_at: a.last_used_at.unwrap_or(now),
            last_used_at: a.last_used_at,
            last_verified_at: a.last_used_at,
            token_expires_at: a.token_expires_at,
            status: AccountStatus::Ready,
        });
    }
    if file.active.is_none() {
        file.active = file.accounts.first().map(|a| a.id.clone());
    }
    Ok(file)
}

impl AccountsFile {
    /// Reads the file. A missing file is an empty list.
    pub fn load(path: &Path, now: i64) -> AuthResult<Self> {
        match Self::read(path, now)? {
            Read::Ok(f) => Ok(f),
            Read::Corrupt(e) => Err(AuthError::Storage(e)),
        }
    }

    /// Like [`Self::load`], but a damaged file is kept as `accounts.json.damaged-<time>` and
    /// an empty list is used, instead of crashing. Tokens stay in the keychain; signing in
    /// again brings the account back. A file from a NEWER launcher is never touched.
    pub fn load_or_recover(path: &Path, now: i64) -> AuthResult<Self> {
        match Self::read(path, now)? {
            Read::Ok(f) => Ok(f),
            Read::Corrupt(_) => {
                let backup = path.with_extension(format!("json.damaged-{now}"));
                match fs::rename(path, &backup) {
                    // Already moved by a concurrent call: fine as well.
                    Ok(()) => Ok(Self::default()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
                    Err(e) => Err(AuthError::Storage(e.to_string())),
                }
            }
        }
    }

    fn read(path: &Path, now: i64) -> AuthResult<Read> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Read::Ok(Self::default())),
            Err(e) => return Err(AuthError::Storage(e.to_string())),
        };
        #[derive(Deserialize)]
        struct Head {
            format: u32,
        }
        let format = serde_json::from_str::<Head>(&text).ok().map(|h| h.format);
        Ok(match format {
            Some(f) if f > ACCOUNTS_FORMAT => {
                return Err(AuthError::Storage("neueres Format, bitte Launcher aktualisieren".into()))
            }
            Some(1) => match migrate_v1(&text, now) {
                Ok(f) => Read::Ok(f),
                Err(e) => Read::Corrupt(e),
            },
            _ => match serde_json::from_str::<Self>(&text) {
                Ok(f) => Read::Ok(f),
                Err(e) => Read::Corrupt(e.to_string()),
            },
        })
    }

    /// Writes atomically: temporary file, flush to disk, rename. A crash while writing
    /// keeps the old file intact.
    pub fn save(&self, path: &Path) -> AuthResult<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| AuthError::Storage(e.to_string()))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| AuthError::Storage(e.to_string()))?;
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = path.with_extension(format!("json.{}-{n}.tmp", std::process::id()));
        let write = || -> std::io::Result<()> {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(json.as_bytes())?;
            f.sync_all()?;
            Ok(())
        };
        if let Err(e) = write() {
            let _ = fs::remove_file(&tmp);
            return Err(AuthError::Storage(e.to_string()));
        }
        fs::rename(&tmp, path).map_err(|e| AuthError::Storage(e.to_string()))
    }

    pub fn get(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    pub fn by_uuid(&self, mc_uuid: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.mc_uuid == mc_uuid)
    }

    pub fn active_account(&self) -> Option<&Account> {
        self.active.as_deref().and_then(|id| self.get(id))
    }

    /// Adds or updates an account, recognised by its UUID (never by name). Returns the
    /// internal ID (a known UUID keeps its ID, so keychain entries and instance
    /// assignments stay valid).
    pub fn upsert(&mut self, mut account: Account) -> String {
        if let Some(existing) = self.accounts.iter_mut().find(|a| a.mc_uuid == account.mc_uuid) {
            account.id = existing.id.clone();
            account.added_at = existing.added_at;
            *existing = account;
            existing.id.clone()
        } else {
            let id = account.id.clone();
            self.accounts.push(account);
            id
        }
    }

    /// Removes an account. If it was active, the first remaining one becomes active.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.accounts.len();
        self.accounts.retain(|a| a.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.accounts.first().map(|a| a.id.clone());
        }
        self.accounts.len() != before
    }

    pub fn set_active(&mut self, id: &str) -> AuthResult<()> {
        if self.get(id).is_none() {
            return Err(AuthError::AccountNotFound);
        }
        self.active = Some(id.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(id: &str, uuid_seed: char, name: &str) -> Account {
        Account {
            id: id.into(),
            mc_uuid: std::iter::repeat_n(uuid_seed, 32).collect(),
            name: name.into(),
            skin_url: None,
            skin_model: Default::default(),
            cape_url: None,
            added_at: 1,
            last_used_at: None,
            last_verified_at: None,
            token_expires_at: None,
            status: AccountStatus::Ready,
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dbl-accounts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn same_uuid_updates_instead_of_duplicating() {
        let mut f = AccountsFile::default();
        assert_eq!(f.upsert(acc("id-1", 'a', "Alex")), "id-1");
        // new login with the same UUID but another (random) ID and a new name
        let mut again = acc("id-NEW", 'a', "AlexNeu");
        again.added_at = 99;
        assert_eq!(f.upsert(again), "id-1");
        assert_eq!(f.accounts.len(), 1);
        assert_eq!(f.accounts[0].name, "AlexNeu");
        assert_eq!(f.accounts[0].added_at, 1, "added_at bleibt");
    }

    #[test]
    fn active_account_and_removal() {
        let mut f = AccountsFile::default();
        f.upsert(acc("a", 'a', "A"));
        f.upsert(acc("b", 'b', "B"));
        f.set_active("b").unwrap();
        assert_eq!(f.active_account().unwrap().id, "b");
        assert!(f.set_active("zzz").is_err());
        assert!(f.remove("b"));
        assert_eq!(f.active_account().unwrap().id, "a");
        assert!(f.remove("a"));
        assert!(f.active_account().is_none());
    }

    #[test]
    fn save_load_and_no_tokens_in_file() {
        let dir = temp("save");
        let path = dir.join("accounts.json");
        assert_eq!(AccountsFile::load(&path, 0).unwrap(), AccountsFile::default());
        let mut f = AccountsFile::default();
        f.upsert(acc("a", 'a', "A"));
        f.save(&path).unwrap();
        assert_eq!(AccountsFile::load(&path, 0).unwrap(), f);
        let text = fs::read_to_string(&path).unwrap().to_lowercase();
        assert!(!text.contains("refresh") && !text.contains("accesstoken"));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "keine Hilfsdateien übrig");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn migrates_format_1_without_signing_anybody_out() {
        let dir = temp("migrate");
        let path = dir.join("accounts.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            &path,
            r#"{"format":1,"accounts":[
                {"mcUuid":"069a79f444e94726a5befca90e38aaf5","name":"Alt","skinUrl":null,"tokenExpiresAt":5,"lastUsedAt":4,"isDefault":false},
                {"mcUuid":"169a79f444e94726a5befca90e38aaf5","name":"Std","skinUrl":null,"tokenExpiresAt":null,"lastUsedAt":null,"isDefault":true}]}"#,
        )
        .unwrap();
        let f = AccountsFile::load(&path, 100).unwrap();
        assert_eq!(f.format, 2);
        assert_eq!(f.accounts.len(), 2);
        assert_eq!(f.accounts[0].id, "069a79f444e94726a5befca90e38aaf5", "ID = alter Keychain-Schlüssel");
        assert_eq!(f.active_account().unwrap().name, "Std");
        assert_eq!(f.accounts[0].token_expires_at, Some(5));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn damaged_file_is_kept_aside_newer_format_never_touched() {
        let dir = temp("recover");
        let path = dir.join("accounts.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "{kaputt").unwrap();
        assert!(AccountsFile::load(&path, 0).is_err());
        assert_eq!(AccountsFile::load_or_recover(&path, 42).unwrap(), AccountsFile::default());
        assert_eq!(fs::read_to_string(dir.join("accounts.json.damaged-42")).unwrap(), "{kaputt");
        fs::write(&path, r#"{"format":99,"accounts":[]}"#).unwrap();
        assert!(AccountsFile::load_or_recover(&path, 43).is_err());
        assert!(path.exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
