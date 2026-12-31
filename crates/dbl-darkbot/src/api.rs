//! Zugriff auf die DarkBot-API: Adresse, Zeitgrenzen, Wiederholungen und Absagen an einer Stelle.
//!
//! Alles hier läuft über die HTTP-Regeln aus `dbl-auth` (nur HTTPS, keine Weiterleitungen, eigener
//! User-Agent). Geloggt wird nichts: Anfragen und Antworten enthalten Tokens und Codes.

use std::time::Duration;

use dbl_auth::http::{self, parse_iso_date, Ctx, Resp, Retry};
use dbl_auth::{CancelToken, Secret};
use reqwest::{Client, Method, RequestBuilder, StatusCode};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

use crate::config::Endpoint;
use crate::view::{tidy, Konto, Profile};
use crate::{DarkbotError, DarkbotResult, EndReason};

const SERVICE: &str = "DarkBot";
/// Eine Anfrage. DarkBot verschickt bei der Anmeldung zum Teil erst eine Mail, bevor es antwortet.
const TIMEOUT: Duration = Duration::from_secs(20);
/// Ein Aufruf mit allen Wiederholungen: So lange wartet niemand vergeblich ohne Netz.
const LIMIT: Duration = Duration::from_secs(25);
/// Abmelden wartet höchstens so lange auf den Server.
const REVOKE_LIMIT: Duration = Duration::from_secs(10);
/// So lange darf die Frage dauern, ob die Seite zum Bestätigen da ist.
const PAGE_LIMIT: Duration = Duration::from_secs(5);
/// Gilt, wenn der Server keine Uhrzeit mitschickt (seine Zugriffstoken leben 15 Minuten).
const FALLBACK_LIFETIME: i64 = 10 * 60;

/// Warum ein Aufruf gescheitert ist.
pub(crate) enum CallError {
    /// DarkBot hat geantwortet und abgelehnt.
    Refused(Refusal),
    /// Es kam keine brauchbare Antwort.
    Failed(DarkbotError),
}

/// Absage der API (`{ ok: false, fehler: { code, text, … } }`).
pub(crate) struct Refusal {
    status: u16,
    /// Stabiler Code der API, leer ohne `fehler` (z. B. Fehlerseite eines Zwischenservers).
    code: String,
    field: Option<String>,
    text: Option<String>,
    retry_after: Option<u64>,
}

#[derive(Deserialize)]
struct ErrorReply {
    fehler: ErrorInfo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorInfo {
    code: String,
    text: Option<String>,
    feld: Option<String>,
    wieder_in_s: Option<f64>,
}

/// Allgemeine Sätze der API, die neben unserem eigenen Text nichts mehr sagen.
const PLAIN_TEXTS: [&str; 5] = [
    "Bitte melde dich an.",
    "Dieses Konto ist gesperrt.",
    "Die Anmeldung ist abgelaufen.",
    "Die Anmeldung ist abgelaufen. Bitte melde dich neu an.",
    "Die Anmeldung ist abgelaufen oder wurde abgelehnt. Bitte melde dich neu an.",
];

impl Refusal {
    fn read(r: &Resp) -> Self {
        let info = serde_json::from_str::<ErrorReply>(&r.body).ok().map(|e| e.fehler);
        let word = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(40).collect::<String>();
        // Nur sinnvolle Wartezeiten: 1 Sekunde bis 1 Tag.
        let wait = info.as_ref().and_then(|i| i.wieder_in_s).filter(|s| (0.0..=86_400.0).contains(s));
        Self {
            status: r.status.as_u16(),
            code: info.as_ref().map(|i| word(&i.code)).unwrap_or_default(),
            field: info.as_ref().and_then(|i| i.feld.as_deref()).map(word),
            text: info.as_ref().and_then(|i| i.text.as_deref()).and_then(|t| tidy(t, 300)),
            retry_after: wait.map(|s| (s.ceil() as u64).max(1)).or(r.retry_after),
        }
    }

