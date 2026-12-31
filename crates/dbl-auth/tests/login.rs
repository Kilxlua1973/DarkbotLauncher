//! The whole login against a local mock of Microsoft, Xbox and Minecraft: no real
//! accounts, no internet.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use dbl_auth::accounts::AccountsFile;
use dbl_auth::store::{AnyStore, MemoryStore, TokenStore};
use dbl_auth::wardrobe::Change;
use dbl_auth::{AccountService, AuthClient, AuthError, AuthResult, CancelToken, LoginEvent, Secret, Step, XboxProblem};
use dbl_core::account::{AccountStatus, SkinModel, TokenKind};
use serde_json::json;
use wiremock::matchers::{body_json, body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const UUID: &str = "069a79f444e94726a5befca90e38aaf5";
const NOW: i64 = 1_800_000_000;

fn mc_token() -> String {
    // JWT-like token whose payload carries an xuid claim.
    format!("eyJhbGciOiJIUzI1NiJ9.{}.sig-mc-access", URL_SAFE_NO_PAD.encode(br#"{"xuid":"2535412345678901"}"#))
}

/// Mounts every service so that a login succeeds. Each step can be replaced by a mock
/// with higher priority in a test.
async fn mount_happy(s: &MockServer) {
    let ok = |b: serde_json::Value| ResponseTemplate::new(200).set_body_json(b);
    for grant in ["authorization_code", "refresh_token", "device_code"] {
        Mock::given(method("POST"))
            .and(path("/ms/token"))
            .and(body_string_contains(grant))
            .respond_with(ok(json!({ "token_type": "Bearer", "expires_in": 3600, "access_token": "ms-access", "refresh_token": "ms-refresh-NEW" })))
            .with_priority(5)
            .mount(s)
            .await;
    }
    Mock::given(path("/ms/devicecode"))
        .respond_with(ok(json!({ "device_code": "DEV-SECRET", "user_code": "ABCD-EFGH", "verification_uri": "https://www.microsoft.com/link", "expires_in": 900, "interval": 1 })))
        .with_priority(5)
        .mount(s)
        .await;
    Mock::given(path("/xbl/user/authenticate"))
        .respond_with(ok(json!({ "Token": "xbl-token", "DisplayClaims": { "xui": [{ "uhs": "UHS42" }] } })))
        .with_priority(5)
        .mount(s)
        .await;
    Mock::given(path("/xsts/authorize"))
        .respond_with(ok(json!({ "Token": "xsts-token", "DisplayClaims": { "xui": [{ "uhs": "UHS42" }] } })))
        .with_priority(5)
        .mount(s)
        .await;
    Mock::given(path("/mc/authentication/login_with_xbox"))
        .and(body_string_contains("XBL3.0 x=UHS42;xsts-token"))
        .respond_with(ok(json!({ "username": "NOT-THE-NAME", "access_token": mc_token(), "token_type": "Bearer", "expires_in": 86400 })))
        .with_priority(5)
        .mount(s)
        .await;
    Mock::given(path("/mc/minecraft/profile"))
        .respond_with(ok(json!({ "id": UUID, "name": "DB_Tester",
            "skins": [{ "id": "1", "state": "ACTIVE", "url": "http://textures.minecraft.net/texture/abc", "variant": "SLIM" }],
            "capes": [] })))
        .with_priority(5)
        .mount(s)
        .await;
    Mock::given(path("/mc/entitlements/mcstore"))
        .respond_with(ok(json!({ "items": [{ "name": "product_minecraft" }, { "name": "game_minecraft" }] })))
        .with_priority(5)
        .mount(s)
        .await;
}

async fn server() -> MockServer {
    let s = MockServer::start().await;
    mount_happy(&s).await;
    s
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dbl-login-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d.join("accounts.json")
}

fn service(s: &MockServer, name: &str) -> (Arc<AccountService<MemoryStore>>, PathBuf) {
    let p = temp(name);
    (Arc::new(start(s, &p, MemoryStore::default())), p)
}

/// The launcher starts: accounts from the file, tokens from `store`.
fn start<T: TokenStore>(s: &MockServer, p: &Path, store: T) -> AccountService<T> {
    AccountService::with_clock(AuthClient::for_tests(&s.uri()).unwrap(), store, p.to_path_buf(), Arc::new(|| NOW))
}

/// What the launcher uses while `keychain` stays locked until `open` is true.
fn locked(keychain: Arc<MemoryStore>, open: Arc<AtomicBool>) -> Arc<AnyStore> {
    let locked = || AuthError::KeychainUnavailable("gesperrt".into());
    Arc::new(AnyStore::open(keychain, move || open.load(Ordering::SeqCst).then_some(()).ok_or_else(locked)))
}

/// Opens the "browser": answers the redirect like Microsoft would.
fn fake_browser(code: &'static str) -> impl FnOnce(&str) -> Result<(), String> {
    move |authorize: &str| {
        let url = url::Url::parse(authorize).unwrap();
        let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        let target = format!("{}/?code={code}&state={}", q["redirect_uri"], q["state"]);
        tokio::spawn(async move {
            let _ = reqwest::get(target.replace("localhost", "127.0.0.1")).await;
        });
        Ok(())
    }
}

fn recorder() -> (Arc<Mutex<Vec<LoginEvent>>>, impl Fn(LoginEvent) + Send + Sync) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let e2 = events.clone();
    (events, move |e| e2.lock().unwrap().push(e))
}

/// Puts an account with a stale Minecraft token into the service, as after an earlier login.
async fn seeded(s: &MockServer, name: &str) -> (Arc<AccountService<MemoryStore>>, PathBuf, String) {
    let (svc, p) = service(s, name);
    let (_, on_event) = recorder();
    let acc = svc.login_browser(&CancelToken::new(), &on_event, fake_browser("M.first")).await.unwrap();
    // make the stored Minecraft token stale so the next session() must refresh
    let mut f = AccountsFile::load(&p, NOW).unwrap();
    f.get_mut(&acc.id).unwrap().token_expires_at = Some(NOW + 60);
    f.save(&p).unwrap();
    (svc, p, acc.id)
}

fn cleanup(p: &std::path::Path) {
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[tokio::test]
async fn full_browser_login() {
    let s = server().await;
    let (svc, p) = service(&s, "browser");
    let (events, on_event) = recorder();
    let acc = svc.login_browser(&CancelToken::new(), &on_event, fake_browser("M.code123")).await.unwrap();

    assert_eq!((acc.mc_uuid.as_str(), acc.name.as_str()), (UUID, "DB_Tester"));
    assert_eq!(acc.skin_url.as_deref(), Some("https://textures.minecraft.net/texture/abc"));
    assert_eq!(acc.skin_model, SkinModel::Slim);
    assert_eq!(acc.token_expires_at, Some(NOW + 86400));
    assert_eq!(acc.last_verified_at, Some(NOW));
    let steps: Vec<Step> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| if let LoginEvent::Step(s) = e { Some(*s) } else { None })
        .collect();
    assert_eq!(steps, [Step::WaitingForBrowser, Step::XboxLive, Step::Minecraft, Step::Profile]);
    assert!(
        matches!(&events.lock().unwrap()[0], LoginEvent::AuthorizeUrl(u) if u.contains("code_challenge_method=S256"))
    );

    let summaries = svc.summaries().await.unwrap();
    assert_eq!(summaries.len(), 1);
    assert!(summaries[0].active && summaries[0].can_play_offline);
    let file = std::fs::read_to_string(&p).unwrap();
    assert!(!file.contains("ms-refresh") && !file.contains("sig-mc-access"), "keine Tokens in der Datei");

    // the code was exchanged with PKCE and the exact redirect URI
    let reqs = s.received_requests().await.unwrap();
    let token_req = reqs.iter().find(|r| r.url.path() == "/ms/token").unwrap();
    let body = String::from_utf8_lossy(&token_req.body);
    assert!(
        body.contains("grant_type=authorization_code")
            && body.contains("code=M.code123")
            && body.contains("code_verifier=")
    );
    assert!(body.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"));
    assert!(!body.contains("client_secret"));
    assert!(token_req.headers.get("origin").is_none());
    assert_eq!(token_req.headers.get("content-type").unwrap(), "application/x-www-form-urlencoded");

    // the session uses the saved token without network and carries the xuid
    let session = svc.session(&acc.id).await.unwrap();
    assert_eq!(session.xuid.as_deref(), Some("2535412345678901"));
    assert!(!format!("{session:?}").contains("sig-mc-access"), "Debug zeigt keine Tokens");
    cleanup(&p);
}

#[tokio::test]
async fn second_login_with_same_uuid_updates_the_account() {
    let s = server().await;
    let (svc, p) = service(&s, "again");
    let (_, on_event) = recorder();
    let a = svc.login_browser(&CancelToken::new(), &on_event, fake_browser("M.one")).await.unwrap();
    let b = svc.login_browser(&CancelToken::new(), &on_event, fake_browser("M.two")).await.unwrap();
    assert_eq!(a.id, b.id);
    assert_eq!(svc.summaries().await.unwrap().len(), 1);
    cleanup(&p);
}

#[tokio::test]
async fn full_device_code_login() {
    let s = server().await;
    // first poll: still waiting, then success (higher priority wins while it lasts)
    Mock::given(path("/ms/token"))
        .and(body_string_contains("device_code"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "error": "authorization_pending" })))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "device");
    let cancel = CancelToken::new();
    let d = svc.login_device_start(&cancel).await.unwrap();
    assert_eq!(d.user_code, "ABCD-EFGH");
    assert!(!format!("{d:?}").contains("DEV-SECRET"), "device_code wird nie ausgegeben");
    let (events, on_event) = recorder();
    let acc = svc.login_device_finish(&d, &cancel, &on_event).await.unwrap();
    assert_eq!(acc.name, "DB_Tester");
    assert_eq!(events.lock().unwrap()[0], LoginEvent::Step(Step::WaitingForCode));
    cleanup(&p);
}

