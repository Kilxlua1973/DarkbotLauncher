//! Von Hand gegen eine echte DarkBot-API in einer Testumgebung auf diesem Rechner (nie gegen die
//! öffentliche Adresse). Der Code kommt dort aus dem Bot-Befehl `\login`:
//!
//! ```text
//! DBL_TEST_API=http://127.0.0.1:PORT/api/app/v1 DBL_TEST_CODE=DARK-XXXX-XXXX \
//!   cargo test -p dbl-darkbot --test online -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use common::Service;
use dbl_auth::service::unix_now;
use dbl_auth::store::{MemoryStore, TokenStore};
use dbl_core::account::TokenKind;
use dbl_darkbot::file::DarkbotFile;
use dbl_darkbot::{DarkbotClient, DarkbotError, DarkbotService, LoginStep};

#[tokio::test]
#[ignore = "braucht eine echte DarkBot-API auf 127.0.0.1 (DBL_TEST_API, DBL_TEST_CODE)"]
async fn a_whole_visit_to_a_real_api() {
    let base = std::env::var("DBL_TEST_API").expect("DBL_TEST_API: Adresse der Test-API");
    let code = std::env::var("DBL_TEST_CODE").expect("DBL_TEST_CODE: Code aus \\login");
    let host = url::Url::parse(&base).unwrap().host_str().map(str::to_string);
    assert!(matches!(host.as_deref(), Some("127.0.0.1" | "localhost" | "[::1]")), "nur auf diesem Rechner");

    let dir = std::env::temp_dir().join(format!("dbl-darkbot-online-{}", std::process::id()));
    let path = dir.join("darkbot.json");
    let store = Arc::new(MemoryStore::default());
    // Die Uhr lässt sich vorstellen, damit das Zugriffstoken „abläuft“.
    let ahead = Arc::new(AtomicI64::new(0));
    let clock = ahead.clone();
    let service: Service = DarkbotService::with_clock(
        DarkbotClient::with_base(&base).unwrap(),
        store.clone(),
        path.clone(),
        Arc::new(|| {}),
        Arc::new(move || unix_now() + clock.load(Ordering::SeqCst)),
    );
    let saved = || {
        let account = DarkbotFile::load_or_recover(&path, 0).unwrap().account.unwrap();
        store.load(&account.id, TokenKind::DarkbotRefresh).unwrap().unwrap()
    };

    let login = service.login_code(&code, true).await.unwrap();
    let LoginStep::Confirm { profile, new_account } = &login.step else {
        panic!("Das Testkonto hat einen zweiten Schritt: {:?}", login.step)
    };
    println!("angemeldet als {} (@{}, {:?}, neu: {new_account})", profile.name, profile.username, profile.role);
    assert!(service.state().await.unwrap().account.is_none(), "vor dem Ja ist nichts gespeichert");
    service.login_confirm(&login.attempt_id).await.unwrap();
    assert_eq!(service.login_code(&code, true).await.unwrap_err(), DarkbotError::CodeWrong, "der Code galt einmal");

    let me = service.profile().await.unwrap();
    assert_eq!(me.username, profile.username);
    let devices = service.devices().await.unwrap();
    let this = devices.iter().find(|d| d.current).expect("dieses Gerät steht in der Liste");
    assert!(this.name.as_deref().unwrap().starts_with("DarkBot Launcher ("));
    assert_eq!((this.platform.as_str(), this.app_version.as_deref()), ("andere", Some(dbl_core::brand::VERSION)));
    assert!(this.last_seen_at.is_some());
    println!("{} Geräte", devices.len());

    // Die Übersicht: DarkBot antwortet auf jeden Teil verständlich, auch wenn der Bot nicht läuft.
    let o = service.overview().await;
    println!("{}", serde_json::to_string_pretty(&o).unwrap());
    assert!(o.service.value.is_some() && o.profile.value.is_some());
    for e in [o.platforms.error, o.bots.error, o.unread.error].into_iter().flatten() {
        assert_ne!(e.code, "UNEXPECTED_RESPONSE", "{e:?}");
    }
    if me.gate.is_none() {
        let page = service.messages(None).await.unwrap();
        println!("{} Meldungen, {} ungelesen", page.messages.len(), page.unread);
        assert_eq!(service.messages_read(None).await.unwrap(), 0);
    }

    // Erneuern. Beim ersten Mal lässt sich das neue Token nicht speichern: DarkBot nimmt danach das
    // alte noch einmal an.
    let first = saved();
    ahead.store(3600, Ordering::SeqCst);
    *store.0.fail_after_sets.lock().unwrap() = Some(0);
    assert_eq!(service.profile().await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    *store.0.fail_after_sets.lock().unwrap() = None;
    assert_eq!(saved(), first);
    service.profile().await.unwrap();
    assert_ne!(saved(), first);

    assert!(service.logout().await.unwrap().confirmed);
    assert!(service.state().await.unwrap().account.is_none() && store.0.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}
