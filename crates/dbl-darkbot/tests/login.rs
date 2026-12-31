//! Die Anmeldung beim DarkBot-Konto gegen eine Attrappe der API: ohne echtes Konto, ohne Internet.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use dbl_auth::store::TokenStore;
use dbl_auth::Secret;
use dbl_core::account::TokenKind;
use dbl_core::role::Role;
use dbl_darkbot::file::DarkbotFile;
use dbl_darkbot::{DarkbotError, LoginStep, SecondWay};
use serde_json::{json, Value};
use wiremock::ResponseTemplate;

fn no_browser(_: &str) -> Result<(), String> {
    panic!("hier darf kein Browser aufgehen");
}

const PAGE: &str = "/app/qr.html";

/// Meldet die Browser-Anmeldung an. Der Link zeigt auf `host`; die Seite dahinter gibt es.
async fn mount_qr(w: &World, host: &str) {
    w.on("GET", PAGE, ResponseTemplate::new(200)).await;
    let body = json!({
        "ok": true, "abfrageMs": 2000, "vorgang": "dbg_vorgang", "link": format!("{host}/app/qr.html#dbq_link"),
        "qrSvg": "<svg/>", "pruefzahl": 42, "ablauf": "2099-01-01T00:00:00.000Z", "gueltigSekunden": 120
    });
    w.on("POST", "/anmeldung/qr", ResponseTemplate::new(201).set_body_json(body)).await;
}

fn saved_token(w: &World) -> Option<Secret> {
    let account = DarkbotFile::load_or_recover(&w.path, NOW).unwrap().account?;
    w.store.load(&account.id, TokenKind::DarkbotRefresh).unwrap()
}

#[tokio::test]
async fn confirming_in_the_browser() {
    let w = World::new("browser").await;
    mount_qr(&w, &w.api.uri()).await;
    for status in ["offen", "gescannt", "gescannt"] {
        w.once("POST", "/anmeldung/qr/status", ok(json!({ "ok": true, "status": status }))).await;
    }
    w.on("POST", "/anmeldung/qr/status", issued(1, json!({ "status": "verbunden" }))).await;

    let opened = Arc::new(Mutex::new(None));
    let o = opened.clone();
    let open = move |url: &str| {
        *o.lock().unwrap() = Some(url.to_string());
        Ok(())
    };
    let started = w.service.login_browser(open).await.unwrap();
    let LoginStep::Browser { url, number, expires_at, browser_opened, seen } = &started.step else { panic!() };
    assert_eq!((number.as_str(), *expires_at, *browser_opened, *seen), ("42", NOW + 120, true, false));
    assert!(url.ends_with("/app/qr.html#dbq_link"));
    assert_eq!(opened.lock().unwrap().as_deref(), Some(url.as_str()));

    let (steps, on_step) = recorder();
    w.service.login_wait(&started.attempt_id, &on_step).await.unwrap();
    let steps = steps.lock().unwrap().clone();
    assert_eq!(steps.len(), 2, "gescannt wird nur einmal gemeldet: {steps:?}");
    assert!(matches!(&steps[0], LoginStep::Browser { seen: true, number, .. } if number == "42"));
    let LoginStep::Confirm { profile, new_account } = &steps[1] else { panic!("{steps:?}") };
    assert_eq!((profile.name.as_str(), profile.username.as_str(), *new_account), ("Nyx", "nyx", false));

    // Bis zum Ja ist nichts gespeichert.
    assert!(w.service.state().await.unwrap().account.is_none());
    assert!(w.store.0.is_empty());
    w.service.login_confirm(&started.attempt_id).await.unwrap();
    let state = w.service.state().await.unwrap();
    assert_eq!(state.account.unwrap().name, "Nyx");
    assert_eq!(state.profile.unwrap().role, Role::User);
    assert_eq!(state.login, None);
    assert_eq!(saved_token(&w), Some(Secret::new(refresh(1))));
    assert_eq!(w.change_count(), 1);

    // Der Launcher stellt sich vor, wie die API es verlangt.
    let device = &w.bodies("/anmeldung/qr").await[0]["geraet"];
    assert_eq!(device["plattform"], "andere");
    assert!(device["name"].as_str().unwrap().starts_with("DarkBot Launcher"));
    assert_eq!(w.bodies("/anmeldung/qr/status").await[0], json!({ "vorgang": "dbg_vorgang" }));
}

#[tokio::test]
async fn the_link_can_be_copied_when_no_browser_opens() {
    let w = World::new("no-browser").await;
    mount_qr(&w, &w.api.uri()).await;
    let started = w.service.login_browser(|_| Err("kein Browser".into())).await.unwrap();
    assert!(
        matches!(&started.step, LoginStep::Browser { browser_opened: false, url, .. } if url.contains("#dbq_link"))
    );
}