    /// Der Satz von DarkBot, falls er mehr sagt als unser eigener Text.
    fn notice(self) -> Option<String> {
        self.text.filter(|t| !PLAIN_TEXTS.contains(&t.as_str()))
    }
}

impl From<Refusal> for DarkbotError {
    fn from(r: Refusal) -> Self {
        match (r.status, r.code.as_str()) {
            (429, _) => Self::RateLimited { retry_after: r.retry_after },
            (503, "wartung") => Self::Maintenance { notice: r.notice() },
            // Die API läuft, aber der Bot dahinter nicht (`darkbot_nicht_erreichbar`, `nicht_eingerichtet`, …).
            (503, code) if !code.is_empty() => Self::BotUnreachable(code.to_string()),
            (status @ 500..=599, _) => Self::Unavailable(status),
            (_, "code_falsch") => Self::CodeWrong,
            (_, "zugangsdaten_falsch" | "passwort_falsch") => Self::PasswordWrong,
            (_, "konto_gesperrt") => Self::AccountLocked { notice: r.notice() },
            (_, "qr_ungueltig") => Self::LoginExpired,
            (_, "qr_abgelehnt") => Self::LoginRejected { notice: None },
            (_, "ungueltige_eingabe") if r.field.as_deref() == Some("zustimmung") => Self::ConsentMissing,
            (403, "verboten") => Self::Forbidden,
            (404, "nicht_gefunden") => Self::NotFound,
            (_, code) => match end_reason(code) {
                Some(reason) => Self::SessionEnded(reason),
                None => Self::Unexpected(format!("HTTP {} {code}", r.status).trim_end().to_string()),
            },
        }
    }
}

/// Die Codes, mit denen DarkBot eine Sitzung für beendet erklärt.
fn end_reason(code: &str) -> Option<EndReason> {
    match code {
        "sitzung_beendet" => Some(EndReason::Ended),
        "sitzung_wiederverwendet" => Some(EndReason::Security),
        "sitzung_abgelaufen" => Some(EndReason::Expired),
        _ => None,
    }
}

impl CallError {
    fn code(&self) -> &str {
        match self {
            Self::Refused(r) => &r.code,
            Self::Failed(_) => "",
        }
    }

    /// Das Zugriffstoken taugt nicht mehr, das Erneuerungstoken vielleicht schon.
    pub fn needs_renewal(&self) -> bool {
        matches!(self.code(), "token_abgelaufen" | "token_ersetzt" | "nicht_angemeldet")
    }

    /// Die Sitzung ist beim Server zu Ende.
    pub fn ended(&self) -> Option<EndReason> {
        end_reason(self.code())
    }

    /// `nicht_angemeldet`: Was das heißt, hängt von der Anfrage ab. Die Ablehnung trägt den Satz von
    /// DarkBot, falls er etwas erklärt.
    fn unknown_login(&self) -> bool {
        self.code() == "nicht_angemeldet"
    }
}

impl From<CallError> for DarkbotError {
    fn from(e: CallError) -> Self {
        match e {
            CallError::Refused(r) => r.into(),
            CallError::Failed(e) => e,
        }
    }
}

type CallResult<T> = Result<T, CallError>;

/// Ein Tokenpaar. Das Erneuerungstoken wird gespeichert, bevor das Zugriffstoken benutzt wird.
#[derive(Debug, Clone)]
pub(crate) struct Pair {
    pub access: Secret,
    pub refresh: Secret,
    /// So viele Sekunden gilt das Zugriffstoken ab jetzt.
    pub lifetime: i64,
}

/// Antwortfeld `sitzung`.
#[derive(Deserialize)]
struct Sitzung {
    zugriffstoken: Secret,
    #[serde(rename = "zugriffAblauf")]
    zugriff_ablauf: Option<String>,
    erneuerungstoken: Secret,
}

impl Sitzung {
    /// Gerechnet wird mit der Uhr des Servers: Die Uhr des Rechners darf falsch gehen.
    fn pair(self, server_time: Option<i64>) -> Pair {
        let expiry = self.zugriff_ablauf.as_deref().and_then(parse_iso_date);
        let lifetime = match (expiry, server_time) {
            (Some(end), Some(now)) => (end - now).clamp(0, 24 * 3600),
            _ => FALLBACK_LIFETIME,
        };
        Pair { access: self.zugriffstoken, refresh: self.erneuerungstoken, lifetime }
    }
}

/// Welcher zweite Schritt noch fehlt (`faktorWeg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SecondWay {
    /// Passwort des DarkBot-Kontos (`bot_passwort`).
    Password,
    /// Code aus der Authenticator-App (`totp`).
    App,
    /// Neues Gerät: Code aus der E-Mail oder Freigabe auf einem bekannten Gerät (`geraet`).
    Device,
}