#[tokio::test]
async fn device_code_cancel_stops_polling() {
    let s = server().await;
    Mock::given(path("/ms/token"))
        .and(body_string_contains("device_code"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "error": "authorization_pending" })))
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "device-cancel");
    let cancel = CancelToken::new();
    let d = svc.login_device_start(&cancel).await.unwrap();
    let c = cancel.clone();
    let svc2 = svc.clone();
    let run = tokio::spawn(async move { svc2.login_device_finish(&d, &c, &|_| {}).await });
    tokio::time::sleep(Duration::from_millis(30)).await;
    cancel.cancel();
    assert_eq!(run.await.unwrap().unwrap_err(), AuthError::LoginCancelled);
    // a request already on its way may still arrive; after that nothing new may come
    tokio::time::sleep(Duration::from_millis(50)).await;
    let polls = s.received_requests().await.unwrap().iter().filter(|r| r.url.path() == "/ms/token").count();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let later = s.received_requests().await.unwrap().iter().filter(|r| r.url.path() == "/ms/token").count();
    assert_eq!(polls, later, "nach dem Abbrechen wird nicht mehr gefragt");
    assert!(svc.summaries().await.unwrap().is_empty());
    cleanup(&p);
}

#[tokio::test]
async fn refresh_with_and_without_new_refresh_token() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "refresh").await;
    let session = svc.session(&id).await.unwrap();
    assert_eq!(session.account.token_expires_at, Some(NOW + 86400));
    // Now Microsoft answers without a new refresh token: the old one stays
    let mut f = AccountsFile::load(&p, NOW).unwrap();
    f.get_mut(&id).unwrap().token_expires_at = Some(NOW);
    f.save(&p).unwrap();
    Mock::given(path("/ms/token"))
        .and(body_string_contains("refresh_token"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "expires_in": 3600, "access_token": "ms-access" })),
        )
        .with_priority(1)
        .mount(&s)
        .await;
    assert!(svc.session(&id).await.is_ok());
    let last = s.received_requests().await.unwrap().into_iter().filter(|r| r.url.path() == "/ms/token").last().unwrap();
    assert!(String::from_utf8_lossy(&last.body).contains("refresh_token=ms-refresh-NEW"));
    cleanup(&p);
}