#[tokio::test]
async fn a_link_to_somewhere_else_is_never_opened() {
    let w = World::new("foreign-link").await;
    mount_qr(&w, "https://dark-bot.example.org").await;
    let e = w.service.login_browser(no_browser).await.unwrap_err();
    assert_eq!(e, DarkbotError::Unexpected("link".into()));
    assert_eq!(w.service.state().await.unwrap().login, None);
}

#[tokio::test]
async fn without_the_page_the_browser_stays_closed() {
    let w = World::new("no-page").await;
    mount_qr(&w, &w.api.uri()).await;
    for status in [404, 410] {
        w.once("GET", PAGE, ResponseTemplate::new(status)).await;
        assert_eq!(w.service.login_browser(no_browser).await.unwrap_err(), DarkbotError::BrowserPageMissing);
        assert_eq!(w.service.state().await.unwrap().login, None, "der Versuch ist vorbei");
    }
    assert_eq!(w.count("/anmeldung/qr/status").await, 0);
    // Sobald es die Seite gibt, geht der Weg von allein.
    w.service.login_browser(|_| Ok(())).await.unwrap();
    let asked = w.api.received_requests().await.unwrap();
    assert_eq!(asked.iter().filter(|r| r.url.path() == PAGE).count(), 3);
    assert!(!format!("{asked:?}").contains("dbq_"), "der Schlüssel im Link geht nur in den Browser");
}

#[tokio::test]
async fn an_outage_is_not_a_missing_page() {
    let w = World::new("page-outage").await;
    w.on("GET", PAGE, ResponseTemplate::new(502)).await;
    mount_qr(&w, &w.api.uri()).await;
    assert_eq!(w.service.login_browser(no_browser).await.unwrap_err(), DarkbotError::Unavailable(502));

    let w = World::new("page-hangs").await;
    w.on("GET", PAGE, ResponseTemplate::new(200).set_delay(Duration::from_secs(30))).await;
    mount_qr(&w, &w.api.uri()).await;
    assert!(matches!(w.service.login_browser(no_browser).await.unwrap_err(), DarkbotError::Offline(_)));
    assert_eq!(w.count(PAGE).await, 1, "danach ist die Zeit um");
}

#[tokio::test]
async fn only_the_browser_follows_a_page_that_has_moved() {
    let (w, elsewhere) = (World::new("page-moved").await, World::new("page-elsewhere").await);
    let moved = ResponseTemplate::new(302).insert_header("location", format!("{}{PAGE}", elsewhere.api.uri()));
    w.on("GET", PAGE, moved).await;
    mount_qr(&w, &w.api.uri()).await;
    w.service.login_browser(|_| Ok(())).await.unwrap();
    assert!(elsewhere.api.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn expired_and_rejected_links() {
    for (code, expected) in
        [("qr_ungueltig", DarkbotError::LoginExpired), ("qr_abgelehnt", DarkbotError::LoginRejected { notice: None })]
    {
        let w = World::new(code).await;
        mount_qr(&w, &w.api.uri()).await;
        w.once("POST", "/anmeldung/qr/status", ok(json!({ "ok": true, "status": "offen" }))).await;
        w.on("POST", "/anmeldung/qr/status", refuse(410, code)).await;
        let started = w.service.login_browser(|_| Ok(())).await.unwrap();
        let (_, on_step) = recorder();
        assert_eq!(w.service.login_wait(&started.attempt_id, &on_step).await.unwrap_err(), expected);
        assert_eq!(w.service.state().await.unwrap().login, None, "der Versuch ist vorbei");
        assert!(w.store.0.is_empty());
    }
}

#[tokio::test]
async fn a_short_outage_while_waiting_does_not_end_the_sign_in() {
    let w = World::new("hiccup").await;
    mount_qr(&w, &w.api.uri()).await;
    w.once("POST", "/anmeldung/qr/status", ResponseTemplate::new(502)).await;
    let slow = ok(json!({ "ok": true, "status": "offen" })).set_delay(Duration::from_millis(1200));
    w.once("POST", "/anmeldung/qr/status", slow).await;
    let brake = json!({ "ok": false, "fehler": { "code": "gebremst", "text": "…", "wiederInS": 1 } });
    w.once("POST", "/anmeldung/qr/status", ResponseTemplate::new(429).set_body_json(brake)).await;
    w.on("POST", "/anmeldung/qr/status", issued(1, json!({ "status": "verbunden" }))).await;
    let started = w.service.login_browser(|_| Ok(())).await.unwrap();
    let (steps, on_step) = recorder();
    w.service.login_wait(&started.attempt_id, &on_step).await.unwrap();
    assert!(matches!(steps.lock().unwrap().as_slice(), [LoginStep::Confirm { .. }]));
}

#[tokio::test]
async fn waiting_stops_when_the_time_is_up_and_the_server_is_gone() {
    let w = World::new("time-up").await;
    mount_qr(&w, &w.api.uri()).await;
    w.on("POST", "/anmeldung/qr/status", ResponseTemplate::new(502)).await;
    let started = w.service.login_browser(|_| Ok(())).await.unwrap();
    w.clock.store(NOW + 131, Ordering::SeqCst);
    let (_, on_step) = recorder();
    assert_eq!(w.service.login_wait(&started.attempt_id, &on_step).await.unwrap_err(), DarkbotError::LoginExpired);
}

#[tokio::test]
async fn signing_in_with_a_code_from_the_bot() {
    let w = World::new("code").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({ "neuesKonto": true }))).await;
    let login = w.service.login_code("dark abcd efgh", true).await.unwrap();
    let LoginStep::Confirm { profile, new_account } = &login.step else { panic!("{login:?}") };
    assert!(*new_account);
    assert_eq!(profile.darkbot_id.as_deref(), Some("DB-NYX7-42AB"));
    assert_eq!(w.service.state().await.unwrap().login, Some(login.clone()), "nach einem Neuladen geht es weiter");
    w.service.login_confirm(&login.attempt_id).await.unwrap();

    let sent = &w.bodies("/anmeldung/bot").await[0];
    assert_eq!((&sent["code"], &sent["zustimmung"]), (&json!(CODE), &json!(true)));
    // Dieselbe Gerätekennung beim nächsten Mal, auch nach dem Abmelden.
    let id = sent["geraet"]["kennung"].as_str().unwrap().to_string();
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    w.service.logout(false).await.unwrap();
    w.service.login_code(CODE, true).await.unwrap();
    assert_eq!(w.bodies("/anmeldung/bot").await[1]["geraet"]["kennung"], json!(id));
}