/// Es fehlt noch ein Schritt.
#[derive(Debug, Clone)]
pub(crate) struct Second {
    pub way: SecondWay,
    pub ticket: Secret,
    pub valid_secs: i64,
    /// Prüfzahl für die Freigabe auf einem bekannten Gerät.
    pub number: Option<String>,
    /// Ein Code ist per E-Mail unterwegs.
    pub mail: bool,
    /// Ein bekanntes Gerät kann freigeben.
    pub approval: bool,
}

/// Eine ausgestellte, noch nirgends gespeicherte Sitzung.
#[derive(Debug, Clone)]
pub(crate) struct Issued {
    pub pair: Pair,
    pub profile: Profile,
    /// DarkBot hat mit diesem Code ein neues Konto angelegt.
    pub new_account: bool,
}

/// Was eine Anfrage bei der Anmeldung ergeben hat.
pub(crate) enum Answer {
    /// Noch nicht bestätigt.
    Waiting,
    /// Der Link ist im Browser offen, die Prüfzahl fehlt noch.
    Opened,
    Second(Second),
    Issued(Box<Issued>),
}

/// Eine frische Browser-Anmeldung.
pub(crate) struct QrStart {
    pub ticket: Secret,
    pub link: String,
    pub number: String,
    pub valid_secs: i64,
    pub poll: Duration,
}

/// Prüfzahl: beim Browser eine Zahl, bei der Gerätefreigabe ein Text.
#[derive(Deserialize)]
#[serde(untagged)]
enum Digits {
    Number(u32),
    Text(String),
}

impl Digits {
    fn text(self) -> Option<String> {
        let t = match self {
            Self::Number(n) => n.to_string(),
            Self::Text(t) => t.trim().to_string(),
        };
        (!t.is_empty() && t.len() <= 4 && t.bytes().all(|b| b.is_ascii_digit())).then_some(t)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrReply {
    vorgang: Secret,
    link: String,
    pruefzahl: Digits,
    gueltig_sekunden: Option<f64>,
    abfrage_ms: Option<f64>,
}

#[derive(Deserialize, Default)]
struct Kanaele {
    #[serde(default)]
    email: bool,
    #[serde(default)]
    freigabe: bool,
}

/// Gemeinsame Antwortform aller Anmeldewege: warten, noch ein Schritt oder fertig.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginReply {
    status: Option<String>,
    // Erst roh: Eine ausgestellte Sitzung muss auch dann beendet werden können, wenn `konto` nicht lesbar ist.
    konto: Option<Value>,
    sitzung: Option<Sitzung>,
    neues_konto: Option<bool>,
    faktor_weg: Option<String>,
    vorgang: Option<Secret>,
    gueltig_minuten: Option<f64>,
    pruefzahl: Option<Digits>,
    kanaele: Option<Kanaele>,
}

#[derive(Deserialize)]
struct RenewReply {
    sitzung: Sitzung,
}

#[derive(Deserialize)]
struct Done {}

/// Zeitangabe der API als ganze Zahl in vernünftigen Grenzen.
fn bounded(value: Option<f64>, default: u32, min: u32, max: u32) -> u32 {
    // Die Umwandlung kann nicht überlaufen: `clamp` hält den Wert zwischen `min` und `max`.
    value.filter(|v| v.is_finite()).map_or(default, |v| v.ceil().clamp(f64::from(min), f64::from(max)) as u32)
}

/// So stellt sich der Launcher bei DarkBot vor.
fn device(id: &str) -> Value {
    let system = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    json!({
        "name": format!("DarkBot Launcher ({system})"),
        // Die API kennt für Rechner keine eigene Plattform.
        "plattform": "andere",
        "appVersion": dbl_core::brand::VERSION,
        "kennung": id,
    })
}

fn invalid(what: &str) -> CallError {
    CallError::Failed(DarkbotError::Unexpected(what.to_string()))
}

/// Die DarkBot-API, wie der Launcher sie benutzt.
pub struct DarkbotClient {
    http: Client,
    endpoint: Endpoint,
    limit: Duration,
    page_limit: Duration,
    retry_base: Duration,
    /// Nur Tests: fester Abstand beim Nachfragen statt des Werts vom Server.
    poll: Option<Duration>,
}

impl DarkbotClient {
    /// Die echte API. Eine andere Adresse gibt es in der App nicht.
    pub fn official() -> DarkbotResult<Self> {
        Self::build(Endpoint::default(), TIMEOUT)
    }

