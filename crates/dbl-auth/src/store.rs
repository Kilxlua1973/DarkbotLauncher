//! Token storage. Production: the operating system keychain (Windows Credential Manager,
//! macOS Keychain, Linux Secret Service). Tests: memory.
//!
//! Long tokens are split into numbered parts: a Windows credential holds at most 2560 bytes
//! and the keychain library stores text as UTF-16 there, which leaves 1280 characters.
//!
//! Crash safety: every save writes its parts under a NEW generation number and only then
//! points the main entry at it; old parts are removed afterwards. An interrupted save
//! therefore leaves either the complete old value or the complete new one, never a mix.
//!
//! There is deliberately no file fallback: without a keychain, tokens live in memory only.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use dbl_core::account::{keychain_entry, TokenKind};

use crate::{AuthError, AuthResult, Secret};

/// Where tokens live. Never in a file.
pub trait TokenStore: Send + Sync + 'static {
    fn save(&self, account_id: &str, kind: TokenKind, token: &Secret) -> AuthResult<()>;
    fn load(&self, account_id: &str, kind: TokenKind) -> AuthResult<Option<Secret>>;
    /// Delete; a missing entry is not an error.
    fn delete(&self, account_id: &str, kind: TokenKind) -> AuthResult<()>;
    /// Memory-only fallback because the real keychain is unavailable? Then a missing token
    /// does NOT mean "signed out" (it may well be in the keychain).
    fn volatile_fallback(&self) -> bool {
        false
    }
}

/// Ein Speicher für mehrere Dienste (Minecraft-Konten und DarkBot-Konto): Der Schlüsselbund wird
/// nur einmal geprüft und fragt höchstens einmal nach der Freigabe.
impl<S: TokenStore> TokenStore for Arc<S> {
    fn save(&self, account_id: &str, kind: TokenKind, token: &Secret) -> AuthResult<()> {
        (**self).save(account_id, kind, token)
    }
    fn load(&self, account_id: &str, kind: TokenKind) -> AuthResult<Option<Secret>> {
        (**self).load(account_id, kind)
    }
    fn delete(&self, account_id: &str, kind: TokenKind) -> AuthResult<()> {
        (**self).delete(account_id, kind)
    }
    fn volatile_fallback(&self) -> bool {
        (**self).volatile_fallback()
    }
}

/// Simple key/value store for single entries (the keychain, or a test replacement).
pub trait RawSecretStore: Send + Sync + 'static {
    fn set(&self, user: &str, value: &str) -> AuthResult<()>;
    fn get(&self, user: &str) -> AuthResult<Option<String>>;
    fn del(&self, user: &str) -> AuthResult<()>;
}

/// At most this many characters per entry (safely below the Windows limit of 1280).
pub const CHUNK_CHARS: usize = 1000;
const MARKER: &str = "dbl-chunks:";
/// Upper bound so a damaged entry can never cause a huge loop (100 × 1000 characters).
const MAX_CHUNKS: usize = 100;

/// Splits long values into `<name>#<gen>:1`, `<name>#<gen>:2`, … The main entry `<name>`
/// then holds `dbl-chunks:<gen>:<count>`.
pub struct ChunkedStore<R: RawSecretStore>(pub R);

fn chunk_name(user: &str, generation: u64, i: usize) -> String {
    format!("{user}#{generation}:{i}")
}

/// Parses a main entry that points to parts: `(generation, count)`.
fn pointer(main: &str) -> Option<(u64, usize)> {
    let rest = main.strip_prefix(MARKER)?;
    let (g, n) = rest.split_once(':')?;
    let (g, n) = (g.parse().ok()?, n.parse().ok()?);
    (n > 0 && n <= MAX_CHUNKS).then_some((g, n))
}

impl<R: RawSecretStore> ChunkedStore<R> {
    fn delete_parts(&self, user: &str, generation: u64, count: usize) -> AuthResult<()> {
        for i in 1..=count {
            self.0.del(&chunk_name(user, generation, i))?;
        }
        Ok(())
    }
}