#[tokio::test]
async fn new_refresh_token_is_saved_even_if_xbox_fails_afterwards() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "rotation").await;
    Mock::given(path("/ms/token"))
        .and(body_string_contains("refresh_token"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({ "expires_in": 3600, "access_token": "a", "refresh_token": "ms-refresh-ROTATED" }),
            ),
        )
        .with_priority(1)
        .mount(&s)
        .await;
    Mock::given(path("/xbl/user/authenticate"))
        .respond_with(ResponseTemplate::new(400))
        .with_priority(1)
        .mount(&s)
        .await;
    assert!(svc.session(&id).await.is_err());
    s.reset().await;
    mount_happy(&s).await;
    assert!(svc.session(&id).await.is_ok());
    let last = s.received_requests().await.unwrap().into_iter().find(|r| r.url.path() == "/ms/token").unwrap();
    assert!(String::from_utf8_lossy(&last.body).contains("refresh_token=ms-refresh-ROTATED"));
    cleanup(&p);
}

#[tokio::test]
async fn ten_simultaneous_requests_cause_exactly_one_refresh() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "parallel").await;
    s.reset().await;
    mount_happy(&s).await;
    Mock::given(path("/ms/token"))
        .and(body_string_contains("refresh_token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "expires_in": 3600, "access_token": "ms-access", "refresh_token": "rt2" }))
                .set_delay(Duration::from_millis(100)),
        )
        .expect(1)
        .with_priority(1)
        .mount(&s)
        .await;
    let handles: Vec<_> = (0..10)
        .map(|_| {
            let (svc, id) = (svc.clone(), id.clone());
            tokio::spawn(async move { svc.session(&id).await })
        })
        .collect();
    for h in handles {
        assert!(h.await.unwrap().is_ok());
    }
    s.verify().await;
    cleanup(&p);
}

#[tokio::test]
async fn invalid_grant_needs_login_but_keeps_the_account() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "invalid-grant").await;
    Mock::given(path("/ms/token"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({ "error": "invalid_grant", "error_description": "AADSTS70000" })),
        )
        .with_priority(1)
        .mount(&s)
        .await;
    assert_eq!(svc.session(&id).await.unwrap_err(), AuthError::SessionExpired);
    let list = svc.summaries().await.unwrap();
    assert_eq!(list.len(), 1, "Konto bleibt");
    assert_eq!(list[0].status, AccountStatus::NeedsLogin);
    assert!(!list[0].can_play_offline);
    // no offline start after invalid_grant
    assert_eq!(svc.launch_session(&id, true).await.unwrap_err(), AuthError::SessionExpired);
    cleanup(&p);
}

