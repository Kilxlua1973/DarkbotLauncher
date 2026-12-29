//! Opt-in checks against the REAL Microsoft service (no account, nothing is signed in):
//! `cargo test -p dbl-auth --test online -- --ignored`

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dbl_auth::{AuthClient, CancelToken};

/// Asks Microsoft for a device code with the real client ID. Succeeds only if the app
/// registration allows public client flows for personal accounts. The code is not used.
#[tokio::test]
#[ignore = "braucht Internet"]
async fn real_app_registration_accepts_device_codes() {
    let c = AuthClient::official().unwrap();
    match c.device_start(&CancelToken::new()).await {
        Ok(d) => {
            assert!(d.verification_uri.starts_with("https://"));
            println!("OK: Microsoft akzeptiert die App (Code-Login möglich), Adresse {}", d.verification_uri);
        }
        Err(e) => panic!("Microsoft lehnt ab: {} ({:?})", e.code(), e.detail()),
    }
}