#[tokio::test]
async fn without_consent_nothing_is_sent() {
    let w = World::new("consent").await;
    assert_eq!(w.service.login_code(CODE, false).await.unwrap_err(), DarkbotError::ConsentMissing);
    assert_eq!(w.service.login_code("DARK-ABCD", true).await.unwrap_err(), DarkbotError::CodeFormat);
    assert!(w.api.received_requests().await.unwrap().is_empty(), "der Code ist noch gültig");
}

#[tokio::test]
async fn a_wrong_code_and_a_refused_person() {
    let w = World::new("wrong-code").await;
    w.once("POST", "/anmeldung/bot", refuse(400, "code_falsch")).await;
    assert_eq!(w.service.login_code(CODE, true).await.unwrap_err(), DarkbotError::CodeWrong);
    assert_eq!(w.service.state().await.unwrap().login, None);
    // Neue Konten abgeschaltet, oder die Mail mit dem Code für das neue Gerät ging nicht hinaus: DarkBots
    // eigener Satz erklärt es.
    for (status, code) in [(401, "nicht_angemeldet"), (503, "nicht_eingerichtet")] {
        w.once("POST", "/anmeldung/bot", refuse(status, code)).await;
        let notice = Some("Satz von DarkBot".to_string());
        assert_eq!(w.service.login_code(CODE, true).await.unwrap_err(), DarkbotError::LoginRejected { notice });
        assert_eq!(w.service.state().await.unwrap().login, None);
    }
    assert_eq!(w.count("/anmeldung/bot").await, 3, "nie von selbst wiederholt");
}

#[tokio::test]
async fn a_code_is_never_sent_twice_when_the_answer_is_lost() {
    let w = World::new("lost-code").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({})).set_delay(Duration::from_millis(1200))).await;
    assert!(matches!(w.service.login_code(CODE, true).await.unwrap_err(), DarkbotError::Offline(_)));
    assert_eq!(w.count("/anmeldung/bot").await, 1);
    w.once("POST", "/anmeldung/bot", ResponseTemplate::new(500)).await;
    assert_eq!(w.service.login_code(CODE, true).await.unwrap_err(), DarkbotError::Unavailable(500));
    assert_eq!(w.count("/anmeldung/bot").await, 2);
}

#[tokio::test]
async fn maintenance_and_rate_limit_have_their_own_answers() {
    let w = World::new("maintenance").await;
    w.on("POST", "/anmeldung/qr", refuse(503, "wartung")).await;
    let notice = Some("Satz von DarkBot".to_string());
    assert_eq!(w.service.login_browser(no_browser).await.unwrap_err(), DarkbotError::Maintenance { notice });
    assert_eq!(w.count("/anmeldung/qr").await, 1);
    let brake = json!({ "ok": false, "fehler": { "code": "gebremst", "text": "…", "wiederInS": 480 } });
    w.on("POST", "/anmeldung/bot", ResponseTemplate::new(429).set_body_json(brake)).await;
    let e = w.service.login_code(CODE, true).await.unwrap_err();
    assert_eq!(e, DarkbotError::RateLimited { retry_after: Some(480) });
    assert_eq!(w.count("/anmeldung/bot").await, 1, "eine Bremse wird nicht ausgesessen");
}