/// Every failure kind at every step of a refresh: clear code, and the player is never
/// signed out by a temporary problem.
#[tokio::test]
async fn failures_at_every_step() {
    let steps = [
        "/ms/token",
        "/xbl/user/authenticate",
        "/xsts/authorize",
        "/mc/authentication/login_with_xbox",
        "/mc/minecraft/profile",
    ];
    let kinds: [(&str, ResponseTemplate, &str); 4] = [
        ("429", ResponseTemplate::new(429), "RATE_LIMITED"),
        ("500", ResponseTemplate::new(500), "SERVICE_UNAVAILABLE"),
        ("timeout", ResponseTemplate::new(200).set_delay(Duration::from_secs(3)), "NETWORK_OFFLINE"),
        ("json", ResponseTemplate::new(200).set_body_string("{kaputt"), "UNEXPECTED_RESPONSE"),
    ];
    for step in steps {
        for (kind, response, code) in &kinds {
            let s = server().await;
            let (svc, p, id) = seeded(&s, &format!("fail-{}-{kind}", step.replace('/', "_"))).await;
            Mock::given(path(step)).respond_with(response.clone()).with_priority(1).mount(&s).await;
            let err = svc.session(&id).await.unwrap_err();
            assert_eq!(err.code(), *code, "{step} / {kind}: {err:?}");
            let acc = svc.summaries().await.unwrap();
            assert_eq!(acc[0].status, AccountStatus::Ready, "{step} / {kind}: nie abmelden");
            if err.is_transient() {
                // offline start is offered for real outages only
                let off = svc.launch_session(&id, true).await.unwrap();
                assert!(off.offline);
                assert_eq!(off.account.name, "DB_Tester");
            }
            cleanup(&p);
        }
    }
}

#[tokio::test]
async fn retry_after_is_respected() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "retry-after").await;
    Mock::given(path("/xbl/user/authenticate"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "1"))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s)
        .await;
    let start = std::time::Instant::now();
    assert!(svc.session(&id).await.is_ok(), "nach kurzem Retry-After klappt es");
    assert!(start.elapsed() >= Duration::from_secs(1));
    Mock::given(path("/xbl/user/authenticate"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "120"))
        .with_priority(1)
        .mount(&s)
        .await;
    let mut f = AccountsFile::load(&p, NOW).unwrap();
    f.get_mut(&id).unwrap().token_expires_at = Some(NOW);
    f.save(&p).unwrap();
    assert_eq!(
        svc.session(&id).await.unwrap_err(),
        AuthError::RateLimited { service: "Xbox Live", retry_after_secs: Some(120) }
    );
    cleanup(&p);
}

#[tokio::test]
async fn app_not_approved_403() {
    let s = server().await;
    Mock::given(path("/mc/authentication/login_with_xbox"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({ "path": "/authentication/login_with_xbox", "errorMessage": "Invalid app registration, see https://aka.ms/AppRegInfo for more information" })))
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "403");
    let err = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap_err();
    assert_eq!(err.code(), "APP_NOT_APPROVED");
    assert!(svc.summaries().await.unwrap().is_empty(), "kein halbes Konto");
    cleanup(&p);
}

#[tokio::test]
async fn ownership_and_profile_table() {
    let cases: [(serde_json::Value, u16, &str); 4] = [
        (json!({ "items": [{ "name": "product_minecraft" }] }), 200, "PROFILE_MISSING"),
        (json!({ "items": [{ "name": "product_game_pass_pc" }] }), 200, "PROFILE_MISSING"),
        (
            json!({ "items": [{ "name": "product_minecraft_bedrock" }, { "name": "game_minecraft_bedrock" }] }),
            200,
            "GAME_NOT_OWNED",
        ),
        (json!({}), 503, "SERVICE_UNAVAILABLE"),
    ];
    for (i, (entitlements, status, code)) in cases.into_iter().enumerate() {
        let s = server().await;
        Mock::given(path("/mc/minecraft/profile"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({ "error": "NOT_FOUND" })))
            .with_priority(1)
            .mount(&s)
            .await;
        Mock::given(path("/mc/entitlements/mcstore"))
            .respond_with(ResponseTemplate::new(status).set_body_json(entitlements))
            .with_priority(1)
            .mount(&s)
            .await;
        let (svc, p) = service(&s, &format!("own-{i}"));
        let err = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap_err();
        assert_eq!(err.code(), code, "Fall {i}");
        cleanup(&p);
    }
}

#[tokio::test]
async fn xbox_errors_and_one_retry_for_2148916262() {
    let s = server().await;
    Mock::given(path("/xsts/authorize"))
        .respond_with(
            ResponseTemplate::new(401).set_body_json(json!({ "Identity": "0", "XErr": 2148916233u64, "Message": "" })),
        )
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "xerr");
    let err = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap_err();
    assert_eq!(err, AuthError::Xbox(XboxProblem::NoXboxProfile));
    cleanup(&p);

    let s = server().await;
    Mock::given(path("/xsts/authorize"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "XErr": 2148916262u64 })))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "xerr-retry");
    assert!(svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.is_ok(), "einmal neu versucht");
    cleanup(&p);
}

