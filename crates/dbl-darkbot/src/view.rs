//! Was die Oberfläche zu sehen bekommt: aus den Antworten der API gelesen, ohne Tokens und ohne
//! erfundene Werte. Was der Server nicht weiß, bleibt leer (`None`) statt „0“ oder „aus“.
//!
//! Die Antworttypen tragen die deutschen Feldnamen der API, die Ansichten englische wie im
//! übrigen Launcher.

use dbl_auth::http::parse_iso_date;
use dbl_core::role::Role;
use serde::{Deserialize, Serialize};

/// Text vom Server zum Anzeigen: ohne Steuer- und Schreibrichtungszeichen (Zeilenumbrüche
/// bleiben), höchstens `max` Zeichen. Leer wird `None`.
pub(crate) fn tidy(text: &str, max: usize) -> Option<String> {
    let hidden = |c: char| {
        (c.is_control() && c != '\n') || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
    };
    let clean: String = text.chars().filter(|c| !hidden(*c)).take(max).collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_string())
}

fn tidy_opt(text: Option<&str>, max: usize) -> Option<String> {
    text.and_then(|t| tidy(t, max))
}

fn time(iso: Option<&str>) -> Option<i64> {
    iso.and_then(parse_iso_date)
}

/// Wo DarkBot läuft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Whatsapp,
    Discord,
    Telegram,
}

/// Dieselben drei Plattformen in Antworten der API.
#[derive(Deserialize)]
struct PerPlatform<T> {
    whatsapp: Option<T>,
    discord: Option<T>,
    telegram: Option<T>,
}

impl<T> PerPlatform<T> {
    fn known(self) -> impl Iterator<Item = (Platform, T)> {
        [(Platform::Whatsapp, self.whatsapp), (Platform::Discord, self.discord), (Platform::Telegram, self.telegram)]
            .into_iter()
            .filter_map(|(p, v)| v.map(|v| (p, v)))
    }
}

/// Was DarkBot noch verlangt, bevor es Daten dieses Kontos herausgibt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Gate {
    /// Die E-Mail-Adresse ist noch nicht bestätigt.
    Email,
    /// Dieses Konto muss die zweistufige Anmeldung einrichten.
    SecondFactor,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedPlatform {
    pub platform: Platform,
    /// So nennt DarkBot die Verknüpfung, z. B. `@name` oder eine verkürzte Nummer.
    pub name: Option<String>,
}

/// Das Konto, wie der Server es beschreibt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub username: String,
    pub darkbot_id: Option<String>,
    /// Nur aus der Antwort des Servers. Unbekannte Rollen gelten als `user`.
    pub role: Role,
    pub gate: Option<Gate>,
    /// Verknüpfte Plattformen; `None`, wenn DarkBot es gerade nicht weiß.
    pub platforms: Option<Vec<LinkedPlatform>>,
}

/// Antwortfeld `konto`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Konto {
    benutzername: String,
    anzeigename: Option<String>,
    darkbot_id: Option<String>,
    rolle: Option<String>,
    email_bestaetigt: Option<bool>,
    email_pflicht: Option<bool>,
    email_noetig: Option<bool>,
    zugang_pflicht: Option<bool>,
    faktor_pflicht: Option<bool>,
    zweiter_faktor: Option<bool>,
    darkbot: Option<KontoDarkbot>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KontoDarkbot {
    verknuepft: Option<bool>,
    quelle_verfuegbar: Option<bool>,
    plattformen: Option<PerPlatform<KontoPlattform>>,
}

#[derive(Deserialize)]
struct KontoPlattform {
    verknuepft: Option<bool>,
    anzeige: Option<String>,
}

impl Konto {
    /// Dieselben Bedingungen, mit denen der Server alles außer der Einrichtung sperrt.
    fn gate(&self) -> Option<Gate> {
        let yes = |v: Option<bool>| v == Some(true);
        let mail_counts = !yes(self.email_noetig) || self.zugang_pflicht != Some(false);
        if yes(self.email_pflicht) && !yes(self.email_bestaetigt) && mail_counts {
            Some(Gate::Email)
        } else if yes(self.faktor_pflicht) && !yes(self.zweiter_faktor) {
            Some(Gate::SecondFactor)
        } else {
            None
        }
    }
}

