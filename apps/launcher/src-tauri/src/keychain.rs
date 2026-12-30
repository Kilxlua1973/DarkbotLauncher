//! Der Schlüsselbund, einmal geprüft und von allen Konten geteilt. Zwei Prüfungen zur gleichen Zeit
//! nähmen sich den Probeeintrag gegenseitig weg und meldeten fälschlich „kein Schlüsselbund“.

use std::sync::Arc;

use dbl_auth::store::AnyStore;
use dbl_auth::{AuthError, AuthResult};
use tokio::sync::OnceCell;

#[derive(Default)]
pub struct Keychain(OnceCell<Arc<AnyStore>>);

impl Keychain {
    /// Geprüft wird beim ersten Zugriff. Das kann auf einen Entsperr-Dialog warten, deshalb läuft es
    /// auf einem eigenen Thread und hält den Start der App nicht auf.
    pub async fn store(&self) -> AuthResult<Arc<AnyStore>> {
        let detect = || async {
            let probed = tokio::task::spawn_blocking(AnyStore::detect).await;
            let (store, _probe_error) = probed.map_err(|e| AuthError::KeychainUnavailable(e.to_string()))?;
            Ok(Arc::new(store))
        };
        self.0.get_or_try_init(detect).await.cloned()
    }
}