#[tokio::test]
async fn user_hash_mismatch_and_clock_skew() {
    let s = server().await;
    Mock::given(path("/xsts/authorize"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "Token": "x", "DisplayClaims": { "xui": [{ "uhs": "OTHER" }] } })),
        )
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "uhs");
    let err = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap_err();
    assert_eq!(err.code(), "UNEXPECTED_RESPONSE");
    cleanup(&p);

    let s = server().await;
    Mock::given(path("/xbl/user/authenticate"))
        .respond_with(ResponseTemplate::new(401).insert_header("date", "Thu, 01 Jan 2026 00:00:00 GMT"))
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "clock");
    let err = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap_err();
    assert_eq!(err, AuthError::ClockSkew);
    cleanup(&p);
}

/// Cancelling at every step: no open port, no half-saved account, no tokens.
#[tokio::test]
async fn cancel_at_every_step_leaves_nothing_behind() {
    for (i, slow) in [
        None,
        Some("/ms/token"),
        Some("/xbl/user/authenticate"),
        Some("/mc/authentication/login_with_xbox"),
        Some("/mc/minecraft/profile"),
    ]
    .into_iter()
    .enumerate()
    {
        let s = server().await;
        if let Some(p) = slow {
            Mock::given(path(p))
                .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(10)))
                .with_priority(1)
                .mount(&s)
                .await;
        }
        let (svc, p) = service(&s, &format!("cancel-{i}"));
        let cancel = CancelToken::new();
        let port = Arc::new(Mutex::new(None::<u16>));
        let port2 = port.clone();
        let browser = move |authorize: &str| {
            let url = url::Url::parse(authorize).unwrap();
            let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
            let redirect = url::Url::parse(&q["redirect_uri"]).unwrap();
            *port2.lock().unwrap() = redirect.port();
            if slow.is_some() {
                let target = format!("http://127.0.0.1:{}/?code=M.c&state={}", redirect.port().unwrap(), q["state"]);
                tokio::spawn(async move {
                    let _ = reqwest::get(target).await;
                });
            }
            Ok(())
        };
        let (c, svc2) = (cancel.clone(), svc.clone());
        let run = tokio::spawn(async move { svc2.login_browser(&c, &|_| {}, browser).await });
        tokio::time::sleep(Duration::from_millis(150)).await;
        cancel.cancel();
        assert_eq!(run.await.unwrap().unwrap_err(), AuthError::LoginCancelled, "Schritt {i}");
        let port = port.lock().unwrap().unwrap();
        assert!(tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_err(), "Port offen nach Schritt {i}");
        assert!(svc.summaries().await.unwrap().is_empty(), "halbes Konto nach Schritt {i}");
        cleanup(&p);
    }
}

#[tokio::test]
async fn accounts_per_instance_switching_and_removal() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "instances").await;
    assert_eq!(svc.resolve_launch_account(None).await.unwrap().id, id);
    assert_eq!(svc.resolve_launch_account(Some(&id)).await.unwrap().id, id);
    assert_eq!(svc.resolve_launch_account(Some("gibt-es-nicht")).await.unwrap_err(), AuthError::InstanceAccountMissing);
    assert!(svc.set_active("gibt-es-nicht").await.is_err());

    svc.remove(&id).await.unwrap();
    assert!(svc.summaries().await.unwrap().is_empty());
    assert_eq!(svc.resolve_launch_account(None).await.unwrap_err(), AuthError::NoAccount);
    assert_eq!(svc.resolve_launch_account(Some(&id)).await.unwrap_err(), AuthError::InstanceAccountMissing);
    assert_eq!(svc.session(&id).await.unwrap_err(), AuthError::AccountNotFound);
    cleanup(&p);
}

#[tokio::test]
async fn removed_account_has_no_tokens_left() {
    let s = server().await;
    let p = temp("store");
    let store = Arc::new(MemoryStore::default());
    // share the store with the test through a thin wrapper
    struct Shared(Arc<MemoryStore>);
    impl TokenStore for Shared {
        fn save(&self, a: &str, k: TokenKind, t: &Secret) -> dbl_auth::AuthResult<()> {
            self.0.save(a, k, t)
        }
        fn load(&self, a: &str, k: TokenKind) -> dbl_auth::AuthResult<Option<Secret>> {
            self.0.load(a, k)
        }
        fn delete(&self, a: &str, k: TokenKind) -> dbl_auth::AuthResult<()> {
            self.0.delete(a, k)
        }
    }
    let svc = AccountService::with_clock(
        AuthClient::for_tests(&s.uri()).unwrap(),
        Shared(store.clone()),
        p.clone(),
        Arc::new(|| NOW),
    );
    let acc = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap();
    assert!(!store.0.is_empty());
    svc.remove(&acc.id).await.unwrap();
    assert!(store.0.is_empty(), "alle Keychain-Einträge weg");
    cleanup(&p);
}