impl From<Konto> for Profile {
    fn from(k: Konto) -> Self {
        let gate = k.gate();
        let username = tidy(&k.benutzername, 60).unwrap_or_default();
        let platforms = k.darkbot.and_then(|d| {
            let unknown = d.quelle_verfuegbar != Some(true) && d.verknuepft != Some(true);
            let linked = d.plattformen.filter(|_| !unknown)?;
            Some(
                linked
                    .known()
                    .filter(|(_, p)| p.verknuepft != Some(false))
                    .map(|(platform, p)| LinkedPlatform { platform, name: tidy_opt(p.anzeige.as_deref(), 60) })
                    .collect(),
            )
        });
        Self {
            name: tidy_opt(k.anzeigename.as_deref(), 60).unwrap_or_else(|| username.clone()),
            username,
            darkbot_id: tidy_opt(k.darkbot_id.as_deref(), 40),
            role: match k.rolle.as_deref() {
                Some("owner") => Role::Owner,
                Some("team") => Role::Moderator,
                _ => Role::User,
            },
            gate,
            platforms,
        }
    }
}

/// `GET /ich`
#[derive(Deserialize)]
pub(crate) struct IchReply {
    pub konto: Konto,
}

/// Öffentlicher Status von DarkBot, auch ohne Anmeldung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub version: Option<String>,
    pub maintenance: bool,
    /// Wartungstext des Teams.
    pub notice: Option<String>,
}

/// `GET /status`
#[derive(Deserialize)]
pub(crate) struct StatusReply {
    version: Option<String>,
    wartung: Option<Wartung>,
}

#[derive(Deserialize)]
struct Wartung {
    aktiv: bool,
    text: Option<String>,
}

impl From<StatusReply> for ServiceStatus {
    fn from(r: StatusReply) -> Self {
        let active = r.wartung.filter(|w| w.aktiv);
        Self {
            version: tidy_opt(r.version.as_deref(), 30),
            maintenance: active.is_some(),
            notice: active.and_then(|w| tidy_opt(w.text.as_deref(), 300)),
        }
    }
}

/// Weiß DarkBot gerade, wie es seinen Plattformen geht?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Bridge {
    Ok,
    NotSetUp,
    Unreachable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformStatus {
    pub platform: Platform,
    pub online: bool,
}

/// Lebenszeichen von DarkBot je Plattform. Ohne Verbindung zum Bot ist die Liste leer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotStatus {
    pub bridge: Bridge,
    pub platforms: Vec<PlatformStatus>,
    pub checked_at: Option<i64>,
}

/// `GET /darkbot/status`
#[derive(Deserialize)]
pub(crate) struct BotStatusReply {
    bruecke: String,
    plattformen: Option<PerPlatform<Online>>,
    geprueft: Option<String>,
}

#[derive(Deserialize)]
struct Online {
    online: bool,
}

impl From<BotStatusReply> for BotStatus {
    fn from(r: BotStatusReply) -> Self {
        let bridge = match r.bruecke.as_str() {
            "ok" => Bridge::Ok,
            "nicht_eingerichtet" => Bridge::NotSetUp,
            _ => Bridge::Unreachable,
        };
        let platforms = r.plattformen.filter(|_| bridge == Bridge::Ok);
        Self {
            bridge,
            platforms: platforms.map_or_else(Vec::new, |p| {
                p.known().map(|(platform, s)| PlatformStatus { platform, online: s.online }).collect()
            }),
            checked_at: time(r.geprueft.as_deref()),
        }
    }
}

/// Welche Bots dieses Konto sieht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BotScope {
    /// Alle (Inhaber).
    All,
    /// Nur die zugeordneten.
    Assigned,
    /// Diesem Konto ist kein Bot zugeordnet. Das ist ein normaler Zustand, kein Fehler.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BotState {
    Connected,
    Connecting,
    /// Am Bot muss der QR-Code neu gescannt werden.
    NeedsQr,
    Disconnected,
    SignedOut,
    Stopped,
    Unknown,
}