    /// Eine echte API unter anderer Adresse, mit den normalen Zeiten (nur Tests).
    #[cfg(any(test, feature = "test-endpoints"))]
    pub fn with_base(base: &str) -> DarkbotResult<Self> {
        Self::build(Endpoint::with_base(base), TIMEOUT)
    }

    /// Attrappe auf 127.0.0.1 mit kurzen Zeiten (nur Tests).
    #[cfg(any(test, feature = "test-endpoints"))]
    pub fn for_tests(base: &str) -> DarkbotResult<Self> {
        let mut c = Self::build(Endpoint::with_base(base), Duration::from_millis(2500))?;
        c.page_limit = Duration::from_millis(2000);
        c.retry_base = Duration::from_millis(1);
        c.poll = Some(Duration::from_millis(5));
        Ok(c)
    }

    fn build(endpoint: Endpoint, timeout: Duration) -> DarkbotResult<Self> {
        let http = http::client(timeout, endpoint.https())?;
        let retry_base = Duration::from_millis(250);
        Ok(Self { http, endpoint, limit: LIMIT, page_limit: PAGE_LIMIT, retry_base, poll: None })
    }

    pub(crate) fn allowed_link(&self, link: &str) -> Option<String> {
        self.endpoint.allowed_link(link)
    }

    /// Abstand zwischen zwei Nachfragen: der Wunsch des Servers in vernünftigen Grenzen, sonst 2 s.
    pub(crate) fn poll_every(&self, wish_ms: Option<f64>) -> Duration {
        self.poll.unwrap_or_else(|| Duration::from_millis(bounded(wish_ms, 2000, 1000, 10_000).into()))
    }

    fn request(&self, method: Method, path: &str, access: Option<&Secret>, body: Option<&Value>) -> RequestBuilder {
        let mut r = self.http.request(method, self.endpoint.url(path));
        if let Some(token) = access {
            r = r.bearer_auth(token.expose());
        }
        match body {
            Some(b) => r.json(b),
            None => r,
        }
    }

    /// Sendet mit allen Wiederholungen, aber höchstens `limit` lang.
    async fn send(
        &self,
        cancel: &CancelToken,
        retry: Retry,
        limit: Duration,
        make: impl Fn() -> RequestBuilder,
    ) -> DarkbotResult<Resp> {
        let ctx = Ctx { http: &self.http, cancel, retry_base: self.retry_base };
        // Eine 503 mit `fehler` ist eine bewusste Antwort (Wartung, Bot weg): Wiederholen hilft nicht.
        let settled = |r: &Resp| r.status == StatusCode::SERVICE_UNAVAILABLE && r.body.contains("\"fehler\"");
        let sent = http::exchange(&ctx, SERVICE, retry, make, settled);
        match tokio::time::timeout(limit, sent).await {
            Ok(r) => Ok(r?),
            Err(_) => Err(DarkbotError::Offline("Zeitüberschreitung".into())),
        }
    }

