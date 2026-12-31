//! Der Schlüsselbund, von allen Konten geteilt: Fehlt er beim ersten Zugriff, liegen Anmeldungen nur im
//! Arbeitsspeicher, bis jemand noch einmal nachsehen lässt (`TokenStore::recheck`).

use std::sync::Arc;

use dbl_auth::store::{AnyStore, ChunkedStore, KeyringRaw, TokenStore};
use dbl_auth::{AuthError, AuthResult};
use tokio::sync::OnceCell;

#[derive(Default)]
pub struct Keychain(OnceCell<Arc<AnyStore>>);

impl Keychain {
    /// Geprüft wird beim ersten Zugriff. Das kann auf einen Entsperr-Dialog warten, deshalb läuft es
    /// auf einem eigenen Thread und hält den Start der App nicht auf.
    pub async fn store(&self) -> AuthResult<Arc<AnyStore>> {
        self.open(ChunkedStore(KeyringRaw), KeyringRaw::probe).await
    }

    /// Wie [`Self::store`], aber mit einem anderen Schlüsselbund (Tests).
    pub(crate) async fn open(
        &self,
        keychain: impl TokenStore,
        probe: impl Fn() -> AuthResult<()> + Send + Sync + 'static,
    ) -> AuthResult<Arc<AnyStore>> {
        // Warum er fehlt, steht im Protokoll, bei jedem Versuch. Geheimnisse können nicht darin stehen:
        // Die Probe benutzt einen eigenen Eintrag, kein Token.
        let probe = move || probe().inspect_err(|e| log::warn!("{e}"));
        let detect = || async {
            let opened = tokio::task::spawn_blocking(move || AnyStore::open(keychain, probe)).await;
            opened.map(Arc::new).map_err(|e| AuthError::KeychainUnavailable(e.to_string()))
        };
        self.0.get_or_try_init(detect).await.cloned()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use dbl_auth::store::MemoryStore;

    use super::*;

    /// Sammelt, was ins Protokoll käme.
    struct Lines(Mutex<Vec<String>>);

    impl log::Log for Lines {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            self.0.lock().unwrap().push(record.args().to_string());
        }
        fn flush(&self) {}
    }

    static LINES: Lines = Lines(Mutex::new(Vec::new()));

    #[tokio::test]
    async fn why_the_keychain_is_missing_goes_into_the_log_every_time() {
        log::set_logger(&LINES).unwrap();
        log::set_max_level(log::LevelFilter::Warn);
        let count = || LINES.0.lock().unwrap().iter().filter(|l| l.contains("prompt dismissed")).count();
        let dismissed = || Err(AuthError::KeychainUnavailable("prompt dismissed".into()));
        let store = Keychain::default().open(MemoryStore::default(), dismissed).await.unwrap();
        assert_eq!(count(), 1);
        assert!(store.recheck().is_err());
        assert_eq!(count(), 2);
    }
}