/// Zweiter Schritt mit einem Code: erst vertippt, dann richtig.
async fn second_step_with_code(name: &str, faktor_weg: &str, way: SecondWay) {
    let w = World::new(name).await;
    w.on("POST", "/anmeldung/bot", second(faktor_weg, json!({}))).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    assert_eq!(
        login.step,
        LoginStep::Second { way, expires_at: NOW + 600, number: None, mail: false, approval: false },
    );
    let attempt = &login.attempt_id;
    assert_eq!(w.service.login_second(attempt, &Secret::new(" ")).await.unwrap_err(), DarkbotError::CodeWrong);
    w.once("POST", "/anmeldung/zweiter-faktor", refuse(400, "code_falsch")).await;
    assert_eq!(w.service.login_second(attempt, &Secret::new("000000")).await.unwrap_err(), DarkbotError::CodeWrong);
    w.on("POST", "/anmeldung/zweiter-faktor", issued(1, json!({}))).await;
    let next = w.service.login_second(attempt, &Secret::new(" 123456 ")).await.unwrap();
    assert!(matches!(next.step, LoginStep::Confirm { .. }));
    let sent = w.bodies("/anmeldung/zweiter-faktor").await;
    assert_eq!(sent.len(), 2, "eine leere Eingabe wird nicht gesendet");
    assert_eq!(sent[1], json!({ "vorgang": "dbv_vorgang", "code": "123456" }));
    w.service.login_confirm(attempt).await.unwrap();
    assert!(w.service.state().await.unwrap().account.is_some());
}

#[tokio::test]
async fn second_step_authenticator_app() {
    second_step_with_code("totp", "totp", SecondWay::App).await;
}

#[tokio::test]
async fn second_step_password() {
    let w = World::new("password").await;
    w.on("POST", "/anmeldung/bot", second("bot_passwort", json!({}))).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    assert!(matches!(login.step, LoginStep::Second { way: SecondWay::Password, .. }));
    let wrong = w.service.login_second(&login.attempt_id, &Secret::new("")).await.unwrap_err();
    assert_eq!(wrong, DarkbotError::PasswordWrong);
    w.once("POST", "/anmeldung/bot/passwort", refuse(401, "zugangsdaten_falsch")).await;
    let wrong = w.service.login_second(&login.attempt_id, &Secret::new("falsch")).await.unwrap_err();
    assert_eq!(wrong, DarkbotError::PasswordWrong);
    let locked = json!({ "ok": false, "fehler": { "code": "gebremst", "text": "…", "wiederInS": 900 } });
    w.once("POST", "/anmeldung/bot/passwort", ResponseTemplate::new(429).set_body_json(locked)).await;
    let wait = w.service.login_second(&login.attempt_id, &Secret::new("noch falsch")).await.unwrap_err();
    assert_eq!(wait, DarkbotError::RateLimited { retry_after: Some(900) });
    w.on("POST", "/anmeldung/bot/passwort", issued(1, json!({}))).await;
    // Leerzeichen gehören zum Passwort.
    let next = w.service.login_second(&login.attempt_id, &Secret::new(" mond licht ")).await.unwrap();
    assert!(matches!(next.step, LoginStep::Confirm { .. }));
    let sent = w.bodies("/anmeldung/bot/passwort").await;
    assert_eq!(sent.last().unwrap(), &json!({ "vorgang": "dbv_vorgang", "passwort": " mond licht " }));
}