/// Warum ein Bot zuletzt getrennt wurde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BotReasonKind {
    SignedOut,
    Refused,
    Connection,
    Throttled,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotReason {
    pub kind: BotReasonKind,
    /// Technischer Code der Plattform, falls bekannt.
    pub code: Option<i64>,
    pub at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bot {
    pub name: String,
    /// Verkürzt, z. B. `•••95`; die ganze Nummer gibt DarkBot nie heraus.
    pub number: Option<String>,
    pub state: BotState,
    /// Seit wann dieser Zustand gilt.
    pub since: Option<i64>,
    pub reason: Option<BotReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bots {
    pub scope: BotScope,
    pub bots: Vec<Bot>,
}

impl Bots {
    pub(crate) fn none_assigned() -> Self {
        Self { scope: BotScope::None, bots: Vec::new() }
    }
}

/// `GET /bot-antraege/sessions`
#[derive(Deserialize)]
pub(crate) struct BotsReply {
    umfang: Option<String>,
    sessions: Vec<BotSession>,
}

#[derive(Deserialize)]
struct BotSession {
    sitzung: String,
    nummer: Option<String>,
    verbindung: BotVerbindung,
    grund: Option<BotGrund>,
}

#[derive(Deserialize)]
struct BotVerbindung {
    zustand: String,
    seit: Option<String>,
}

#[derive(Deserialize)]
struct BotGrund {
    code: Option<i64>,
    art: Option<String>,
    zeit: Option<String>,
}

impl From<BotsReply> for Bots {
    fn from(r: BotsReply) -> Self {
        let scope = if r.umfang.as_deref() == Some("alle") { BotScope::All } else { BotScope::Assigned };
        Self { scope, bots: r.sessions.into_iter().map(Bot::from).collect() }
    }
}

impl From<BotSession> for Bot {
    fn from(s: BotSession) -> Self {
        Self {
            name: tidy(&s.sitzung, 80).unwrap_or_default(),
            number: tidy_opt(s.nummer.as_deref(), 20),
            state: match s.verbindung.zustand.as_str() {
                "verbunden" => BotState::Connected,
                "verbindet" => BotState::Connecting,
                "qr_noetig" => BotState::NeedsQr,
                "getrennt" => BotState::Disconnected,
                "abgemeldet" => BotState::SignedOut,
                "gestoppt" => BotState::Stopped,
                _ => BotState::Unknown,
            },
            since: time(s.verbindung.seit.as_deref()),
            reason: s.grund.map(|g| BotReason {
                kind: match g.art.as_deref() {
                    Some("abgemeldet") => BotReasonKind::SignedOut,
                    Some("gesperrt/abgelehnt") => BotReasonKind::Refused,
                    Some("Verbindung") => BotReasonKind::Connection,
                    Some("gedrosselt") => BotReasonKind::Throttled,
                    _ => BotReasonKind::Other,
                },
                code: g.code,
                at: time(g.zeit.as_deref()),
            }),
        }
    }
}

/// Ein am DarkBot-Konto angemeldetes Gerät.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    /// Name, den das Gerät bei der Anmeldung genannt hat.
    pub name: Option<String>,
    /// `android`, `ios`, `web` oder `andere`.
    pub platform: String,
    pub app_version: Option<String>,
    pub created_at: Option<i64>,
    pub last_seen_at: Option<i64>,
    /// Dieser Launcher?
    pub current: bool,
}

/// `GET /sitzungen`
#[derive(Deserialize)]
pub(crate) struct DevicesReply {
    pub sitzungen: Vec<DeviceEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeviceEntry {
    id: String,
    geraet: Option<String>,
    plattform: Option<String>,
    app_version: Option<String>,
    erstellt: Option<String>,
    zuletzt: Option<String>,
    #[serde(default)]
    aktuell: bool,
}

impl From<DeviceEntry> for Device {
    fn from(s: DeviceEntry) -> Self {
        Self {
            id: s.id,
            name: tidy_opt(s.geraet.as_deref(), 60),
            platform: tidy_opt(s.plattform.as_deref(), 20).unwrap_or_else(|| "andere".into()),
            app_version: tidy_opt(s.app_version.as_deref(), 30),
            created_at: time(s.erstellt.as_deref()),
            last_seen_at: time(s.zuletzt.as_deref()),
            current: s.aktuell,
        }
    }
}

/// Eine Meldung aus dem Mitteilungszentrum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: i64,
    /// Art der Meldung, wie DarkBot sie nennt (`sicherheit`, `system`, `level`, …).
    pub category: String,
    pub title: String,
    pub text: String,
    pub read: bool,
    pub at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagePage {
    /// Neueste zuerst.
    pub messages: Vec<Message>,
    /// Gibt es ältere? Dann mit der ID der letzten Meldung weiterfragen.
    pub more: bool,
    /// Ungelesene insgesamt, nicht nur auf dieser Seite.
    pub unread: u32,
}

/// `GET /mitteilungen`
#[derive(Deserialize)]
pub(crate) struct MessagesReply {
    mitteilungen: Vec<MessageEntry>,
    #[serde(default)]
    weitere: bool,
    ungelesen: u32,
}

#[derive(Deserialize)]
struct MessageEntry {
    id: i64,
    kategorie: Option<String>,
    titel: Option<String>,
    text: Option<String>,
    #[serde(default)]
    gelesen: bool,
    zeit: Option<String>,
}

impl From<MessagesReply> for MessagePage {
    fn from(r: MessagesReply) -> Self {
        let message = |m: MessageEntry| Message {
            id: m.id,
            category: tidy_opt(m.kategorie.as_deref(), 40).unwrap_or_else(|| "system".into()),
            title: tidy_opt(m.titel.as_deref(), 200).unwrap_or_default(),
            text: tidy_opt(m.text.as_deref(), 4000).unwrap_or_default(),
            read: m.gelesen,
            at: time(m.zeit.as_deref()),
        };
        Self { messages: r.mitteilungen.into_iter().map(message).collect(), more: r.weitere, unread: r.ungelesen }
    }
}

/// `GET /mitteilungen/ungelesen` und `POST /mitteilungen/gelesen`
#[derive(Deserialize)]
pub(crate) struct UnreadReply {
    pub ungelesen: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn profile(v: Value) -> Profile {
        serde_json::from_value::<Konto>(v).unwrap().into()
    }

    #[test]
    fn roles_come_only_from_the_server() {
        for (rolle, role) in [
            (json!("nutzer"), Role::User),
            (json!("team"), Role::Moderator),
            (json!("owner"), Role::Owner),
            (json!("superadmin"), Role::User),
            (json!(null), Role::User),
        ] {
            assert_eq!(profile(json!({ "benutzername": "nyx", "rolle": rolle })).role, role, "{rolle}");
        }
        // Ein Name macht niemanden zum Owner.
        assert_eq!(profile(json!({ "benutzername": "owner", "anzeigename": "owner" })).role, Role::User);
    }

    #[test]
    fn gates_follow_the_rules_of_the_server() {
        let gate = |v: Value| {
            let mut k = json!({ "benutzername": "nyx" });
            k.as_object_mut().unwrap().extend(v.as_object().unwrap().clone());
            profile(k).gate
        };
        assert_eq!(gate(json!({})), None);
        assert_eq!(gate(json!({ "emailPflicht": true, "emailBestaetigt": false })), Some(Gate::Email));
        assert_eq!(gate(json!({ "emailPflicht": true, "emailBestaetigt": true })), None);
        assert_eq!(gate(json!({ "emailPflicht": false, "emailBestaetigt": false })), None);
        // Bot-Konto ohne E-Mail: Die Pflicht zählt nur, wenn DarkBot eine Adresse verlangt.
        let no_mail = |needed: bool| json!({ "emailPflicht": true, "emailNoetig": true, "zugangPflicht": needed });
        assert_eq!(gate(no_mail(true)), Some(Gate::Email));
        assert_eq!(gate(no_mail(false)), None);
        assert_eq!(gate(json!({ "faktorPflicht": true, "zweiterFaktor": false })), Some(Gate::SecondFactor));
        assert_eq!(gate(json!({ "faktorPflicht": true, "zweiterFaktor": true })), None);
    }

    #[test]
    fn linked_platforms_are_only_named_when_known() {
        let with = |d: Value| profile(json!({ "benutzername": "nyx", "darkbot": d })).platforms;
        let none = json!({ "whatsapp": null, "discord": null, "telegram": null });
        assert_eq!(with(json!(null)), None);
        assert_eq!(with(json!({ "verknuepft": false, "quelleVerfuegbar": false, "plattformen": none })), None);
        assert_eq!(with(json!({ "verknuepft": false, "quelleVerfuegbar": true, "plattformen": none })), Some(vec![]));
        // Bot nicht erreichbar, aber die Verknüpfung steht in der Datenbank der App.
        let linked =
            json!({ "whatsapp": null, "discord": { "verknuepft": true, "anzeige": "@nyx" }, "telegram": null });
        assert_eq!(
            with(json!({ "verknuepft": true, "quelleVerfuegbar": false, "plattformen": linked })),
            Some(vec![LinkedPlatform { platform: Platform::Discord, name: Some("@nyx".into()) }])
        );
    }

    #[test]
    fn an_unknown_bot_state_is_never_shown_as_connected() {
        let r: BotsReply = serde_json::from_value(json!({ "umfang": "zugeordnet", "sessions": [
            { "sitzung": "DarkBot", "nummer": "•••95", "grund": null,
              "verbindung": { "zustand": "verbunden", "text": "Verbunden", "seit": "2026-12-30T10:00:00.000Z" } },
            { "sitzung": "Neu", "nummer": null, "verbindung": { "zustand": "gibt_es_noch_nicht", "text": "?", "seit": null },
              "grund": { "code": 428, "art": "Verbindung", "kurz": "428 · Verbindung", "text": null, "zeit": null } },
        ] }))
        .unwrap();
        let bots = Bots::from(r);
        assert_eq!(bots.scope, BotScope::Assigned);
        assert_eq!((bots.bots[0].state, bots.bots[0].since), (BotState::Connected, Some(1_798_624_800)));
        assert_eq!(bots.bots[1].state, BotState::Unknown);
        assert_eq!(bots.bots[1].reason, Some(BotReason { kind: BotReasonKind::Connection, code: Some(428), at: None }));
    }

    #[test]
    fn without_a_bridge_no_platform_is_claimed_online() {
        let status = |v: Value| BotStatus::from(serde_json::from_value::<BotStatusReply>(v).unwrap());
        let up = json!({ "whatsapp": { "online": true }, "telegram": { "online": false } });
        let s = status(json!({ "bruecke": "ok", "plattformen": up, "geprueft": "2026-12-30T10:00:00.000Z" }));
        assert_eq!(s.platforms.len(), 2, "Discord meldet der Server nicht, also steht es nicht da");
        assert!(s.platforms[0].online && !s.platforms[1].online);
        let s = status(json!({ "bruecke": "unerreichbar", "plattformen": {} }));
        assert_eq!((s.bridge, s.platforms.len()), (Bridge::Unreachable, 0));
        assert_eq!(status(json!({ "bruecke": "nicht_eingerichtet", "plattformen": {} })).bridge, Bridge::NotSetUp);
    }

    #[test]
    fn texts_from_the_server_cannot_hide_anything() {
        assert_eq!(tidy("  Nyx\u{0}\u{202E} ", 60).as_deref(), Some("Nyx"));
        assert_eq!(tidy("eins\nzwei", 60).as_deref(), Some("eins\nzwei"));
        assert_eq!(tidy("äöüäöü", 3).as_deref(), Some("äöü"));
        assert_eq!(tidy(" \n ", 60), None);
    }

    #[test]
    fn views_use_the_names_of_the_interface() {
        let v = serde_json::to_value(profile(json!({ "benutzername": "nyx", "darkbotId": "DB-1", "rolle": "team" })))
            .unwrap();
        assert_eq!(
            v,
            json!({ "name": "nyx", "username": "nyx", "darkbotId": "DB-1", "role": "moderator", "gate": null, "platforms": null })
        );
        assert_eq!(serde_json::to_value(Gate::SecondFactor).unwrap(), "secondFactor");
        assert_eq!(serde_json::to_value(BotState::NeedsQr).unwrap(), "needsQr");
        assert_eq!(serde_json::to_value(Bridge::NotSetUp).unwrap(), "notSetUp");
    }
}
