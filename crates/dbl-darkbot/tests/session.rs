//! Das angemeldete DarkBot-Konto gegen eine Attrappe der API: Erneuern, Abmelden, Lesen.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use dbl_auth::store::{AnyStore, TokenStore};
use dbl_auth::{AuthError, AuthResult, Secret};
use dbl_core::account::TokenKind;
use dbl_core::role::Role;
use dbl_darkbot::file::DarkbotFile;
use dbl_darkbot::view::{BotScope, BotState, Bridge, Platform};
use dbl_darkbot::{DarkbotClient, DarkbotError, DarkbotService, EndReason};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, ResponseTemplate};

fn me(extra: Value) -> ResponseTemplate {
    ok(json!({ "ok": true, "konto": konto(extra), "sitzungId": "x" }))
}

fn stored(w: &World) -> Option<String> {
    let account = DarkbotFile::load_or_recover(&w.path, NOW).unwrap().account?;
    w.store.load(&account.id, TokenKind::DarkbotRefresh).unwrap().map(|t| t.expose().to_string())
}

/// Lässt das Zugriffstoken ablaufen.
fn a_day_later(w: &World) {
    w.clock.fetch_add(25 * 3600, Ordering::SeqCst);
}

#[tokio::test]
async fn after_a_restart_the_session_is_renewed() {
    let mut w = World::new("restart").await;
    w.sign_in(1).await;
    w.restart();
    // Name sofort da, die Rolle erst, wenn der Server sie bestätigt hat.
    let state = w.service.state().await.unwrap();
    assert_eq!((state.account.unwrap().username.as_str(), state.profile), ("nyx", None));
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("GET", "/ich", me(json!({ "rolle": "owner", "anzeigename": "Nyx Neu" }))).await;
    let before = w.change_count();
    assert_eq!(w.service.profile().await.unwrap().role, Role::Owner);
    assert_eq!(w.bodies("/sitzung/erneuern").await, [json!({ "erneuerungstoken": refresh(1) })]);
    assert_eq!(w.bearers("/ich").await, [access(2)]);
    assert_eq!(stored(&w), Some(refresh(2)));
    let state = w.service.state().await.unwrap();
    assert_eq!((state.account.unwrap().name.as_str(), state.profile.unwrap().role), ("Nyx Neu", Role::Owner));
    assert_eq!(w.change_count(), before + 1);
    // Noch einmal dasselbe: keine Meldung, keine Erneuerung.
    w.service.profile().await.unwrap();
    assert_eq!((w.change_count(), w.count("/sitzung/erneuern").await), (before + 1, 1));
}

#[tokio::test]
async fn an_expired_token_is_renewed_before_it_is_used() {
    let w = World::new("expired").await;
    w.sign_in(1).await;
    a_day_later(&w);
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("GET", "/ich", me(json!({}))).await;
    w.service.profile().await.unwrap();
    assert_eq!(w.bearers("/ich").await, [access(2)]);
}

#[tokio::test]
async fn a_token_the_server_rejects_is_renewed_once_and_the_request_repeated() {
    for code in ["token_abgelaufen", "token_ersetzt", "nicht_angemeldet"] {
        let w = World::new(code).await;
        w.sign_in(1).await;
        w.once("GET", "/ich", refuse(401, code)).await;
        w.on("GET", "/ich", me(json!({}))).await;
        w.on("POST", "/sitzung/erneuern", renewed(2)).await;
        w.service.profile().await.unwrap();
        assert_eq!(w.bearers("/ich").await, [access(1), access(2)], "{code}");
    }
    // Lehnt der Server auch das frische ab, ist Schluss: keine Schleife, keine Abmeldung.
    let w = World::new("loop").await;
    w.sign_in(1).await;
    w.on("GET", "/ich", refuse(401, "token_abgelaufen")).await;
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    assert_eq!(w.service.profile().await.unwrap_err().code(), "UNEXPECTED_RESPONSE");
    assert_eq!(w.count("/sitzung/erneuern").await, 1);
    assert!(w.service.state().await.unwrap().account.is_some());
}

