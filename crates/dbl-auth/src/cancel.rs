//! Cancel switch for a login attempt. Waiting network calls end immediately.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tokio::sync::Notify;

use crate::{AuthError, AuthResult};

#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<(AtomicBool, Notify)>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0 .0.store(true, Ordering::SeqCst);
        self.0 .1.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.0 .0.load(Ordering::SeqCst)
    }

    /// Completes as soon as the token is cancelled.
    pub async fn cancelled(&self) {
        loop {
            let notified = self.0 .1.notified();
            tokio::pin!(notified);
            // Register first, then check: no cancel can slip between check and wait.
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }

    /// Error out early if already cancelled (checked between login steps).
    pub fn check(&self) -> AuthResult<()> {
        if self.is_cancelled() {
            Err(AuthError::LoginCancelled)
        } else {
            Ok(())
        }
    }

    /// Run `fut`, but stop with [`AuthError::LoginCancelled`] as soon as the token is cancelled.
    pub async fn guard<T>(&self, fut: impl Future<Output = AuthResult<T>>) -> AuthResult<T> {
        tokio::select! {
            biased;
            () = self.cancelled() => Err(AuthError::LoginCancelled),
            r = fut => r,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn cancel_wakes_a_waiting_call() {
        let c = CancelToken::new();
        let c2 = c.clone();
        let waiting = tokio::spawn(async move {
            c2.guard(async {
                tokio::time::sleep(Duration::from_secs(30)).await;
                Ok(())
            })
            .await
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        c.cancel();
        assert_eq!(waiting.await.unwrap(), Err(AuthError::LoginCancelled));
        assert!(c.check().is_err());
    }
}
