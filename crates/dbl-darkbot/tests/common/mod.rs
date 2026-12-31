//! Attrappe der DarkBot-API und ein fertiger Dienst dazu. Antworten wie im Quelltext der API.

#![allow(dead_code)] // Nicht jede Testdatei braucht alles.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use dbl_auth::store::MemoryStore;
use dbl_darkbot::{DarkbotClient, DarkbotService, LoginStep, LoginUpdate};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub const NOW: i64 = 1_800_000_000;
pub const CODE: &str = "DARK-ABCD-EFGH";

pub type Service = DarkbotService<Arc<MemoryStore>>;

pub struct World {
    pub api: MockServer,
    pub service: Arc<Service>,
    pub store: Arc<MemoryStore>,
    pub path: PathBuf,
    /// Uhr des Rechners in Unix-Sekunden, zum Verstellen.
    pub clock: Arc<AtomicI64>,
    /// So oft hat der Dienst „es hat sich etwas geändert“ gemeldet.
    pub changes: Arc<AtomicUsize>,
}

impl World {
    pub async fn new(name: &str) -> Self {
        let api = MockServer::start().await;
        let dir = std::env::temp_dir().join(format!("dbl-darkbot-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Arc::new(MemoryStore::default());
        let clock = Arc::new(AtomicI64::new(NOW));
        let changes = Arc::new(AtomicUsize::new(0));
        let path = dir.join("darkbot.json");
        let service = Self::start(&api.uri(), &store, &path, &clock, &changes);
        Self { api, service, store, path, clock, changes }
    }

    fn start(
        base: &str,
        store: &Arc<MemoryStore>,
        path: &Path,
        clock: &Arc<AtomicI64>,
        changes: &Arc<AtomicUsize>,
    ) -> Arc<Service> {
        let (clock, changes) = (clock.clone(), changes.clone());
        Arc::new(DarkbotService::with_clock(
            DarkbotClient::for_tests(base).unwrap(),
            store.clone(),
            path.to_path_buf(),
            Arc::new(move || {
                changes.fetch_add(1, Ordering::SeqCst);
            }),
            Arc::new(move || clock.load(Ordering::SeqCst)),
        ))
    }

    /// Launcher geschlossen und neu gestartet: Datei und Schlüsselbund bleiben, der Speicher ist leer.
    pub fn restart(&mut self) {
        self.service = Self::start(&self.api.uri(), &self.store, &self.path, &self.clock, &self.changes);
    }

    /// Derselbe Stand, aber die API liegt woanders (z. B. gar nicht erreichbar).
    pub fn move_api(&mut self, base: &str) {
        self.service = Self::start(base, &self.store, &self.path, &self.clock, &self.changes);
    }

    pub async fn on(&self, verb: &str, route: &str, answer: ResponseTemplate) {
        Mock::given(method(verb)).and(path(route)).respond_with(answer).with_priority(5).mount(&self.api).await;
    }

    /// Antwortet nur beim nächsten Mal so, danach gilt wieder das Übrige.
    pub async fn once(&self, verb: &str, route: &str, answer: ResponseTemplate) {
        Mock::given(method(verb))
            .and(path(route))
            .respond_with(answer)
            .up_to_n_times(1)
            .with_priority(1)
            .mount(&self.api)
            .await;
    }

    /// Inhalte aller Anfragen an diese Adresse, in der Reihenfolge ihrer Ankunft.
    pub async fn bodies(&self, route: &str) -> Vec<Value> {
        let all = self.api.received_requests().await.unwrap();
        all.iter().filter(|r| r.url.path() == route).map(|r| r.body_json().unwrap_or(Value::Null)).collect()
    }

    pub async fn count(&self, route: &str) -> usize {
        self.bodies(route).await.len()
    }

    /// Tokens, mit denen diese Adresse gefragt wurde.
    pub async fn bearers(&self, route: &str) -> Vec<String> {
        let all = self.api.received_requests().await.unwrap();
        let token = |r: &wiremock::Request| {
            let h = r.headers.get("authorization").map(|v| v.to_str().unwrap().to_string());
            h.unwrap_or_default().trim_start_matches("Bearer ").to_string()
        };
        all.iter().filter(|r| r.url.path() == route).map(token).collect()
    }

    /// Meldet sich mit einem Code an und sagt Ja. Das Konto hat danach das Tokenpaar `n`.
    pub async fn sign_in(&self, n: u32) {
        self.once("POST", "/anmeldung/bot", issued(n, json!({}))).await;
        let login = self.service.login_code(CODE, true).await.unwrap();
        assert!(matches!(login.step, LoginStep::Confirm { .. }));
        self.service.login_confirm(&login.attempt_id).await.unwrap();
    }

    /// Alles, was neben `darkbot.json` auf der Platte liegt, als ein Text.
    pub fn files(&self) -> String {
        let Ok(dir) = std::fs::read_dir(self.path.parent().unwrap()) else { return String::new() };
        dir.map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect()
    }

    pub fn change_count(&self) -> usize {
        self.changes.load(Ordering::SeqCst)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.path.parent().unwrap());
    }
}

pub fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// Absage der API im einheitlichen Format.
pub fn refuse(status: u16, code: &str) -> ResponseTemplate {
    refuse_saying(status, code, "Satz von DarkBot")
}

pub fn refuse_saying(status: u16, code: &str, text: &str) -> ResponseTemplate {
    let body = json!({ "ok": false, "fehler": { "code": code, "text": text } });
    ResponseTemplate::new(status).set_body_json(body)
}

pub fn konto(extra: Value) -> Value {
    let mut k = json!({
        "id": "7c0d3c55-6a5b-4c0e-9a53-3c8b7a0f5a11", "darkbotId": "DB-NYX7-42AB", "benutzername": "nyx",
        "anzeigename": "Nyx", "email": null, "emailBestaetigt": true, "emailPflicht": false, "emailNoetig": false,
        "zugangPflicht": true, "faktorPflicht": false, "zweiterFaktor": false, "rolle": "nutzer", "rechte": [],
        "darkbot": { "verknuepft": true, "quelleVerfuegbar": true, "plattformen": {
            "whatsapp": { "verknuepft": true, "anzeige": "+49 •••• 4463", "level": 3 }, "discord": null, "telegram": null } }
    });
    k.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    k
}

pub fn sitzung(n: u32) -> Value {
    json!({
        "id": "3f1c5f0e-1111-4222-8333-444455556666",
        "zugriffstoken": access(n), "zugriffAblauf": "2099-01-01T00:00:00.000Z",
        "erneuerungstoken": refresh(n), "erneuerAblauf": "2099-02-01T00:00:00.000Z",
    })
}

/// Zugriffstoken des Paars `n`.
pub fn access(n: u32) -> String {
    format!("dbz_zugriff-{n}")
}

/// Erneuerungstoken des Paars `n`.
pub fn refresh(n: u32) -> String {
    format!("dbe_erneuern-{n}")
}

/// Anmeldung fertig: Konto und Sitzung.
pub fn issued(n: u32, extra: Value) -> ResponseTemplate {
    let mut body = json!({ "ok": true, "konto": konto(json!({})), "sitzung": sitzung(n) });
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    ok(body)
}

/// Erneuert: neues Tokenpaar `n`.
pub fn renewed(n: u32) -> ResponseTemplate {
    ok(json!({ "ok": true, "sitzung": sitzung(n) }))
}

/// Es fehlt noch ein Schritt.
pub fn second(way: &str, extra: Value) -> ResponseTemplate {
    let mut body =
        json!({ "ok": true, "zweiterFaktor": true, "faktorWeg": way, "vorgang": "dbv_vorgang", "gueltigMinuten": 10 });
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    ok(body)
}

pub type Steps = Arc<Mutex<Vec<LoginStep>>>;

pub fn recorder() -> (Steps, impl Fn(LoginUpdate) + Send + Sync) {
    let steps = Steps::default();
    let list = steps.clone();
    (steps, move |u: LoginUpdate| list.lock().unwrap().push(u.step))
}