#[tokio::test]
async fn the_password_step_also_follows_the_browser() {
    let w = World::new("browser-second").await;
    mount_qr(&w, &w.api.uri()).await;
    w.on("POST", "/anmeldung/qr/status", second("bot_passwort", json!({ "status": "verbunden" }))).await;
    w.on("POST", "/anmeldung/bot/passwort", issued(1, json!({}))).await;
    let started = w.service.login_browser(|_| Ok(())).await.unwrap();
    let (steps, on_step) = recorder();
    let (service, attempt) = (w.service.clone(), started.attempt_id.clone());
    let waiting = tokio::spawn(async move { service.login_wait(&attempt, &on_step).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(matches!(steps.lock().unwrap().as_slice(), [LoginStep::Second { way: SecondWay::Password, .. }]));
    // Mit dem richtigen Passwort hört auch das Warten auf.
    w.service.login_second(&started.attempt_id, &Secret::new("mond licht")).await.unwrap();
    assert_eq!(waiting.await.unwrap(), Ok(()));
}

/// Zweite Schritte, bei denen nur der Nutzer dran ist.
fn by_hand() -> [(&'static str, Value, &'static str); 3] {
    let mail = json!({ "pruefzahl": null, "kanaele": { "email": true, "freigabe": false } });
    [
        ("bot_passwort", json!({}), "/anmeldung/bot/passwort"),
        ("totp", json!({}), "/anmeldung/zweiter-faktor"),
        ("geraet", mail, "/anmeldung/zweiter-faktor"),
    ]
}

#[tokio::test]
async fn a_second_step_nobody_answers_ends_by_itself() {
    for (way, extra, _) in by_hand() {
        let w = World::new(&format!("idle-{way}")).await;
        w.on("POST", "/anmeldung/bot", second(way, extra)).await;
        let login = w.service.login_code(CODE, true).await.unwrap();
        assert!(login.step.waits(), "{way}: jemand muss auf die Zeit achten");
        let (service, attempt) = (w.service.clone(), login.attempt_id.clone());
        let waiting = tokio::spawn(async move { service.login_wait(&attempt, &|u| panic!("unerwartet: {u:?}")).await });
        w.clock.store(NOW + 599, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert!(!waiting.is_finished() && w.service.state().await.unwrap().login.is_some(), "{way}: noch gilt er");
        w.clock.store(NOW + 600, Ordering::SeqCst);
        assert_eq!(waiting.await.unwrap(), Err(DarkbotError::LoginExpired), "{way}");
        assert_eq!(w.service.state().await.unwrap().login, None);
        let asked = w.api.received_requests().await.unwrap().len();
        assert_eq!(asked, 1, "{way}: DarkBot wird dafür nicht gefragt");
    }
}

#[tokio::test]
async fn after_the_time_is_up_no_password_and_no_code_is_sent() {
    for (way, extra, route) in by_hand() {
        let w = World::new(&format!("late-{way}")).await;
        w.on("POST", "/anmeldung/bot", second(way, extra)).await;
        w.on("POST", route, issued(1, json!({}))).await;
        let login = w.service.login_code(CODE, true).await.unwrap();
        w.clock.store(NOW + 600, Ordering::SeqCst);
        let e = w.service.login_second(&login.attempt_id, &Secret::new("mond licht")).await.unwrap_err();
        assert_eq!(e, DarkbotError::LoginExpired, "{way}");
        assert_eq!(w.count(route).await, 0, "{way}");
        assert_eq!(w.service.state().await.unwrap().login, None, "der Versuch ist vorbei");
    }
}

#[tokio::test]
async fn too_many_wrong_codes_end_the_attempt() {
    let w = World::new("too-many").await;
    w.on("POST", "/anmeldung/bot", second("totp", json!({}))).await;
    let reason = "Zu viele falsche Codes. Bitte melde dich neu an.";
    w.on("POST", "/anmeldung/zweiter-faktor", refuse_saying(401, "nicht_angemeldet", reason)).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    let e = w.service.login_second(&login.attempt_id, &Secret::new("000000")).await.unwrap_err();
    assert_eq!(e, DarkbotError::LoginRejected { notice: Some(reason.into()) }, "nicht „abgelaufen“");
    assert_eq!(w.service.state().await.unwrap().login, None);
    let e = w.service.login_second(&login.attempt_id, &Secret::new("000000")).await.unwrap_err();
    assert_eq!(e, DarkbotError::Cancelled, "diesen Versuch gibt es nicht mehr");
}

#[tokio::test]
async fn a_second_step_darkbot_no_longer_knows_has_expired() {
    // So sagen es `/anmeldung/bot/passwort` und `/anmeldung/zweiter-faktor`.
    for (way, route, reason) in [
        ("bot_passwort", "/anmeldung/bot/passwort", "Die Anmeldung ist abgelaufen."),
        ("totp", "/anmeldung/zweiter-faktor", "Die Anmeldung ist abgelaufen. Bitte melde dich neu an."),
        ("totp", "/anmeldung/zweiter-faktor", "Bitte melde dich an."),
    ] {
        let w = World::new("unknown-ticket").await;
        w.on("POST", "/anmeldung/bot", second(way, json!({}))).await;
        w.on("POST", route, refuse_saying(401, "nicht_angemeldet", reason)).await;
        let login = w.service.login_code(CODE, true).await.unwrap();
        let e = w.service.login_second(&login.attempt_id, &Secret::new("123456")).await.unwrap_err();
        assert_eq!(e, DarkbotError::LoginExpired, "{reason}");
        assert_eq!(w.service.state().await.unwrap().login, None);
    }
}

fn new_device() -> ResponseTemplate {
    second("geraet", json!({ "pruefzahl": "17", "kanaele": { "email": true, "freigabe": true } }))
}

#[tokio::test]
async fn new_device_approved_on_a_known_one() {
    let w = World::new("approval").await;
    w.on("POST", "/anmeldung/bot", new_device()).await;
    w.once("POST", "/anmeldung/freigabe", ok(json!({ "ok": true, "status": "wartet" }))).await;
    w.on("POST", "/anmeldung/freigabe", issued(1, json!({}))).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    assert_eq!(
        login.step,
        LoginStep::Second {
            way: SecondWay::Device,
            expires_at: NOW + 600,
            number: Some("17".into()),
            mail: true,
            approval: true
        }
    );
    assert!(login.step.waits());
    let (steps, on_step) = recorder();
    w.service.login_wait(&login.attempt_id, &on_step).await.unwrap();
    assert!(matches!(steps.lock().unwrap().as_slice(), [LoginStep::Confirm { .. }]));
    assert_eq!(w.bodies("/anmeldung/freigabe").await[0], json!({ "vorgang": "dbv_vorgang" }));
    // Wer jetzt noch den Code aus der Mail eintippt, bekommt den Stand statt eines Fehlers.
    let late = w.service.login_second(&login.attempt_id, &Secret::new("123456")).await.unwrap();
    assert!(matches!(late.step, LoginStep::Confirm { .. }));
    assert_eq!(w.count("/anmeldung/zweiter-faktor").await, 0);
}

#[tokio::test]
async fn new_device_with_the_code_from_the_mail_while_waiting_for_approval() {
    let w = World::new("mail-code").await;
    w.on("POST", "/anmeldung/bot", new_device()).await;
    w.on("POST", "/anmeldung/freigabe", ok(json!({ "ok": true, "status": "wartet" }))).await;
    w.on("POST", "/anmeldung/zweiter-faktor", issued(1, json!({}))).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    let (service, attempt) = (w.service.clone(), login.attempt_id.clone());
    let waiting = tokio::spawn(async move { service.login_wait(&attempt, &|u| panic!("unerwartet: {u:?}")).await });
    tokio::time::sleep(Duration::from_millis(60)).await;
    let next = w.service.login_second(&login.attempt_id, &Secret::new("123456")).await.unwrap();
    assert!(matches!(next.step, LoginStep::Confirm { .. }));
    // Das Warten endet still, obwohl DarkBot den Vorgang jetzt nicht mehr kennt.
    assert_eq!(waiting.await.unwrap(), Ok(()));
    w.service.login_confirm(&login.attempt_id).await.unwrap();
}

#[tokio::test]
async fn new_device_declined_on_the_known_one() {
    let w = World::new("declined").await;
    w.on("POST", "/anmeldung/bot", new_device()).await;
    let reason = "Die Anmeldung ist abgelaufen oder wurde abgelehnt. Bitte melde dich neu an.";
    w.on("POST", "/anmeldung/freigabe", refuse_saying(401, "nicht_angemeldet", reason)).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    let (_, on_step) = recorder();
    let e = w.service.login_wait(&login.attempt_id, &on_step).await.unwrap_err();
    assert_eq!(e, DarkbotError::LoginExpired);
}

#[tokio::test]
async fn a_second_step_the_launcher_does_not_know_is_named_and_ends_the_attempt() {
    let nowhere = json!({ "pruefzahl": null, "kanaele": { "email": false, "freigabe": false } });
    // `darkbot`: den Code im Chat gibt es nur bei der Anmeldung mit Passwort, die der Launcher nicht hat.
    for (way, extra) in [("fingerabdruck", json!({})), ("darkbot", json!({})), ("geraet", nowhere)] {
        let w = World::new(&format!("unknown-{way}")).await;
        w.on("POST", "/anmeldung/bot", second(way, extra.clone())).await;
        assert_eq!(w.service.login_code(CODE, true).await.unwrap_err(), DarkbotError::SecondStepUnknown, "{way}");
        assert_eq!(w.service.state().await.unwrap().login, None);

        mount_qr(&w, &w.api.uri()).await;
        w.on("POST", "/anmeldung/qr/status", second(way, extra)).await;
        let started = w.service.login_browser(|_| Ok(())).await.unwrap();
        let (steps, on_step) = recorder();
        let e = w.service.login_wait(&started.attempt_id, &on_step).await.unwrap_err();
        assert_eq!(e, DarkbotError::SecondStepUnknown, "{way}");
        assert!(steps.lock().unwrap().is_empty(), "kein leeres Formular");
        assert_eq!(w.service.state().await.unwrap().login, None);
    }
}

#[tokio::test]
async fn no_that_is_not_me() {
    let w = World::new("not-me").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({}))).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    assert!(w.service.login_cancel(Some(&login.attempt_id)).await.confirmed);
    assert_eq!(w.bearers("/abmeldung").await, [access(1)], "die Sitzung endet auch beim Server");
    let state = w.service.state().await.unwrap();
    assert!(state.account.is_none() && state.login.is_none() && state.signed_out.is_none());
    assert!(w.store.0.is_empty());
    assert!(!w.files().contains("Nyx"));
    assert_eq!(w.service.login_confirm(&login.attempt_id).await.unwrap_err(), DarkbotError::Cancelled);
}

#[tokio::test]
async fn a_no_that_does_not_reach_darkbot_is_told() {
    let w = World::new("unheard-no").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({}))).await;
    w.on("POST", "/abmeldung", ResponseTemplate::new(502)).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    assert!(!w.service.login_cancel(Some(&login.attempt_id)).await.confirmed);
    assert_eq!(w.service.state().await.unwrap().login, None, "hier ist trotzdem Schluss");
    assert!(w.store.0.is_empty());
    assert!(w.service.login_cancel(None).await.confirmed, "jetzt gibt es nichts mehr zu beenden");
}