impl<R: RawSecretStore> TokenStore for ChunkedStore<R> {
    fn save(&self, account_id: &str, kind: TokenKind, token: &Secret) -> AuthResult<()> {
        let user = keychain_entry(account_id, kind).1;
        let old = self.0.get(&user)?.as_deref().and_then(pointer);
        let chars: Vec<char> = token.expose().chars().collect();
        if chars.len() <= CHUNK_CHARS {
            self.0.set(&user, token.expose())?;
        } else {
            let parts: Vec<String> = chars.chunks(CHUNK_CHARS).map(|c| c.iter().collect()).collect();
            if parts.len() > MAX_CHUNKS {
                return Err(AuthError::KeychainUnavailable("Token ist zu lang".into()));
            }
            let generation = old.map_or(1, |(g, _)| g.wrapping_add(1));
            // New parts first, then the pointer: the pointer never refers to missing parts.
            for (i, part) in parts.iter().enumerate() {
                self.0.set(&chunk_name(&user, generation, i + 1), part)?;
            }
            self.0.set(&user, &format!("{MARKER}{generation}:{}", parts.len()))?;
        }
        if let Some((g, n)) = old {
            // Clean-up failures are harmless: the main entry no longer points there.
            let _ = self.delete_parts(&user, g, n);
        }
        Ok(())
    }

    fn load(&self, account_id: &str, kind: TokenKind) -> AuthResult<Option<Secret>> {
        let user = keychain_entry(account_id, kind).1;
        let Some(main) = self.0.get(&user)? else { return Ok(None) };
        if !main.starts_with(MARKER) {
            return Ok(Some(Secret::new(main)));
        }
        let Some((g, n)) = pointer(&main) else { return Ok(None) };
        let mut out = String::new();
        for i in 1..=n {
            match self.0.get(&chunk_name(&user, g, i))? {
                Some(part) => out.push_str(&part),
                // A part is missing: rather sign in again than use a broken token.
                None => return Ok(None),
            }
        }
        Ok(Some(Secret::new(out)))
    }

    fn delete(&self, account_id: &str, kind: TokenKind) -> AuthResult<()> {
        let user = keychain_entry(account_id, kind).1;
        if let Some((g, n)) = self.0.get(&user)?.as_deref().and_then(pointer) {
            self.delete_parts(&user, g, n)?;
        }
        self.0.del(&user)
    }
}

/// Entries in memory (tests, and the "until the launcher closes" mode without keychain).
#[derive(Default)]
pub struct MemoryRaw {
    inner: Mutex<HashMap<String, String>>,
    /// Optional largest allowed length, to imitate the Windows limit.
    pub max_chars: Option<usize>,
    /// Optional: fail every `set` after this many successful ones (to imitate a crash).
    pub fail_after_sets: Mutex<Option<usize>>,
}