#[tokio::test]
async fn simultaneous_requests_renew_only_once() {
    let w = World::new("once").await;
    w.sign_in(1).await;
    a_day_later(&w);
    w.on("POST", "/sitzung/erneuern", renewed(2).set_delay(Duration::from_millis(100))).await;
    w.on("GET", "/ich", me(json!({}))).await;
    w.on("GET", "/sitzungen", ok(json!({ "ok": true, "sitzungen": [] }))).await;
    let (a, b, c) = tokio::join!(w.service.profile(), w.service.devices(), w.service.profile());
    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    assert_eq!(w.count("/sitzung/erneuern").await, 1);
    // Dasselbe, wenn der Server das Token ablehnt, während mehrere Anfragen unterwegs sind.
    let w = World::new("once-rejected").await;
    w.sign_in(1).await;
    Mock::given(method("GET"))
        .and(header("authorization", format!("Bearer {}", access(1))))
        .respond_with(refuse(401, "token_abgelaufen").set_delay(Duration::from_millis(50)))
        .with_priority(1)
        .mount(&w.api)
        .await;
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("GET", "/ich", me(json!({}))).await;
    w.on("GET", "/sitzungen", ok(json!({ "ok": true, "sitzungen": [] }))).await;
    let (a, b) = tokio::join!(w.service.profile(), w.service.devices());
    assert!(a.is_ok() && b.is_ok());
    assert_eq!(w.count("/sitzung/erneuern").await, 1);
}

#[tokio::test]
async fn a_lost_answer_sends_the_same_token_again() {
    let w = World::new("lost").await;
    w.sign_in(1).await;
    a_day_later(&w);
    // Das erste neue Paar (2) kommt nie an, DarkBot gibt mit demselben alten Token ein weiteres (3).
    w.once("POST", "/sitzung/erneuern", renewed(2).set_delay(Duration::from_millis(3200))).await;
    w.on("POST", "/sitzung/erneuern", renewed(3)).await;
    w.on("GET", "/ich", me(json!({}))).await;
    w.service.profile().await.unwrap();
    let old = json!({ "erneuerungstoken": refresh(1) });
    assert_eq!(w.bodies("/sitzung/erneuern").await, [old.clone(), old]);
    assert_eq!(w.bearers("/ich").await, [access(3)]);
    assert_eq!(stored(&w), Some(refresh(3)));
}

/// Server, der jede erste Erneuerung mitten in der Antwort abreißen lässt.
async fn torn_server(seen: Arc<Mutex<Vec<String>>>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let mut renewals = 0;
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            let (head, body) = loop {
                let n = stream.read(&mut buf).await.unwrap();
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).to_string();
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let length = head
                    .to_lowercase()
                    .split("content-length: ")
                    .nth(1)
                    .map_or(0, |l| l.split("\r\n").next().unwrap().trim().parse().unwrap());
                if body.len() >= length {
                    break (head.to_string(), body.to_string());
                }
            };
            let answer = if head.starts_with("POST /sitzung/erneuern") {
                renewals += 1;
                seen.lock().unwrap().push(body);
                json!({ "ok": true, "sitzung": sitzung(renewals + 1) })
            } else {
                json!({ "ok": true, "konto": konto(json!({})), "sitzungId": "x" })
            }
            .to_string();
            let sent = if renewals == 1 { &answer[..answer.len() / 2] } else { answer.as_str() };
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                answer.len()
            );
            stream.write_all(format!("{head}{sent}").as_bytes()).await.unwrap();
            let _ = stream.shutdown().await;
        }
    });
    base
}

#[tokio::test]
async fn a_torn_answer_also_sends_the_same_token_again() {
    let mut w = World::new("torn").await;
    w.sign_in(1).await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    w.move_api(&torn_server(seen.clone()).await);
    w.service.profile().await.unwrap();
    let old = json!({ "erneuerungstoken": refresh(1) }).to_string();
    assert_eq!(*seen.lock().unwrap(), [old.clone(), old]);
    assert_eq!(stored(&w), Some(refresh(3)));
}