#[tokio::test]
async fn saying_no_after_a_long_break_still_ends_the_session() {
    let w = World::new("late-no").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({}))).await;
    w.once("POST", "/abmeldung", refuse(401, "token_abgelaufen")).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    w.on("POST", "/sitzung/erneuern", renewed(2)).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    w.service.login_cancel(Some(&login.attempt_id)).await;
    assert_eq!(w.bearers("/abmeldung").await, [access(1), access(2)]);
}

#[tokio::test]
async fn cancelling_while_waiting_for_the_browser() {
    let w = World::new("cancel").await;
    mount_qr(&w, &w.api.uri()).await;
    w.on("POST", "/anmeldung/qr/status", ok(json!({ "ok": true, "status": "offen" }))).await;
    let started = w.service.login_browser(|_| Ok(())).await.unwrap();
    let (service, attempt) = (w.service.clone(), started.attempt_id.clone());
    let waiting = tokio::spawn(async move { service.login_wait(&attempt, &|_| {}).await });
    tokio::time::sleep(Duration::from_millis(40)).await;
    assert!(w.service.login_cancel(Some(&started.attempt_id)).await.confirmed, "noch gab es keine Sitzung");
    assert_eq!(waiting.await.unwrap(), Err(DarkbotError::Cancelled));
    assert_eq!(w.service.state().await.unwrap().login, None);
    let asked = w.count("/anmeldung/qr/status").await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(w.count("/anmeldung/qr/status").await, asked, "danach fragt niemand mehr nach");
}