impl MemoryRaw {
    fn map(&self) -> AuthResult<std::sync::MutexGuard<'_, HashMap<String, String>>> {
        self.inner.lock().map_err(|_| AuthError::KeychainUnavailable("Speicher gesperrt".into()))
    }

    pub fn len(&self) -> usize {
        self.map().map(|m| m.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl RawSecretStore for MemoryRaw {
    fn set(&self, user: &str, value: &str) -> AuthResult<()> {
        if let Ok(mut f) = self.fail_after_sets.lock() {
            if let Some(n) = f.as_mut() {
                if *n == 0 {
                    return Err(AuthError::KeychainUnavailable("simulierter Absturz".into()));
                }
                *n -= 1;
            }
        }
        if self.max_chars.is_some_and(|m| value.chars().count() > m) {
            return Err(AuthError::KeychainUnavailable("zu lang".into()));
        }
        self.map()?.insert(user.to_string(), value.to_string());
        Ok(())
    }
    fn get(&self, user: &str) -> AuthResult<Option<String>> {
        Ok(self.map()?.get(user).cloned())
    }
    fn del(&self, user: &str) -> AuthResult<()> {
        self.map()?.remove(user);
        Ok(())
    }
}

/// Token store in memory.
pub type MemoryStore = ChunkedStore<MemoryRaw>;

impl Default for MemoryStore {
    fn default() -> Self {
        ChunkedStore(MemoryRaw::default())
    }
}

/// The real keychain.
#[cfg(feature = "keychain")]
pub struct KeyringRaw;

#[cfg(feature = "keychain")]
impl KeyringRaw {
    fn entry(user: &str) -> AuthResult<keyring::Entry> {
        keyring::Entry::new(dbl_core::brand::APP_ID, user).map_err(|e| AuthError::KeychainUnavailable(e.to_string()))
    }

    /// Is a working keychain available? Writes, reads and deletes a probe entry, so a
    /// locked or missing Secret Service is detected before any login.
    pub fn probe() -> AuthResult<()> {
        let e = Self::entry("probe")?;
        e.set_password("ok").map_err(|e| AuthError::KeychainUnavailable(e.to_string()))?;
        let back = e.get_password().map_err(|e| AuthError::KeychainUnavailable(e.to_string()))?;
        let _ = e.delete_credential();
        if back == "ok" {
            Ok(())
        } else {
            Err(AuthError::KeychainUnavailable("Schlüsselbund liefert falsche Werte".into()))
        }
    }
}

#[cfg(feature = "keychain")]
impl RawSecretStore for KeyringRaw {
    fn set(&self, user: &str, value: &str) -> AuthResult<()> {
        Self::entry(user)?.set_password(value).map_err(|e| AuthError::KeychainUnavailable(e.to_string()))
    }
    fn get(&self, user: &str) -> AuthResult<Option<String>> {
        match Self::entry(user)?.get_password() {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AuthError::KeychainUnavailable(e.to_string())),
        }
    }
    fn del(&self, user: &str) -> AuthResult<()> {
        match Self::entry(user)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AuthError::KeychainUnavailable(e.to_string())),
        }
    }
}

/// The keychain with splitting of long tokens.
#[cfg(feature = "keychain")]
pub type KeyringStore = ChunkedStore<KeyringRaw>;

/// Keychain if available, otherwise memory ("signed in until the launcher closes").
pub enum AnyStore {
    #[cfg(feature = "keychain")]
    Keychain(KeyringStore),
    Memory(MemoryStore),
}

impl AnyStore {
    /// Probes the keychain once (blocking call, run it off the async threads).
    #[cfg(feature = "keychain")]
    pub fn detect() -> (Self, Option<AuthError>) {
        match KeyringRaw::probe() {
            Ok(()) => (Self::Keychain(ChunkedStore(KeyringRaw)), None),
            Err(e) => (Self::Memory(MemoryStore::default()), Some(e)),
        }
    }

    /// Are tokens kept across restarts?
    pub fn persistent(&self) -> bool {
        !matches!(self, Self::Memory(_))
    }

    fn inner(&self) -> &dyn TokenStore {
        match self {
            #[cfg(feature = "keychain")]
            Self::Keychain(s) => s,
            Self::Memory(s) => s,
        }
    }
}