#[tokio::test]
async fn browser_that_does_not_open_keeps_the_login_waiting() {
    let s = server().await;
    let (svc, p) = service(&s, "no-browser");
    let (events, on_event) = recorder();
    let cancel = CancelToken::new();
    let c = cancel.clone();
    let svc2 = svc.clone();
    let on_event = Arc::new(on_event);
    let oe = on_event.clone();
    let run = tokio::spawn(async move { svc2.login_browser(&c, &*oe, |_| Err("kein Browser".into())).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(events.lock().unwrap().contains(&LoginEvent::BrowserOpenFailed));
    assert!(!run.is_finished(), "wartet weiter (Link kopieren)");
    cancel.cancel();
    assert_eq!(run.await.unwrap().unwrap_err(), AuthError::LoginCancelled);
    cleanup(&p);
}

#[tokio::test]
async fn header_checks_on_the_xbox_and_minecraft_calls() {
    let s = server().await;
    Mock::given(path("/xbl/user/authenticate"))
        .and(header("accept", "application/json"))
        .and(header("content-type", "application/json"))
        .and(body_string_contains("\"RpsTicket\":\"d=ms-access\""))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "Token": "xbl-token", "DisplayClaims": { "xui": [{ "uhs": "UHS42" }] } })),
        )
        .expect(1)
        .with_priority(1)
        .mount(&s)
        .await;
    let (svc, p) = service(&s, "headers");
    svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap();
    let ua = s.received_requests().await.unwrap()[0].headers.get("user-agent").unwrap().to_str().unwrap().to_string();
    assert!(ua.starts_with("DarkbotLauncher/") && !ua.contains('('), "{ua}");
    s.verify().await;
    cleanup(&p);
}

#[tokio::test]
async fn code_and_refresh_token_are_never_sent_twice() {
    // code exchange: 500 and timeout are not retried (the code may already be redeemed)
    for (i, response) in [ResponseTemplate::new(500), ResponseTemplate::new(200).set_delay(Duration::from_secs(3))]
        .into_iter()
        .enumerate()
    {
        let s = server().await;
        Mock::given(path("/ms/token"))
            .and(body_string_contains("grant_type=authorization_code"))
            .respond_with(response)
            .expect(1)
            .with_priority(1)
            .mount(&s)
            .await;
        let (svc, p) = service(&s, &format!("once-code-{i}"));
        let err = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.c")).await.unwrap_err();
        assert!(err.retryable(), "{err:?}");
        s.verify().await;
        cleanup(&p);
    }
    // refresh: a timeout is not retried either (the refresh token may already be rotated)
    let s = server().await;
    let (svc, p, id) = seeded(&s, "once-refresh").await;
    Mock::given(path("/ms/token"))
        .and(body_string_contains("grant_type=refresh_token"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(3)))
        .expect(1)
        .with_priority(1)
        .mount(&s)
        .await;
    assert_eq!(svc.session(&id).await.unwrap_err().code(), "NETWORK_OFFLINE");
    assert_eq!(svc.summaries().await.unwrap()[0].status, AccountStatus::Ready);
    s.verify().await;
    cleanup(&p);
}

#[tokio::test]
async fn unavailable_keychain_never_signs_anybody_out() {
    let s = server().await;
    let (_, p, id) = seeded(&s, "volatile").await;
    // Next start: keychain locked → memory fallback without the tokens
    let svc = start(&s, &p, locked(Arc::default(), Arc::default()));
    assert_eq!(svc.session(&id).await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    assert_eq!(svc.refresh_all().await, 0);
    assert_eq!(svc.summaries().await.unwrap()[0].status, AccountStatus::Ready, "bleibt angemeldet");
    cleanup(&p);
}

#[tokio::test]
async fn a_keychain_that_comes_back_keeps_every_minecraft_account() {
    let s = server().await;
    let p = temp("keychain-back");
    let (keychain, open) = (Arc::new(MemoryStore::default()), Arc::new(AtomicBool::new(false)));
    let earlier = start(&s, &p, keychain.clone());
    let first = earlier.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.a")).await.unwrap();

    // Next start: locked. A second account signs in, its tokens are only in memory.
    let store = locked(keychain.clone(), open.clone());
    let svc = start(&s, &p, store.clone());
    Mock::given(path("/mc/minecraft/profile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": UUID.replace('0', "1"), "name": "Zwei" })))
        // When it signs in, and once more after the next start: the file does not know its expiry.
        .up_to_n_times(2)
        .with_priority(1)
        .mount(&s)
        .await;
    let second = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.b")).await.unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(svc.session(&first.id).await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    svc.session(&second.id).await.unwrap();

    // Unlocked: both can play, now and after the next start.
    open.store(true, Ordering::SeqCst);
    store.recheck().unwrap();
    for svc in [svc, start(&s, &p, locked(keychain, open))] {
        for id in [&first.id, &second.id] {
            assert_eq!(svc.session(id).await.unwrap().access_token, Secret::new(mc_token()));
        }
        assert!(svc.summaries().await.unwrap().iter().all(|a| a.status == AccountStatus::Ready));
    }
    cleanup(&p);
}