#[tokio::test]
async fn cancelling_while_darkbot_is_asked_for_the_page() {
    let w = World::new("cancel-page").await;
    w.on("GET", PAGE, ResponseTemplate::new(200).set_delay(Duration::from_secs(30))).await;
    mount_qr(&w, &w.api.uri()).await;
    let service = w.service.clone();
    let starting = tokio::spawn(async move { service.login_browser(no_browser).await });
    tokio::time::sleep(Duration::from_millis(60)).await;
    w.service.login_cancel(None).await;
    assert_eq!(starting.await.unwrap(), Err(DarkbotError::Cancelled));
}

#[tokio::test]
async fn a_session_that_arrives_after_cancelling_is_ended_again() {
    let w = World::new("late-session").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({})).set_delay(Duration::from_millis(300))).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    let service = w.service.clone();
    let signing_in = tokio::spawn(async move { service.login_code(CODE, true).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    // Der nächste Versuch ersetzt den laufenden, dessen Antwort noch unterwegs ist.
    w.once("POST", "/anmeldung/bot", refuse(400, "code_falsch")).await;
    assert_eq!(w.service.login_code(CODE, true).await.unwrap_err(), DarkbotError::CodeWrong);
    assert_eq!(signing_in.await.unwrap().unwrap_err(), DarkbotError::Cancelled);
    for _ in 0..50 {
        if w.count("/abmeldung").await > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(w.bearers("/abmeldung").await, [access(1)]);
    assert!(w.store.0.is_empty());
}

#[tokio::test]
async fn closing_the_dialog_while_the_code_is_being_checked() {
    let w = World::new("dialog-closed").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({})).set_delay(Duration::from_millis(300))).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    let service = w.service.clone();
    let signing_in = tokio::spawn(async move { service.login_code(CODE, true).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    w.service.login_cancel(Some("ein anderer Versuch")).await;
    // Die Oberfläche kennt die ID noch nicht: Sie bricht ab, was gerade läuft.
    w.service.login_cancel(None).await;
    assert_eq!(w.bearers("/abmeldung").await, [access(1)], "erst wenn die Sitzung beendet ist, geht es weiter");
    assert_eq!(signing_in.await.unwrap().unwrap_err(), DarkbotError::Cancelled);
    assert_eq!(w.service.state().await.unwrap().login, None);
}

#[tokio::test]
async fn an_unreadable_account_does_not_leave_a_session_behind() {
    let w = World::new("unreadable").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({ "konto": { "benutzername": 7 } }))).await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    let e = w.service.login_code(CODE, true).await.unwrap_err();
    assert_eq!(e, DarkbotError::Unexpected("konto".into()));
    assert_eq!(w.bearers("/abmeldung").await, [access(1)]);
}