impl TokenStore for AnyStore {
    fn save(&self, account_id: &str, kind: TokenKind, token: &Secret) -> AuthResult<()> {
        self.inner().save(account_id, kind, token)
    }
    fn load(&self, account_id: &str, kind: TokenKind) -> AuthResult<Option<Secret>> {
        self.inner().load(account_id, kind)
    }
    fn delete(&self, account_id: &str, kind: TokenKind) -> AuthResult<()> {
        self.inner().delete(account_id, kind)
    }
    fn volatile_fallback(&self) -> bool {
        !self.persistent()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(n: usize, seed: u8) -> String {
        (0..n).map(|i| char::from(b'a' + ((i as u8).wrapping_add(seed) % 26))).collect()
    }

    #[test]
    fn short_tokens() {
        let s = MemoryStore::default();
        assert_eq!(s.load("a", TokenKind::MinecraftAccess).unwrap(), None);
        s.save("a", TokenKind::MinecraftAccess, &Secret::new("x")).unwrap();
        s.save("a", TokenKind::MicrosoftRefresh, &Secret::new("r")).unwrap();
        assert_eq!(s.load("a", TokenKind::MinecraftAccess).unwrap(), Some(Secret::new("x")));
        s.delete("a", TokenKind::MinecraftAccess).unwrap();
        s.delete("a", TokenKind::MinecraftAccess).unwrap();
        assert_eq!(s.load("a", TokenKind::MinecraftAccess).unwrap(), None);
        assert_eq!(s.load("a", TokenKind::MicrosoftRefresh).unwrap(), Some(Secret::new("r")));
    }

    #[test]
    fn a_5000_character_token_fits_the_windows_limit() {
        let s = ChunkedStore(MemoryRaw { max_chars: Some(1280), ..Default::default() });
        let t = long(5000, 0);
        s.save("a", TokenKind::MicrosoftRefresh, &Secret::new(t.clone())).unwrap();
        assert_eq!(s.0.len(), 6, "pointer + 5 parts");
        assert_eq!(s.load("a", TokenKind::MicrosoftRefresh).unwrap(), Some(Secret::new(t)));
        // replace with a short token: all parts disappear
        s.save("a", TokenKind::MicrosoftRefresh, &Secret::new("kurz")).unwrap();
        assert_eq!(s.0.len(), 1);
        // delete a long token: nothing left
        s.save("a", TokenKind::MicrosoftRefresh, &Secret::new(long(2500, 1))).unwrap();
        s.delete("a", TokenKind::MicrosoftRefresh).unwrap();
        assert!(s.0.is_empty());
    }

    #[test]
    fn an_interrupted_save_never_mixes_old_and_new_parts() {
        let s = MemoryStore::default();
        let old = long(5000, 3);
        s.save("a", TokenKind::MicrosoftRefresh, &Secret::new(old.clone())).unwrap();
        for crash_after in 0..6 {
            // "crash" after `crash_after` successful writes of the new value
            *s.0.fail_after_sets.lock().unwrap() = Some(crash_after);
            assert!(s.save("a", TokenKind::MicrosoftRefresh, &Secret::new(long(4800, 9))).is_err());
            *s.0.fail_after_sets.lock().unwrap() = None;
            assert_eq!(
                s.load("a", TokenKind::MicrosoftRefresh).unwrap(),
                Some(Secret::new(old.clone())),
                "crash nach {crash_after}"
            );
        }
        // and a complete save afterwards works and replaces it
        let new = long(4800, 9);
        s.save("a", TokenKind::MicrosoftRefresh, &Secret::new(new.clone())).unwrap();
        assert_eq!(s.load("a", TokenKind::MicrosoftRefresh).unwrap(), Some(Secret::new(new)));
    }

    #[test]
    fn missing_part_counts_as_signed_out() {
        let s = MemoryStore::default();
        s.save("a", TokenKind::MicrosoftRefresh, &Secret::new(long(2500, 0))).unwrap();
        let user = keychain_entry("a", TokenKind::MicrosoftRefresh).1;
        s.0.del(&chunk_name(&user, 1, 2)).unwrap();
        assert_eq!(s.load("a", TokenKind::MicrosoftRefresh).unwrap(), None);
    }

    #[test]
    fn memory_mode_is_not_persistent() {
        assert!(!AnyStore::Memory(MemoryStore::default()).persistent());
    }

    #[test]
    fn a_shared_store_behaves_like_the_store_itself() {
        let shared = Arc::new(AnyStore::Memory(MemoryStore::default()));
        let (a, b) = (shared.clone(), shared);
        TokenStore::save(&a, "id", TokenKind::DarkbotRefresh, &Secret::new("dbe")).unwrap();
        assert_eq!(TokenStore::load(&b, "id", TokenKind::DarkbotRefresh).unwrap(), Some(Secret::new("dbe")));
        // Auch „der Schlüsselbund fehlt gerade“ muss durchkommen, sonst gälte man als abgemeldet.
        assert!(TokenStore::volatile_fallback(&a));
        TokenStore::delete(&a, "id", TokenKind::DarkbotRefresh).unwrap();
        assert_eq!(TokenStore::load(&b, "id", TokenKind::DarkbotRefresh).unwrap(), None);
    }
}