    /// Ein Aufruf. Liefert den Inhalt und die Uhrzeit des Servers.
    async fn call<T: DeserializeOwned>(
        &self,
        cancel: &CancelToken,
        retry: Retry,
        make: impl Fn() -> RequestBuilder,
    ) -> CallResult<(T, Option<i64>)> {
        let resp = self.send(cancel, retry, self.limit, make).await.map_err(CallError::Failed)?;
        if !resp.status.is_success() {
            return Err(CallError::Refused(Refusal::read(&resp)));
        }
        let data = http::parse(&resp.body, SERVICE).map_err(|e| CallError::Failed(e.into()))?;
        Ok((data, resp.server_time))
    }

    /// Öffentliche Abfrage ohne Anmeldung.
    pub(crate) async fn public<T: DeserializeOwned>(&self, path: &str) -> CallResult<T> {
        let make = || self.request(Method::GET, path, None, None);
        Ok(self.call(&CancelToken::new(), Retry::Safe, make).await?.0)
    }

    /// Anfrage im Namen des angemeldeten Kontos.
    pub(crate) async fn signed<T: DeserializeOwned>(
        &self,
        access: &Secret,
        retry: Retry,
        (method, path, body): (Method, &str, Option<&Value>),
    ) -> CallResult<T> {
        let make = || self.request(method.clone(), path, Some(access), body);
        Ok(self.call(&CancelToken::new(), retry, make).await?.0)
    }

    // ── Anmelden ────────────────────────────────────────────────────────────────────────────────

    /// Browser-Anmeldung beginnen: Link für den Browser, Prüfzahl für den Launcher.
    pub(crate) async fn qr_start(&self, cancel: &CancelToken, device_id: &str) -> CallResult<QrStart> {
        let body = json!({ "geraet": device(device_id) });
        let make = || self.request(Method::POST, "/anmeldung/qr", None, Some(&body));
        let (r, _): (QrReply, _) = self.call(cancel, Retry::ConnectOnly, make).await?;
        Ok(QrStart {
            ticket: r.vorgang,
            link: r.link,
            number: r.pruefzahl.text().ok_or_else(|| invalid("pruefzahl"))?,
            valid_secs: bounded(r.gueltig_sekunden, 120, 10, 3600).into(),
            poll: self.poll_every(r.abfrage_ms),
        })
    }

    /// Gibt es die Seite hinter dem erlaubten Link? Was dort hinter `#` steht, ist der Schlüssel dieser
    /// Anmeldung und geht nur in den Browser. Auch einer Weiterleitung folgt erst der Browser.
    pub(crate) async fn check_page(&self, cancel: &CancelToken, link: &str) -> DarkbotResult<()> {
        let mut page = Url::parse(link).map_err(|_| DarkbotError::Unexpected("link".into()))?;
        page.set_fragment(None);
        let resp = self.send(cancel, Retry::Safe, self.page_limit, || self.http.get(page.clone())).await?;
        match resp.status {
            StatusCode::NOT_FOUND | StatusCode::GONE => Err(DarkbotError::BrowserPageMissing),
            status if status.is_server_error() => Err(DarkbotError::Unavailable(status.as_u16())),
            _ => Ok(()),
        }
    }

    pub(crate) async fn qr_status(&self, ticket: &Secret) -> CallResult<Answer> {
        self.login("/anmeldung/qr/status", json!({ "vorgang": ticket.expose() })).await
    }

    /// Code aus dem Bot-Befehl `\login`. Nur mit Zustimmung aufrufen: Der Code ist danach verbraucht.
    pub(crate) async fn bot_code(&self, code: &Secret, device_id: &str) -> CallResult<Answer> {
        let body = json!({ "code": code.expose(), "zustimmung": true, "geraet": device(device_id) });
        self.login("/anmeldung/bot", body).await
    }

    pub(crate) async fn second_step(&self, way: SecondWay, ticket: &Secret, input: &Secret) -> CallResult<Answer> {
        match way {
            SecondWay::Password => {
                let body = json!({ "vorgang": ticket.expose(), "passwort": input.expose() });
                self.login("/anmeldung/bot/passwort", body).await
            }
            SecondWay::App | SecondWay::Device => {
                let body = json!({ "vorgang": ticket.expose(), "code": input.expose().trim() });
                self.login("/anmeldung/zweiter-faktor", body).await
            }
        }
    }

