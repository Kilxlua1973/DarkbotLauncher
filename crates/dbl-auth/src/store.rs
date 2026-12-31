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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use dbl_core::account::{keychain_entry, TokenKind};

use crate::{AuthError, AuthResult, Secret};

/// Where tokens live. Never in a file.
pub trait TokenStore: Send + Sync + 'static {
    fn save(&self, account_id: &str, kind: TokenKind, token: &Secret) -> AuthResult<()>;
    fn load(&self, account_id: &str, kind: TokenKind) -> AuthResult<Option<Secret>>;
    /// Delete; a missing entry is not an error.
    fn delete(&self, account_id: &str, kind: TokenKind) -> AuthResult<()>;
    /// Memory-only fallback because the real keychain is unavailable? Then a missing token
    /// does NOT mean "signed out" (it may well be in the keychain). Ask before loading: the
    /// keychain can come back at any moment.
    fn volatile_fallback(&self) -> bool {
        false
    }
    /// Looks for the keychain again (blocking, can wait for an unlock dialog). What was only in
    /// memory moves there. The error says why the keychain is still unavailable.
    fn recheck(&self) -> AuthResult<()> {
        Ok(())
    }
}

/// Ein Speicher für mehrere Dienste (Minecraft-Konten und DarkBot-Konto): Der Schlüsselbund wird für
/// alle zusammen geprüft und fragt nicht für jeden einzeln nach der Freigabe.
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
    fn recheck(&self) -> AuthResult<()> {
        (**self).recheck()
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

fn lock<T>(m: &Mutex<T>) -> AuthResult<MutexGuard<'_, T>> {
    m.lock().map_err(|_| AuthError::KeychainUnavailable("Speicher gesperrt".into()))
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
    fn map(&self) -> AuthResult<MutexGuard<'_, HashMap<String, String>>> {
        lock(&self.inner)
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
        let service = dbl_core::brand::APP_ID;
        #[cfg(any(windows, target_os = "macos"))]
        let entry = keyring::Entry::new(service, user);
        #[cfg(not(any(windows, target_os = "macos")))]
        let entry = keyring_core::Entry::new(service, user).map(|inner| keyring::Entry { inner });
        entry.map_err(|e| AuthError::KeychainUnavailable(e.to_string()))
    }

    /// Linux: `keyring` connects to the Secret Service only once and remembers a failure until the
    /// program ends. That service may have started, or restarted, since: connect anew.
    #[cfg(not(any(windows, target_os = "macos")))]
    fn connect() -> AuthResult<()> {
        let store = zbus_secret_service_keyring_store::Store::new();
        keyring_core::set_default_store(store.map_err(|e| AuthError::KeychainUnavailable(e.to_string()))?);
        Ok(())
    }

    /// Is a working keychain available? Writes, reads and deletes a probe entry, so a
    /// locked or missing Secret Service is detected before any login.
    pub fn probe() -> AuthResult<()> {
        #[cfg(not(any(windows, target_os = "macos")))]
        Self::connect()?;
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

/// Keychain if available, otherwise memory ("signed in until the launcher closes"). A keychain
/// that was only locked can come back later, see [`TokenStore::recheck`]; from then on it stays.
pub struct AnyStore {
    keychain: Box<dyn TokenStore>,
    /// Does the keychain work? Blocking, can wait for an unlock dialog.
    probe: Box<dyn Fn() -> AuthResult<()> + Send + Sync>,
    found: AtomicBool,
    memory: Mutex<Memory>,
    probing: Mutex<()>,
}

#[derive(Default)]
struct Memory {
    store: MemoryStore,
    /// Saved or deleted only here so far; the keychain does not know about it.
    changed: Vec<(String, TokenKind)>,
}

impl AnyStore {
    /// Probes the keychain (blocking call, run it off the async threads).
    pub fn open(keychain: impl TokenStore, probe: impl Fn() -> AuthResult<()> + Send + Sync + 'static) -> Self {
        let store = Self {
            keychain: Box::new(keychain),
            probe: Box::new(probe),
            found: AtomicBool::new(false),
            memory: Mutex::default(),
            probing: Mutex::default(),
        };
        let _ = store.recheck(); // without a keychain: memory
        store
    }

    /// Are tokens kept across restarts?
    pub fn persistent(&self) -> bool {
        self.found.load(Ordering::SeqCst)
    }

    /// Runs `f` where the tokens are right now. `changes`: the entry it saves or deletes.
    fn on<T>(
        &self,
        changes: Option<(&str, TokenKind)>,
        f: impl FnOnce(&dyn TokenStore) -> AuthResult<T>,
    ) -> AuthResult<T> {
        if !self.persistent() {
            let mut memory = lock(&self.memory)?;
            // Everything may have moved while this waited for the lock.
            if !self.persistent() {
                let entry = changes.map(|(id, kind)| (id.to_string(), kind));
                if let Some(entry) = entry.filter(|e| !memory.changed.contains(e)) {
                    memory.changed.push(entry);
                }
                return f(&memory.store);
            }
        }
        f(&*self.keychain)
    }
}

impl TokenStore for AnyStore {
    fn save(&self, account_id: &str, kind: TokenKind, token: &Secret) -> AuthResult<()> {
        self.on(Some((account_id, kind)), |s| s.save(account_id, kind, token))
    }
    fn load(&self, account_id: &str, kind: TokenKind) -> AuthResult<Option<Secret>> {
        self.on(None, |s| s.load(account_id, kind))
    }
    fn delete(&self, account_id: &str, kind: TokenKind) -> AuthResult<()> {
        self.on(Some((account_id, kind)), |s| s.delete(account_id, kind))
    }
    fn volatile_fallback(&self) -> bool {
        !self.persistent()
    }
    fn recheck(&self) -> AuthResult<()> {
        // One at a time: two probes would take away each other's entry.
        let _one = lock(&self.probing)?;
        (self.probe)()?;
        let mut memory = lock(&self.memory)?;
        for (id, kind) in &memory.changed {
            match memory.store.load(id, *kind)? {
                Some(token) => self.keychain.save(id, *kind, &token)?,
                None => self.keychain.delete(id, *kind)?,
            }
        }
        // Only now: if something went wrong above, everything is still in memory.
        self.found.store(true, Ordering::SeqCst);
        *memory = Memory::default();
        Ok(())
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

    /// A keychain that can be locked and unlocked, and the store that uses it.
    fn locked() -> (Arc<MemoryStore>, Arc<AtomicBool>, AnyStore) {
        let (keychain, open) = (Arc::new(MemoryStore::default()), Arc::new(AtomicBool::new(false)));
        let unlocked = open.clone();
        let locked = || AuthError::KeychainUnavailable("gesperrt".into());
        let probe = move || unlocked.load(Ordering::SeqCst).then_some(()).ok_or_else(locked);
        let store = AnyStore::open(keychain.clone(), probe);
        (keychain, open, store)
    }

    const KIND: TokenKind = TokenKind::MicrosoftRefresh;

    fn secret(s: &str) -> Secret {
        Secret::new(s)
    }

    #[test]
    fn a_keychain_that_comes_back_takes_over_and_loses_nothing() {
        let (keychain, open, store) = locked();
        for id in ["untouched", "renewed", "removed"] {
            keychain.save(id, KIND, &secret("old")).unwrap();
        }
        // Still locked: only the memory counts, and it does not know the old entries.
        assert!(!store.persistent() && store.volatile_fallback());
        assert_eq!(store.load("untouched", KIND).unwrap(), None);
        store.save("renewed", KIND, &secret("new")).unwrap();
        store.save("added", KIND, &secret(&long(2500, 0))).unwrap();
        store.save("removed", KIND, &secret("new")).unwrap();
        store.delete("removed", KIND).unwrap();
        assert_eq!(store.recheck().unwrap_err(), AuthError::KeychainUnavailable("gesperrt".into()));
        assert_eq!(store.load("renewed", KIND).unwrap(), Some(secret("new")));

        open.store(true, Ordering::SeqCst);
        store.recheck().unwrap();
        assert!(store.persistent() && !store.volatile_fallback());
        let expected = [
            ("untouched", Some(secret("old"))),
            ("renewed", Some(secret("new"))),
            ("added", Some(secret(&long(2500, 0)))),
            ("removed", None),
        ];
        for (id, token) in expected {
            assert_eq!(store.load(id, KIND).unwrap(), token, "{id}");
            assert_eq!(keychain.load(id, KIND).unwrap(), token, "{id}, after a restart");
        }
        // From now on everything goes straight there, also when it is locked again later.
        store.save("added", KIND, &secret("later")).unwrap();
        open.store(false, Ordering::SeqCst);
        assert!(store.recheck().is_err() && store.persistent());
        assert_eq!(keychain.load("added", KIND).unwrap(), Some(secret("later")));
        assert_eq!(store.load("added", KIND).unwrap(), Some(secret("later")));
    }

    #[test]
    fn a_move_that_fails_halfway_leaves_everything_in_memory() {
        let (keychain, open, store) = locked();
        keychain.save("b", KIND, &secret("old")).unwrap();
        store.save("a", KIND, &secret("a1")).unwrap();
        store.save("b", KIND, &secret("b1")).unwrap();
        open.store(true, Ordering::SeqCst);
        *keychain.0.fail_after_sets.lock().unwrap() = Some(1);
        assert!(store.recheck().is_err());
        assert!(!store.persistent());
        for (id, token) in [("a", "a1"), ("b", "b1")] {
            assert_eq!(store.load(id, KIND).unwrap(), Some(secret(token)));
        }
        // The next try brings the rest, with what changed in the meantime.
        store.save("a", KIND, &secret("a2")).unwrap();
        *keychain.0.fail_after_sets.lock().unwrap() = None;
        store.recheck().unwrap();
        for (id, token) in [("a", "a2"), ("b", "b1")] {
            assert_eq!(keychain.load(id, KIND).unwrap(), Some(secret(token)));
        }
    }

    #[test]
    fn a_shared_store_behaves_like_the_store_itself() {
        let (_, open, store) = locked();
        let shared = Arc::new(store);
        let (a, b) = (shared.clone(), shared);
        TokenStore::save(&a, "id", TokenKind::DarkbotRefresh, &Secret::new("dbe")).unwrap();
        assert_eq!(TokenStore::load(&b, "id", TokenKind::DarkbotRefresh).unwrap(), Some(Secret::new("dbe")));
        // Auch „der Schlüsselbund fehlt gerade“ muss durchkommen, sonst gälte man als abgemeldet.
        assert!(TokenStore::volatile_fallback(&a));
        // Und auch „noch einmal nachsehen“, sonst täte „Erneut versuchen“ nichts.
        open.store(true, Ordering::SeqCst);
        TokenStore::recheck(&a).unwrap();
        assert!(!TokenStore::volatile_fallback(&b));
        TokenStore::delete(&a, "id", TokenKind::DarkbotRefresh).unwrap();
        assert_eq!(TokenStore::load(&b, "id", TokenKind::DarkbotRefresh).unwrap(), None);
    }
}