#[tokio::test]
async fn an_older_token_in_the_keychain_is_never_taken_for_the_newer_one() {
    let s = server().await;
    let p = temp("older-token");
    let (keychain, open) = (Arc::new(MemoryStore::default()), Arc::new(AtomicBool::new(false)));
    let earlier = start(&s, &p, keychain.clone());
    let id = earlier.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.a")).await.unwrap().id;
    keychain.save(&id, TokenKind::MinecraftAccess, &Secret::new("yesterday")).unwrap();

    // Next start: locked. The same account signs in again, the new token is only in memory.
    let clock = Arc::new(AtomicI64::new(NOW));
    let now = clock.clone();
    let svc = AccountService::with_clock(
        AuthClient::for_tests(&s.uri()).unwrap(),
        locked(keychain.clone(), open.clone()),
        p.clone(),
        Arc::new(move || now.load(Ordering::SeqCst)),
    );
    assert_eq!(svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.b")).await.unwrap().id, id);
    let asked = s.received_requests().await.unwrap().len();
    assert_eq!(svc.session(&id).await.unwrap().access_token, Secret::new(mc_token()));
    assert_eq!(s.received_requests().await.unwrap().len(), asked, "gilt noch, also keine neue Anfrage");
    // A day later it is renewed, again only in memory, and then used as well.
    clock.store(NOW + 86400, Ordering::SeqCst);
    svc.session(&id).await.unwrap();
    let renewed = s.received_requests().await.unwrap().len();
    assert!(renewed > asked);
    svc.session(&id).await.unwrap();
    assert_eq!(s.received_requests().await.unwrap().len(), renewed);

    // Next start: unlocked, with the old token.
    open.store(true, Ordering::SeqCst);
    let svc = start(&s, &p, locked(keychain, open));
    assert_eq!(svc.session(&id).await.unwrap().access_token, Secret::new(mc_token()));
    cleanup(&p);
}

/// The keychain comes back just while a token is being looked up.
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
async fn a_keychain_that_comes_back_while_loading_is_not_a_sign_out() {
    let s = server().await;
    let (_, p, id) = seeded(&s, "comes-back").await;
    let svc = start(&s, &p, ComesBack::default());
    assert_eq!(svc.session(&id).await.unwrap_err().code(), "KEYCHAIN_UNAVAILABLE");
    assert_eq!(svc.summaries().await.unwrap()[0].status, AccountStatus::Ready);
    cleanup(&p);
}

#[tokio::test]
async fn game_no_longer_owned_ends_offline_start() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "not-owned").await;
    Mock::given(path("/mc/minecraft/profile"))
        .respond_with(ResponseTemplate::new(404))
        .with_priority(1)
        .mount(&s)
        .await;
    Mock::given(path("/mc/entitlements/mcstore"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .with_priority(1)
        .mount(&s)
        .await;
    assert_eq!(svc.session(&id).await.unwrap_err(), AuthError::GameNotOwned);
    assert!(!svc.summaries().await.unwrap()[0].can_play_offline);
    // later outage: no offline fallback any more
    s.reset().await;
    let mut f = AccountsFile::load(&p, NOW).unwrap();
    f.get_mut(&id).unwrap().token_expires_at = Some(NOW);
    f.save(&p).unwrap();
    Mock::given(path("/ms/token")).respond_with(ResponseTemplate::new(503)).mount(&s).await;
    assert_eq!(svc.launch_session(&id, true).await.unwrap_err().code(), "SERVICE_UNAVAILABLE");
    cleanup(&p);
}

#[tokio::test]
async fn removing_without_the_keychain_never_orphans_its_entries() {
    for again in [false, true] {
        let s = server().await;
        let p = temp(&format!("remove-locked-{again}"));
        let (keychain, open) = (Arc::new(MemoryStore::default()), Arc::new(AtomicBool::new(false)));
        let earlier = start(&s, &p, keychain.clone());
        let id = earlier.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.a")).await.unwrap().id;

        // Next start: locked. The account can be removed, also after signing in once more.
        let svc = start(&s, &p, locked(keychain.clone(), open.clone()));
        if again {
            svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.b")).await.unwrap();
        }
        svc.remove(&id).await.unwrap();
        assert_eq!(svc.remove(&id).await.unwrap_err(), AuthError::AccountNotFound);
        assert!(svc.summaries().await.unwrap().is_empty());

        // Its tokens go as soon as the keychain is back.
        start(&s, &p, locked(keychain.clone(), open.clone())).refresh_all().await;
        assert!(!keychain.0.is_empty(), "noch gesperrt");
        open.store(true, Ordering::SeqCst);
        start(&s, &p, locked(keychain.clone(), open)).refresh_all().await;
        assert!(keychain.0.is_empty());
        assert!(AccountsFile::load(&p, NOW).unwrap().removed.is_empty());
        cleanup(&p);
    }
}

/// A keychain that does not delete anything for a while.
#[derive(Default)]
struct Stuck(MemoryStore, AtomicBool);

impl TokenStore for Stuck {
    fn save(&self, id: &str, kind: TokenKind, token: &Secret) -> AuthResult<()> {
        self.0.save(id, kind, token)
    }
    fn load(&self, id: &str, kind: TokenKind) -> AuthResult<Option<Secret>> {
        self.0.load(id, kind)
    }
    fn delete(&self, id: &str, kind: TokenKind) -> AuthResult<()> {
        if self.1.load(Ordering::SeqCst) {
            return Err(AuthError::KeychainUnavailable("klemmt".into()));
        }
        self.0.delete(id, kind)
    }
}

#[tokio::test]
async fn tokens_that_could_not_be_deleted_go_with_the_next_change() {
    let s = server().await;
    let p = temp("remove-stuck");
    let keychain = Arc::new(Stuck::default());
    let svc = start(&s, &p, keychain.clone());
    let id = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.a")).await.unwrap().id;
    keychain.1.store(true, Ordering::SeqCst);
    svc.remove(&id).await.unwrap();
    assert_eq!(AccountsFile::load(&p, NOW).unwrap().removed, std::slice::from_ref(&id));

    keychain.1.store(false, Ordering::SeqCst);
    let new = svc.login_browser(&CancelToken::new(), &|_| {}, fake_browser("M.b")).await.unwrap().id;
    assert!(AccountsFile::load(&p, NOW).unwrap().removed.is_empty());
    assert_eq!(keychain.load(&id, TokenKind::MicrosoftRefresh).unwrap(), None);
    assert!(keychain.load(&new, TokenKind::MicrosoftRefresh).unwrap().is_some());
    cleanup(&p);
}

/// A real head of a 64 × 64 PNG is enough here.
fn skin_png() -> Vec<u8> {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR\0\0\0\x40\0\0\0\x40");
    png
}

#[tokio::test]
async fn skin_and_capes() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "wardrobe").await;
    let answer = |skin: &str, variant: &str, worn: &str| {
        let texture = |t: &str| format!("http://textures.minecraft.net/texture/{t}");
        json!({ "id": "x", "name": "Steve",
            "skins": [{ "id": "s", "state": "ACTIVE", "url": texture(skin), "variant": variant }],
            "capes": [{ "id": "c1", "state": worn, "url": texture("cape"), "alias": "Migrator" }] })
    };
    let ok = |v| ResponseTemplate::new(200).set_body_json(v);
    let token = format!("Bearer {}", mc_token());
    Mock::given(method("POST"))
        .and(path("/mc/minecraft/profile/skins"))
        .and(header("authorization", token.as_str()))
        .respond_with(ok(answer("neu", "SLIM", "INACTIVE")))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("PUT"))
        .and(path("/mc/minecraft/profile/capes/active"))
        .and(body_json(json!({ "capeId": "c1" })))
        .respond_with(ok(answer("neu", "SLIM", "ACTIVE")))
        .mount(&s)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/mc/minecraft/profile/skins/active"))
        .respond_with(ResponseTemplate::new(400))
        .mount(&s)
        .await;

    let new = Change::Skin { png: skin_png(), model: SkinModel::Slim };
    let w = svc.wardrobe(&id, Some(new)).await.unwrap();
    assert_eq!(w.skin_url.as_deref(), Some("https://textures.minecraft.net/texture/neu"));
    let sent = s.received_requests().await.unwrap();
    let sent = sent.iter().find(|r| r.url.path().ends_with("/profile/skins")).unwrap();
    let body = String::from_utf8_lossy(&sent.body);
    assert!(body.contains("slim") && body.contains("filename=\"skin.png\""), "{body}");

    let w = svc.wardrobe(&id, Some(Change::Cape("c1".into()))).await.unwrap();
    assert!(w.capes[0].worn && w.capes[0].name == "Migrator");
    // The launcher shows the new look at once.
    let account = svc.list().await.unwrap().get(&id).cloned().unwrap();
    assert_eq!(account.skin_url, w.skin_url);
    assert_eq!(account.cape_url.as_deref(), Some("https://textures.minecraft.net/texture/cape"));
    assert_eq!(account.skin_model, SkinModel::Slim);

    let refused = svc.wardrobe(&id, Some(Change::NoSkin)).await.unwrap_err();
    assert!(matches!(refused, AuthError::UnexpectedStatus { status: 400, .. }), "{refused:?}");
    cleanup(&p);
}

#[tokio::test]
async fn an_ended_session_is_renewed_once_for_the_skin() {
    let s = server().await;
    let (svc, p, id) = seeded(&s, "wardrobe-401").await;
    // The first answer after the sign-in: not valid any more.
    Mock::given(method("DELETE"))
        .and(path("/mc/minecraft/profile/capes/active"))
        .respond_with(ResponseTemplate::new(401))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s)
        .await;
    let answer = json!({ "id": "x", "name": "Steve", "skins": [], "capes": [] });
    Mock::given(method("DELETE"))
        .and(path("/mc/minecraft/profile/capes/active"))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer))
        .expect(1)
        .mount(&s)
        .await;
    let w = svc.wardrobe(&id, Some(Change::NoCape)).await.unwrap();
    assert_eq!((w.skin_url, w.capes.len()), (None, 0));
    cleanup(&p);
}