    /// Fragt nach, ob ein bekanntes Gerät diese Anmeldung freigegeben hat.
    pub(crate) async fn approval(&self, ticket: &Secret) -> CallResult<Answer> {
        self.login("/anmeldung/freigabe", json!({ "vorgang": ticket.expose() })).await
    }

    /// Eine Anfrage, die eine Sitzung ausstellen kann. Sie wird nie abgebrochen: Wer sie fallen ließe,
    /// ließe auf dem Server ein angemeldetes Gerät zurück, von dem niemand weiß.
    async fn login(&self, path: &str, body: Value) -> CallResult<Answer> {
        let make = || self.request(Method::POST, path, None, Some(&body));
        let (r, time): (LoginReply, _) = self.call(&CancelToken::new(), Retry::ConnectOnly, make).await?;
        self.answer(r, time).await
    }

    async fn answer(&self, r: LoginReply, server_time: Option<i64>) -> CallResult<Answer> {
        if let Some(s) = r.sitzung {
            let pair = s.pair(server_time);
            let konto = r.konto.and_then(|k| serde_json::from_value::<Konto>(k).ok());
            let Some(konto) = konto else {
                self.revoke(Some(&pair.access), Some(&pair.refresh)).await;
                return Err(invalid("konto"));
            };
            let new_account = r.neues_konto == Some(true);
            return Ok(Answer::Issued(Box::new(Issued { pair, profile: konto.into(), new_account })));
        }
        if let Some(way) = r.faktor_weg.as_deref() {
            let k = r.kanaele.unwrap_or_default();
            let number = r.pruefzahl.and_then(Digits::text);
            let approval = k.freigabe && number.is_some();
            let way = match way {
                "bot_passwort" => SecondWay::Password,
                "totp" => SecondWay::App,
                "geraet" if k.email || approval => SecondWay::Device,
                // Unbekannt, oder ein neues Gerät ganz ohne Weg: Das wäre nur ein leeres Formular.
                _ => return Err(CallError::Failed(DarkbotError::SecondStepUnknown)),
            };
            return Ok(Answer::Second(Second {
                way,
                ticket: r.vorgang.ok_or_else(|| invalid("vorgang"))?,
                valid_secs: i64::from(bounded(r.gueltig_minuten, 5, 1, 60)) * 60,
                mail: way == SecondWay::Device && k.email,
                approval: way == SecondWay::Device && approval,
                number,
            }));
        }
        match r.status.as_deref() {
            Some("offen" | "wartet") => Ok(Answer::Waiting),
            Some("gescannt") => Ok(Answer::Opened),
            _ => Err(invalid("status")),
        }
    }

    // ── Sitzung ─────────────────────────────────────────────────────────────────────────────────

    /// Neues Tokenpaar. Bleibt die Antwort aus, geht dasselbe Token noch einmal hinaus: DarkBot nimmt
    /// es an, solange das neue Paar nie benutzt wurde.
    pub(crate) async fn renew(&self, refresh: &Secret) -> CallResult<Pair> {
        let body = json!({ "erneuerungstoken": refresh.expose() });
        let make = || self.request(Method::POST, "/sitzung/erneuern", None, Some(&body));
        let (r, time): (RenewReply, _) = self.call(&CancelToken::new(), Retry::Safe, make).await?;
        Ok(r.sitzung.pair(time))
    }

    async fn sign_out(&self, access: &Secret) -> CallResult<()> {
        let _: Done = self.signed(access, Retry::Safe, (Method::POST, "/abmeldung", None)).await?;
        Ok(())
    }

    /// Beendet eine Sitzung beim Server. `true` heißt: Dort ist sie sicher zu Ende.
    pub(crate) async fn revoke(&self, access: Option<&Secret>, refresh: Option<&Secret>) -> bool {
        tokio::time::timeout(REVOKE_LIMIT, self.revoke_now(access, refresh)).await.unwrap_or(false)
    }