#[tokio::test]
async fn a_locked_keychain_keeps_the_question_open() {
    let w = World::new("locked-keychain").await;
    w.on("POST", "/anmeldung/bot", issued(1, json!({}))).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    *w.store.0.fail_after_sets.lock().unwrap() = Some(0);
    let e = w.service.login_confirm(&login.attempt_id).await.unwrap_err();
    assert_eq!(e.code(), "KEYCHAIN_UNAVAILABLE");
    let state = w.service.state().await.unwrap();
    assert!(state.account.is_none() && state.login.is_some(), "nichts halb gespeichert, die Frage bleibt stehen");
    *w.store.0.fail_after_sets.lock().unwrap() = None;
    w.service.login_confirm(&login.attempt_id).await.unwrap();
    assert!(w.service.state().await.unwrap().account.is_some());
}

#[tokio::test]
async fn signing_in_again_replaces_the_old_session() {
    let w = World::new("again").await;
    w.on("POST", "/abmeldung", ok(json!({ "ok": true }))).await;
    w.sign_in(1).await;
    w.sign_in(2).await;
    assert_eq!(saved_token(&w), Some(Secret::new(refresh(2))));
    assert_eq!(w.store.0.len(), 1, "das alte Token ist weg");
    for _ in 0..50 {
        if w.count("/abmeldung").await > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(w.bearers("/abmeldung").await, [access(1)]);
}

#[tokio::test]
async fn secrets_appear_in_no_file_and_no_output() {
    let w = World::new("secrets").await;
    let secrets = ["dbz_", "dbe_", "dbv_", "dbg_", "ABCD-EFGH", "ABCDEFGH", "123456"];
    let clean = |what: &str, text: String| {
        for s in secrets {
            assert!(!text.contains(s), "{s} in {what}: {text}");
        }
    };
    mount_qr(&w, &w.api.uri()).await;
    let started = w.service.login_browser(|_| Ok(())).await.unwrap();
    clean("Browser", format!("{started:?} {}", serde_json::to_string(&started).unwrap()));
    w.on("POST", "/anmeldung/bot", new_device()).await;
    w.once("POST", "/anmeldung/zweiter-faktor", refuse(400, "code_falsch")).await;
    w.on("POST", "/anmeldung/zweiter-faktor", issued(1, json!({}))).await;
    let login = w.service.login_code(CODE, true).await.unwrap();
    clean("Schritt", format!("{login:?} {}", serde_json::to_string(&login).unwrap()));
    let code = Secret::new("123456");
    let e = w.service.login_second(&login.attempt_id, &code).await.unwrap_err();
    let problem = dbl_darkbot::Problem::from(e.clone());
    clean("Fehler", format!("{e:?} {e} {problem:?} {}", serde_json::to_string(&problem).unwrap()));
    let login = w.service.login_second(&login.attempt_id, &code).await.unwrap();
    clean("Bestätigen", format!("{login:?} {}", serde_json::to_string(&login).unwrap()));
    w.service.login_confirm(&login.attempt_id).await.unwrap();
    clean("Datei nach dem Ja", w.files());

    w.on("GET", "/ich", ok(json!({ "ok": true, "konto": konto(json!({})), "sitzungId": "x" }))).await;
    let overview = w.service.overview().await;
    clean("Übersicht", format!("{overview:?} {}", serde_json::to_string(&overview).unwrap()));
    let state = w.service.state().await.unwrap();
    clean("Stand", format!("{state:?} {}", serde_json::to_string(&state).unwrap()));
    let files = w.files();
    assert!(files.contains("Nyx") && files.contains("deviceId"));
    clean("Datei nach der Übersicht", files);
}

#[tokio::test]
async fn the_file_holds_only_harmless_data() {
    let w = World::new("file").await;
    w.sign_in(1).await;
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&w.path).unwrap()).unwrap();
    let mut keys: Vec<&String> = v["account"].as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["darkbotId", "id", "inKeychain", "name", "signedInAt", "username"]);
    assert_eq!(v["format"], 1);
}