#[tokio::test]
async fn a_new_token_that_cannot_be_saved_is_never_used() {
    let w = World::new("unsaved").await;
    w.sign_in(1).await;
    a_day_later(&w);
    w.once("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("POST", "/sitzung/erneuern", renewed(3)).await;
    w.on("GET", "/ich", me(json!({}))).await;
    *w.store.0.fail_after_sets.lock().unwrap() = Some(0);
    assert_eq!(w.service.profile().await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    assert_eq!(w.count("/ich").await, 0, "das ungesicherte Paar bleibt unbenutzt, sonst gälte das alte nicht mehr");
    assert_eq!(stored(&w), Some(refresh(1)));
    *w.store.0.fail_after_sets.lock().unwrap() = None;
    w.service.profile().await.unwrap();
    assert_eq!(w.bodies("/sitzung/erneuern").await[1], json!({ "erneuerungstoken": refresh(1) }));
    assert_eq!(stored(&w), Some(refresh(3)));
}

#[tokio::test]
async fn an_ended_session_signs_out_with_its_reason() {
    for (code, reason) in [
        ("sitzung_beendet", EndReason::Ended),
        ("sitzung_wiederverwendet", EndReason::Security),
        ("sitzung_abgelaufen", EndReason::Expired),
        ("nicht_angemeldet", EndReason::Ended),
    ] {
        let mut w = World::new(&format!("ended-{code}")).await;
        w.sign_in(1).await;
        a_day_later(&w);
        w.on("POST", "/sitzung/erneuern", refuse(401, code)).await;
        let before = w.change_count();
        assert_eq!(w.service.profile().await.unwrap_err(), DarkbotError::SessionEnded(reason), "{code}");
        assert_eq!(w.change_count(), before + 1);
        assert!(w.store.0.is_empty(), "das Token ist gelöscht");
        w.restart();
        let state = w.service.state().await.unwrap();
        assert_eq!(state.account, None);
        assert_eq!(state.signed_out.unwrap().reason, reason, "auch nach einem Neustart noch erklärt");
        assert_eq!(w.service.profile().await.unwrap_err(), DarkbotError::SignedOut);
        // Die nächste Anmeldung räumt den Hinweis weg.
        w.sign_in(5).await;
        assert_eq!(w.service.state().await.unwrap().signed_out, None);
    }
}

#[tokio::test]
async fn a_session_ended_elsewhere_is_noticed_on_the_next_request() {
    let w = World::new("ended-access").await;
    w.sign_in(1).await;
    w.on("GET", "/ich", refuse(401, "sitzung_beendet")).await;
    assert_eq!(w.service.profile().await.unwrap_err(), DarkbotError::SessionEnded(EndReason::Ended));
    assert_eq!(w.count("/sitzung/erneuern").await, 0);
    assert!(w.service.state().await.unwrap().account.is_none());
}

#[tokio::test]
async fn outages_never_sign_anybody_out() {
    for (name, answer, code) in [
        ("down", ResponseTemplate::new(502), "SERVICE_UNAVAILABLE"),
        ("maintenance", refuse(503, "wartung"), "MAINTENANCE"),
        ("brake", refuse(429, "gebremst"), "RATE_LIMITED"),
        ("locked", refuse(403, "konto_gesperrt"), "ACCOUNT_LOCKED"),
        (
            "html",
            ResponseTemplate::new(200).set_body_string("<html>Anmeldung im Hotel-WLAN</html>"),
            "UNEXPECTED_RESPONSE",
        ),
    ] {
        let w = World::new(&format!("outage-{name}")).await;
        w.sign_in(1).await;
        a_day_later(&w);
        w.on("POST", "/sitzung/erneuern", answer).await;
        assert_eq!(w.service.profile().await.unwrap_err().code(), code);
        assert!(w.service.state().await.unwrap().account.is_some(), "{name}");
        assert_eq!(stored(&w), Some(refresh(1)), "{name}");
    }
    let mut w = World::new("outage-offline").await;
    w.sign_in(1).await;
    w.move_api("http://127.0.0.1:9");
    assert_eq!(w.service.profile().await.unwrap_err().code(), "NETWORK_OFFLINE");
    assert!(w.service.state().await.unwrap().account.is_some());
}

/// Der nächste Start, mit anderem Schlüsselbund.
fn start_with<S: TokenStore>(w: &World, store: S) -> DarkbotService<S> {
    let client = DarkbotClient::for_tests(&w.api.uri()).unwrap();
    DarkbotService::with_clock(client, store, w.path.clone(), Arc::new(|| {}), Arc::new(|| NOW))
}

fn unavailable() -> AuthError {
    AuthError::KeychainUnavailable("gesperrt".into())
}

/// Der nächste Start, aber der Schlüsselbund ist gesperrt, bis der Schalter umgelegt wird.
fn start_locked(w: &World) -> (DarkbotService<AnyStore>, Arc<AtomicBool>) {
    let open = Arc::new(AtomicBool::new(false));
    let unlocked = open.clone();
    let probe = move || unlocked.load(Ordering::SeqCst).then_some(()).ok_or_else(unavailable);
    (start_with(w, AnyStore::open(w.store.clone(), probe)), open)
}

/// Meldet sich an, solange der Schlüsselbund gesperrt ist: Das Token `n` liegt nur im Arbeitsspeicher.
async fn sign_in_locked(w: &World, n: u32) -> (DarkbotService<AnyStore>, Arc<AtomicBool>) {
    let (service, open) = start_locked(w);
    w.once("POST", "/anmeldung/bot", issued(n, json!({}))).await;
    let login = service.login_code(CODE, true).await.unwrap();
    service.login_confirm(&login.attempt_id).await.unwrap();
    (service, open)
}

#[tokio::test]
async fn a_missing_keychain_is_not_a_sign_out() {
    let w = World::new("no-keychain").await;
    w.sign_in(1).await;
    // Beim nächsten Start ist der Schlüsselbund gesperrt: Das Token liegt noch darin.
    let (service, _) = start_locked(&w);
    assert_eq!(service.profile().await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    assert_eq!(
        service.logout(false).await.unwrap_err().code(),
        "KEYCHAIN_UNAVAILABLE",
        "das Token bliebe sonst liegen"
    );
    let state = service.state().await.unwrap();
    assert!(!state.persistent && state.signed_out.is_none());
    assert!(state.account.unwrap().kept, "die Anmeldung überlebt das Schließen trotzdem");
    assert_eq!(w.count("/sitzung/erneuern").await, 0);
}

/// Der Schlüsselbund kommt genau dann zurück, wenn das Token gelesen wird.
#[derive(Default)]
struct ComesBack(AtomicBool);

impl TokenStore for ComesBack {
    fn save(&self, _: &str, _: TokenKind, _: &Secret) -> AuthResult<()> {
        Ok(())
    }
    fn load(&self, _: &str, _: TokenKind) -> AuthResult<Option<Secret>> {
        self.0.store(true, Ordering::SeqCst);
        Ok(None)
    }
    fn delete(&self, _: &str, _: TokenKind) -> AuthResult<()> {
        Ok(())
    }
    fn volatile_fallback(&self) -> bool {
        !self.0.load(Ordering::SeqCst)
    }
}

#[tokio::test]
async fn a_keychain_that_comes_back_while_reading_is_not_a_sign_out() {
    let w = World::new("comes-back").await;
    w.sign_in(1).await;
    let service = start_with(&w, ComesBack::default());
    assert_eq!(service.profile().await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    assert!(service.state().await.unwrap().account.is_some());
}

#[tokio::test]
async fn trying_again_finds_a_keychain_that_is_back() {
    let w = World::new("keychain-back").await;
    w.sign_in(1).await;
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("GET", "/ich", me(json!({}))).await;
    let (service, open) = start_locked(&w);
    assert_eq!(service.retry_keychain().await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE", "noch gesperrt");
    assert_eq!(service.profile().await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    open.store(true, Ordering::SeqCst);
    service.retry_keychain().await.unwrap();
    assert!(service.state().await.unwrap().persistent);
    assert_eq!(service.profile().await.unwrap().username, "nyx");
    assert_eq!(stored(&w), Some(refresh(2)));
}

#[tokio::test]
async fn a_sign_in_from_memory_moves_into_the_keychain_once_it_is_back() {
    let mut w = World::new("keychain-move").await;
    let (service, open) = sign_in_locked(&w, 1).await;
    let state = service.state().await.unwrap();
    assert!(!state.persistent && !state.account.unwrap().kept);
    open.store(true, Ordering::SeqCst);
    service.retry_keychain().await.unwrap();
    let state = service.state().await.unwrap();
    assert!(state.persistent && state.account.unwrap().kept);
    assert_eq!(stored(&w), Some(refresh(1)));
    // Beim Schließen bleibt sie jetzt, und der nächste Start findet sie dort.
    service.shut_down().await;
    assert_eq!(w.count("/abmeldung").await, 0);
    w.restart();
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("GET", "/ich", me(json!({}))).await;
    w.service.profile().await.unwrap();
    assert_eq!(w.bodies("/sitzung/erneuern").await, [json!({ "erneuerungstoken": refresh(1) })]);
}

#[tokio::test]
async fn signing_out_looks_for_the_keychain_again() {
    let w = World::new("logout-keychain-back").await;
    w.sign_in(1).await;
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    let (service, open) = start_locked(&w);
    open.store(true, Ordering::SeqCst); // inzwischen entsperrt
    assert!(service.logout(false).await.unwrap().confirmed);
    assert_eq!(w.bearers("/abmeldung").await, [access(2)]);
    assert!(service.state().await.unwrap().account.is_none() && w.store.0.is_empty());
}

/// Ein Schlüsselbund, der mitten im Betrieb ausfällt.
struct Broken;

impl TokenStore for Broken {
    fn save(&self, _: &str, _: TokenKind, _: &Secret) -> AuthResult<()> {
        Err(unavailable())
    }
    fn load(&self, _: &str, _: TokenKind) -> AuthResult<Option<Secret>> {
        Err(unavailable())
    }
    fn delete(&self, _: &str, _: TokenKind) -> AuthResult<()> {
        Err(unavailable())
    }
}

#[tokio::test]
async fn signing_out_here_anyway_works_without_the_keychain() {
    let w = World::new("logout-anyway").await;
    w.sign_in(1).await;
    let (service, open) = start_locked(&w);
    assert_eq!(service.logout(false).await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    assert!(!service.logout(true).await.unwrap().confirmed, "ehrlich: DarkBot weiß nichts davon");
    let state = service.state().await.unwrap();
    assert!(state.account.is_none() && state.signed_out.is_none() && !w.files().contains("Nyx"));
    // Kommt der Schlüsselbund noch in diesem Lauf zurück, verschwindet auch das Token darin.
    assert!(!w.store.0.is_empty());
    open.store(true, Ordering::SeqCst);
    service.retry_keychain().await.unwrap();
    assert!(w.store.0.is_empty());

    w.sign_in(2).await;
    let service = start_with(&w, Broken);
    assert_eq!(service.logout(false).await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    assert!(!service.logout(true).await.unwrap().confirmed);
    assert!(service.state().await.unwrap().account.is_none());
}

#[tokio::test]
async fn without_any_keychain_the_sign_in_lasts_until_the_launcher_closes() {
    let w = World::new("volatile").await;
    w.on("GET", "/ich", me(json!({}))).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    let (service, _) = sign_in_locked(&w, 1).await;
    service.profile().await.unwrap();
    // Beim Schließen endet sie auch bei DarkBot, sonst stünde dort ein Gerät, das es nicht gibt.
    service.shut_down().await;
    assert_eq!(w.bearers("/abmeldung").await, [access(1)]);
    // Das war angekündigt, also braucht der nächste Start keinen Hinweis.
    let (service, _) = start_locked(&w);
    let state = service.state().await.unwrap();
    assert!(state.account.is_none() && state.signed_out.is_none() && !w.files().contains("Nyx"));
}

#[tokio::test]
async fn closing_the_launcher_also_ends_a_sign_in_nobody_said_yes_to() {
    let w = World::new("closing-unconfirmed").await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    let (service, _) = sign_in_locked(&w, 1).await;
    w.once("POST", "/anmeldung/bot", issued(2, json!({}))).await;
    service.login_code(CODE, true).await.unwrap();
    service.shut_down().await;
    let mut ended = w.bearers("/abmeldung").await;
    ended.sort();
    assert_eq!(ended, [access(1), access(2)]);
}

#[tokio::test]
async fn if_darkbot_does_not_confirm_the_end_the_next_start_says_so() {
    let w = World::new("volatile-offline").await;
    w.on("POST", "/abmeldung", refuse(503, "wartung")).await;
    let (service, _) = sign_in_locked(&w, 1).await;
    service.shut_down().await;
    assert!(w.count("/abmeldung").await > 0);
    // Das Token ist sicher weg. Kein Dauerfehler, sondern ein klares „bitte neu anmelden“.
    let (service, _) = start_locked(&w);
    assert_eq!(service.profile().await.unwrap_err(), DarkbotError::SessionEnded(EndReason::TokenMissing));
    let state = service.state().await.unwrap();
    assert_eq!((state.account, state.signed_out.unwrap().reason), (None, EndReason::TokenMissing));
}

#[tokio::test]
async fn closing_the_launcher_keeps_a_sign_in_that_is_in_the_keychain() {
    let w = World::new("closing").await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    w.sign_in(1).await;
    w.service.shut_down().await;
    // Auch, wenn der Schlüsselbund gerade gesperrt ist.
    let (service, _) = start_locked(&w);
    service.shut_down().await;
    // Oder wenn sie dorthin umgezogen ist, aber das in der Datei nicht mehr vermerkt werden konnte.
    let mut file = DarkbotFile::load_or_recover(&w.path, NOW).unwrap();
    file.account.as_mut().unwrap().in_keychain = false;
    file.save(&w.path).unwrap();
    w.service.shut_down().await;
    assert_eq!(w.count("/abmeldung").await, 0);
    assert_eq!(stored(&w), Some(refresh(1)));
}

#[tokio::test]
async fn closing_the_launcher_lets_a_sign_out_finish() {
    let w = World::new("closing-logout").await;
    w.sign_in(1).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true })).set_delay(Duration::from_millis(300))).await;
    let service = w.service.clone();
    let signing_out = tokio::spawn(async move { service.logout(false).await });
    for _ in 0..100 {
        if w.count("/abmeldung").await > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    w.service.shut_down().await;
    assert!(w.store.0.is_empty() && !w.files().contains("Nyx"), "sonst wäre man beim nächsten Start noch angemeldet");
    assert!(signing_out.await.unwrap().unwrap().confirmed);
}

#[tokio::test]
async fn signing_out() {
    let w = World::new("logout").await;
    w.sign_in(1).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    assert!(w.service.logout(false).await.unwrap().confirmed);
    assert_eq!(w.bearers("/abmeldung").await, [access(1)]);
    let state = w.service.state().await.unwrap();
    assert!(state.account.is_none() && state.profile.is_none() && state.signed_out.is_none());
    assert!(w.store.0.is_empty() && !w.files().contains("Nyx"));
    // Zweimal abmelden schadet nicht.
    assert!(w.service.logout(false).await.unwrap().confirmed);
    assert_eq!(w.count("/abmeldung").await, 1);
}

#[tokio::test]
async fn signing_out_after_a_restart_renews_first() {
    let mut w = World::new("logout-restart").await;
    w.sign_in(1).await;
    w.restart();
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    assert!(w.service.logout(false).await.unwrap().confirmed);
    assert_eq!(w.bearers("/abmeldung").await, [access(2)]);
}

#[tokio::test]
async fn signing_out_works_without_a_connection() {
    let mut w = World::new("logout-offline").await;
    w.sign_in(1).await;
    w.move_api("http://127.0.0.1:9");
    assert!(!w.service.logout(false).await.unwrap().confirmed, "ehrlich: DarkBot weiß noch nichts davon");
    assert!(w.service.state().await.unwrap().account.is_none());
    assert!(w.store.0.is_empty());
}

async fn mount_overview(w: &World) {
    let status = json!({ "ok": true, "dienst": "darkbot-app-api", "version": "0.9.1", "wartung": { "aktiv": false } });
    w.on("GET", "/status", ok(status)).await;
    let up = json!({ "ok": true, "version": "0.9.1", "bruecke": "ok", "geprueft": "2026-12-30T10:00:00.000Z",
        "plattformen": { "whatsapp": { "online": true }, "discord": { "online": false }, "telegram": { "online": true } } });
    w.on("GET", "/darkbot/status", ok(up)).await;
    let bots = json!({ "ok": true, "umfang": "zugeordnet", "sessions": [ { "sitzung": "DarkBot", "nummer": "•••95",
        "verbindung": { "zustand": "verbunden", "text": "Verbunden", "seit": "2026-12-30T10:00:00.000Z" }, "grund": null } ] });
    w.on("GET", "/bot-antraege/sessions", ok(bots)).await;
}

#[tokio::test]
async fn the_overview_shows_what_the_server_says() {
    let w = World::new("overview").await;
    mount_overview(&w).await;
    w.on("GET", "/ich", me(json!({ "rolle": "team" }))).await;
    // Ohne Anmeldung: nur der öffentliche Teil.
    let o = w.service.overview().await;
    assert_eq!(o.service.value.unwrap().version.as_deref(), Some("0.9.1"));
    assert_eq!(o.bots.error.unwrap().code, "SIGNED_OUT");
    assert_eq!(w.count("/ich").await, 0);

    w.sign_in(1).await;
    let o = w.service.overview().await;
    assert_eq!(o.profile.value.unwrap().role, Role::Moderator);
    let platforms = o.platforms.value.unwrap();
    assert_eq!((platforms.bridge, platforms.checked_at), (Bridge::Ok, Some(1_798_624_800)));
    let online: Vec<Platform> = platforms.platforms.iter().filter(|p| p.online).map(|p| p.platform).collect();
    assert_eq!(online, [Platform::Whatsapp, Platform::Telegram]);
    let bots = o.bots.value.unwrap();
    assert_eq!(
        (bots.scope, bots.bots[0].name.as_str(), bots.bots[0].state),
        (BotScope::Assigned, "DarkBot", BotState::Connected)
    );
    assert_eq!(o.fetched_at, NOW);
}

#[tokio::test]
async fn no_assigned_bot_and_a_silent_bot_are_two_different_things() {
    let w = World::new("no-bot").await;
    mount_overview(&w).await;
    w.on("GET", "/ich", me(json!({}))).await;
    w.sign_in(1).await;
    w.once("GET", "/bot-antraege/sessions", refuse(403, "verboten")).await;
    let bots = w.service.overview().await.bots;
    assert_eq!((bots.value.unwrap().scope, bots.error), (BotScope::None, None));
    w.once("GET", "/bot-antraege/sessions", refuse(503, "darkbot_nicht_erreichbar")).await;
    let o = w.service.overview().await;
    assert_eq!(o.bots.error.unwrap().code, "BOT_UNREACHABLE");
    assert!(o.platforms.value.is_some(), "der Rest bleibt stehen");
}

#[tokio::test]
async fn an_unconfirmed_mail_address_is_named_as_such() {
    let w = World::new("gate").await;
    mount_overview(&w).await;
    w.on("GET", "/ich", me(json!({ "emailPflicht": true, "emailBestaetigt": false }))).await;
    w.sign_in(1).await;
    let o = w.service.overview().await;
    assert_eq!(o.profile.value.unwrap().name, "Nyx", "das Konto selbst sieht man trotzdem");
    for e in [o.platforms.error, o.bots.error] {
        assert_eq!(e.unwrap().code, "EMAIL_UNCONFIRMED");
    }
    assert_eq!(w.count("/bot-antraege/sessions").await, 0, "DarkBot lehnte ohnehin ab");
    w.on("GET", "/mitteilungen", refuse(403, "verboten")).await;
    assert_eq!(w.service.messages(None).await.unwrap_err(), DarkbotError::EmailUnconfirmed);

    let w = World::new("gate-factor").await;
    w.on("GET", "/ich", me(json!({ "faktorPflicht": true }))).await;
    w.on("GET", "/mitteilungen", refuse(403, "verboten")).await;
    w.sign_in(1).await;
    assert_eq!(w.service.messages(None).await.unwrap_err(), DarkbotError::SecondFactorRequired);
}

#[tokio::test]
async fn maintenance_shows_the_text_of_the_team() {
    let w = World::new("overview-maintenance").await;
    let text = "Wir bauen um. Gleich zurück!";
    w.on("GET", "/status", ok(json!({ "ok": true, "version": "1", "wartung": { "aktiv": true, "text": text } }))).await;
    let closed = json!({ "ok": false, "fehler": { "code": "wartung", "text": text } });
    w.on("GET", "/ich", ResponseTemplate::new(503).set_body_json(closed)).await;
    w.sign_in(1).await;
    let o = w.service.overview().await;
    let service = o.service.value.unwrap();
    assert_eq!((service.maintenance, service.notice.as_deref()), (true, Some(text)));
    let e = o.profile.error.unwrap();
    assert_eq!((e.code, e.notice.as_deref()), ("MAINTENANCE", Some(text)));
    assert_eq!(w.count("/ich").await, 1, "Wartung wird nicht durch Wiederholen besser");
}

const OTHER: &str = "9f1c5f0e-1111-4222-8333-444455556666";

async fn mount_devices(w: &World) {
    let list = json!({ "ok": true, "sitzungen": [
        { "id": "3f1c5f0e-1111-4222-8333-444455556666", "geraet": "DarkBot Launcher (Linux)", "plattform": "andere",
          "appVersion": "0.1.0", "erstellt": "2026-12-30T10:00:00.000Z", "zuletzt": "2026-12-30T10:00:00.000Z", "aktuell": true },
        { "id": OTHER, "geraet": null, "plattform": "ios", "appVersion": null,
          "erstellt": "2026-12-29T10:00:00.000Z", "zuletzt": "2026-12-29T10:00:00.000Z", "aktuell": false } ] });
    w.on("GET", "/sitzungen", ok(list)).await;
}

#[tokio::test]
async fn devices_can_be_listed_and_ended_one_by_one() {
    let w = World::new("devices").await;
    mount_devices(&w).await;
    w.sign_in(1).await;
    let devices = w.service.devices().await.unwrap();
    assert_eq!(devices.len(), 2);
    assert!(devices[0].current && !devices[1].current);
    assert_eq!((devices[1].name.as_deref(), devices[1].platform.as_str()), (None, "ios"));
    assert_eq!(devices[1].last_seen_at, Some(1_798_538_400));

    w.once("DELETE", &format!("/sitzungen/{OTHER}"), ok(json!({ "ok": true, "aktuell": false }))).await;
    assert!(!w.service.end_device(OTHER).await.unwrap().current);
    assert!(w.service.state().await.unwrap().account.is_some());
    w.on("DELETE", &format!("/sitzungen/{OTHER}"), refuse(404, "nicht_gefunden")).await;
    assert_eq!(w.service.end_device(OTHER).await.unwrap_err(), DarkbotError::NotFound);
    // Nur echte Kennungen kommen in die Adresse.
    let before = w.api.received_requests().await.unwrap().len();
    assert_eq!(w.service.end_device("../abmeldung/alle").await.unwrap_err(), DarkbotError::NotFound);
    assert_eq!(w.api.received_requests().await.unwrap().len(), before);
}

#[tokio::test]
async fn ending_this_device_signs_the_launcher_out() {
    let w = World::new("this-device").await;
    w.sign_in(1).await;
    let id = "3f1c5f0e-1111-4222-8333-444455556666";
    w.on("DELETE", &format!("/sitzungen/{id}"), ok(json!({ "ok": true, "aktuell": true }))).await;
    assert!(w.service.end_device(id).await.unwrap().current);
    let state = w.service.state().await.unwrap();
    assert!(state.account.is_none() && state.signed_out.is_none(), "das war Absicht, kein Hinweis nötig");
    assert!(w.store.0.is_empty());
}

#[tokio::test]
async fn messages_page_by_page_and_marking_them_read() {
    let w = World::new("messages").await;
    w.sign_in(1).await;
    let entry = |id: i64, read: bool| {
        json!({ "id": id, "kategorie": "sicherheit", "titel": "🔐 Login-Code verwendet",
        "text": "Zeile 1\nZeile 2", "daten": { "typ": "anmeldung" }, "gelesen": read, "zeit": "2026-12-30T10:00:00.000Z" })
    };
    Mock::given(method("GET"))
        .and(path("/mitteilungen"))
        .and(query_param("vor", "41"))
        .respond_with(ok(json!({ "ok": true, "mitteilungen": [entry(40, true)], "weitere": false, "ungelesen": 1 })))
        .with_priority(1)
        .mount(&w.api)
        .await;
    let first =
        json!({ "ok": true, "mitteilungen": [entry(42, false), entry(41, true)], "weitere": true, "ungelesen": 1 });
    w.on("GET", "/mitteilungen", ok(first)).await;
    let page = w.service.messages(None).await.unwrap();
    assert_eq!((page.messages.len(), page.more, page.unread), (2, true, 1));
    let m = &page.messages[0];
    assert_eq!((m.id, m.category.as_str(), m.read, m.at), (42, "sicherheit", false, Some(1_798_624_800)));
    assert_eq!(m.text, "Zeile 1\nZeile 2");
    let page = w.service.messages(Some(41)).await.unwrap();
    assert_eq!((page.messages[0].id, page.more), (40, false));

    w.on("POST", "/mitteilungen/gelesen", ok(json!({ "ok": true, "ungelesen": 0 }))).await;
    assert_eq!(w.service.messages_read(Some(&[42])).await.unwrap(), 0);
    assert_eq!(w.service.messages_read(None).await.unwrap(), 0);
    assert_eq!(w.bodies("/mitteilungen/gelesen").await, [json!({ "ids": [42] }), json!({ "alle": true })]);
}

#[tokio::test]
async fn an_answer_for_an_old_account_does_not_come_back_to_life() {
    let w = World::new("stale").await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    w.on("GET", "/ich", me(json!({ "rolle": "owner" })).set_delay(Duration::from_millis(300))).await;
    w.sign_in(1).await;
    let service = w.service.clone();
    let asking = tokio::spawn(async move { service.profile().await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    w.service.logout(false).await.unwrap();
    assert_eq!(asking.await.unwrap().unwrap_err(), DarkbotError::SignedOut);
    let state = w.service.state().await.unwrap();
    assert!(state.account.is_none() && state.profile.is_none());
    assert!(!w.files().contains("Nyx"));
}

#[tokio::test]
async fn a_token_from_the_keychain_never_moves_into_the_file() {
    let w = World::new("roundtrip").await;
    w.sign_in(1).await;
    a_day_later(&w);
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    w.on("GET", "/ich", me(json!({ "anzeigename": "Nyx 2" }))).await;
    w.service.profile().await.unwrap();
    let account = DarkbotFile::load_or_recover(&w.path, NOW).unwrap().account.unwrap();
    assert_eq!(w.store.load(&account.id, TokenKind::DarkbotRefresh).unwrap(), Some(Secret::new(refresh(2))));
    let files = w.files();
    assert!(files.contains("Nyx 2") && !files.contains("dbe_") && !files.contains("dbz_"));
}