    async fn revoke_now(&self, access: Option<&Secret>, refresh: Option<&Secret>) -> bool {
        if let Some(access) = access {
            match self.sign_out(access).await {
                Ok(()) => return true,
                Err(e) if e.ended().is_some() => return true,
                Err(e) if e.needs_renewal() => {} // abgelaufen: mit einem frischen Token noch einmal
                Err(_) => return false,
            }
        }
        let Some(refresh) = refresh else { return false };
        let over = |e: &CallError| e.ended().is_some() || e.unknown_login();
        match self.renew(refresh).await {
            Ok(pair) => match self.sign_out(&pair.access).await {
                Ok(()) => true,
                Err(e) => over(&e),
            },
            Err(e) => over(&e),
        }
    }
}

/// Beim ersten Schritt gilt der Satz von DarkBot, wenn es diese Person gerade nicht annimmt
/// (`nicht_angemeldet`, z. B. sind neue Konten abgeschaltet) oder den Code für das neue Gerät nicht
/// verschicken konnte (`nicht_eingerichtet`).
pub(crate) fn first_step_error(e: CallError) -> DarkbotError {
    match e {
        CallError::Refused(r) if matches!(r.code.as_str(), "nicht_angemeldet" | "nicht_eingerichtet") => {
            DarkbotError::LoginRejected { notice: r.notice() }
        }
        other => other.into(),
    }
}

/// `nicht_angemeldet` beim zweiten Schritt: Der Vorgang ist abgelaufen oder abgelehnt. Nennt DarkBot
/// einen anderen Grund (zu viele falsche Codes), gilt sein Satz. In jedem Fall beginnt man neu.
pub(crate) fn second_step_error(e: CallError) -> DarkbotError {
    match first_step_error(e) {
        DarkbotError::LoginRejected { notice: None } => DarkbotError::LoginExpired,
        other => other,
    }
}

/// `nicht_angemeldet` beim Erneuern: DarkBot kennt das Token nicht mehr (z. B. Konto gelöscht).
pub(crate) fn renewal_end(e: &CallError) -> Option<EndReason> {
    e.ended().or_else(|| e.unknown_login().then_some(EndReason::Ended))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(status: u16, body: &str) -> Refusal {
        Refusal::read(&Resp {
            status: StatusCode::from_u16(status).unwrap(),
            body: body.into(),
            retry_after: None,
            server_time: None,
        })
    }

    fn error(status: u16, code: &str) -> DarkbotError {
        refusal(status, &json!({ "ok": false, "fehler": { "code": code, "text": "Satz von DarkBot" } }).to_string())
            .into()
    }

    #[test]
    fn every_refusal_has_its_own_meaning() {
        let notice = Some("Satz von DarkBot".to_string());
        assert_eq!(error(503, "wartung"), DarkbotError::Maintenance { notice: notice.clone() });
        assert_eq!(error(403, "konto_gesperrt"), DarkbotError::AccountLocked { notice });
        assert_eq!(error(400, "code_falsch"), DarkbotError::CodeWrong);
        assert_eq!(error(401, "zugangsdaten_falsch"), DarkbotError::PasswordWrong);
        assert_eq!(error(410, "qr_ungueltig"), DarkbotError::LoginExpired);
        assert_eq!(error(410, "qr_abgelehnt"), DarkbotError::LoginRejected { notice: None });
        assert_eq!(error(403, "verboten"), DarkbotError::Forbidden);
        assert_eq!(error(404, "nicht_gefunden"), DarkbotError::NotFound);
        assert_eq!(error(401, "sitzung_beendet"), DarkbotError::SessionEnded(EndReason::Ended));
        assert_eq!(error(401, "sitzung_wiederverwendet"), DarkbotError::SessionEnded(EndReason::Security));
        assert_eq!(error(401, "sitzung_abgelaufen"), DarkbotError::SessionEnded(EndReason::Expired));
        assert_eq!(
            error(503, "darkbot_nicht_erreichbar"),
            DarkbotError::BotUnreachable("darkbot_nicht_erreichbar".into())
        );
        assert_eq!(error(500, "serverfehler"), DarkbotError::Unavailable(500));
        assert_eq!(error(409, "konflikt"), DarkbotError::Unexpected("HTTP 409 konflikt".into()));
    }

    #[test]
    fn answers_without_an_error_body_still_count() {
        assert_eq!(DarkbotError::from(refusal(502, "<html>Bad Gateway</html>")), DarkbotError::Unavailable(502));
        assert_eq!(DarkbotError::from(refusal(503, "{\"ok\":false}")), DarkbotError::Unavailable(503));
        assert_eq!(DarkbotError::from(refusal(301, "")), DarkbotError::Unexpected("HTTP 301".into()));
    }

    #[test]
    fn waiting_time_is_read_and_bounded() {
        let wait =
            |v: Value| match refusal(429, &json!({ "fehler": { "code": "gebremst", "wiederInS": v } }).to_string())
                .into()
            {
                DarkbotError::RateLimited { retry_after } => retry_after,
                other => panic!("{other:?}"),
            };
        assert_eq!(wait(json!(90)), Some(90));
        assert_eq!(wait(json!(0.2)), Some(1));
        assert_eq!(wait(json!(-5)), None);
        assert_eq!(wait(json!(1e30)), None);
        assert_eq!(wait(json!(null)), None);
    }

    #[test]
    fn consent_is_recognised_by_its_field() {
        let body = |feld: &str| json!({ "fehler": { "code": "ungueltige_eingabe", "feld": feld } }).to_string();
        assert_eq!(DarkbotError::from(refusal(400, &body("zustimmung"))), DarkbotError::ConsentMissing);
        assert_eq!(
            DarkbotError::from(refusal(400, &body("vor"))),
            DarkbotError::Unexpected("HTTP 400 ungueltige_eingabe".into())
        );
    }

    #[test]
    fn plain_sentences_of_the_server_are_not_repeated() {
        let body = json!({ "fehler": { "code": "konto_gesperrt", "text": "Dieses Konto ist gesperrt." } }).to_string();
        assert_eq!(DarkbotError::from(refusal(403, &body)), DarkbotError::AccountLocked { notice: None });
    }

    #[test]
    fn lifetime_uses_the_clock_of_the_server() {
        let pair = |end: Option<&str>, now: Option<i64>| {
            Sitzung {
                zugriffstoken: Secret::new("dbz_x"),
                zugriff_ablauf: end.map(str::to_string),
                erneuerungstoken: Secret::new("dbe_x"),
            }
            .pair(now)
            .lifetime
        };
        let end = Some("2026-12-29T10:15:00.000Z");
        assert_eq!(pair(end, Some(1_798_538_400)), 15 * 60);
        assert_eq!(pair(end, Some(1_798_538_400 + 3600)), 0);
        assert_eq!(pair(end, None), FALLBACK_LIFETIME);
        assert_eq!(pair(Some("kaputt"), Some(1_798_538_400)), FALLBACK_LIFETIME);
    }

    #[test]
    fn the_launcher_introduces_itself_as_the_server_expects() {
        let d = device("0b9d4c1e-7d5e-4a3e-9d0a-0123456789ab");
        assert!(d["name"].as_str().unwrap().starts_with("DarkBot Launcher ("));
        assert!(d["name"].as_str().unwrap().len() <= 60);
        assert_eq!(d["plattform"], "andere");
        assert_eq!(d["appVersion"], dbl_core::brand::VERSION);
        assert_eq!(d["kennung"], "0b9d4c1e-7d5e-4a3e-9d0a-0123456789ab");
    }

    #[test]
    fn numbers_may_come_as_number_or_text() {
        let digits = |v: Value| serde_json::from_value::<Digits>(v).unwrap().text();
        assert_eq!(digits(json!(42)).as_deref(), Some("42"));
        assert_eq!(digits(json!(" 07 ")).as_deref(), Some("07"));
        assert_eq!(digits(json!("<b>1")), None);
    }

    #[test]
    fn tokens_stay_out_of_debug_output() {
        let pair = Pair { access: Secret::new("dbz_geheim"), refresh: Secret::new("dbe_geheim"), lifetime: 1 };
        assert!(!format!("{pair:?}").contains("geheim"));
    }
}
