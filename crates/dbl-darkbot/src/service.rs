//! Das angemeldete DarkBot-Konto: Sitzung, Abmelden und alles, was der Launcher daraus zeigt.
//!
//! - Erneuert wird immer nur einmal gleichzeitig. Wer das Zugriffstoken braucht, wartet solange.
//! - Das neue Erneuerungstoken ist gesichert, bevor das neue Zugriffstoken zum ersten Mal benutzt
//!   wird. Geht etwas dazwischen schief, gilt das alte weiter (Kulanz der API).
//! - Netz, Wartung und Bremse melden nie jemanden ab. Das tut nur eine klare Antwort von DarkBot.

use std::path::PathBuf;
use std::sync::Arc;

use dbl_auth::http::Retry;
use dbl_auth::service::{blocking, unix_now, Clock};
use dbl_auth::store::TokenStore;
use dbl_auth::{AuthResult, Secret};
use dbl_core::account::TokenKind;
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::api::{renewal_end, DarkbotClient, Issued};
use crate::file::{DarkbotFile, SavedAccount, SignedOut};
use crate::login::{Login, LoginUpdate};
use crate::view::{
    BotStatus, BotStatusReply, Bots, BotsReply, Device, DevicesReply, IchReply, MessagePage, MessagesReply, Profile,
    ServiceStatus, StatusReply, UnreadReply,
};
use crate::{DarkbotError, DarkbotResult, EndReason, Problem};

/// So viele Sekunden vor dem Ablauf wird erneuert. Zugriffstoken leben 15 Minuten.
const RENEW_BEFORE: i64 = 60;
/// Meldungen je Seite.
const PAGE: u32 = 30;

/// Wird gerufen, wenn sich etwas geändert hat, das [`DarkbotService::state`] zeigt. Darf nicht warten.
pub type OnChange = Arc<dyn Fn() + Send + Sync>;

/// Zugriffstoken dieses Laufs. Steht nur im Arbeitsspeicher.
#[derive(Clone)]
struct Access {
    /// Interne ID des Kontos, zu dem es gehört.
    account: String,
    token: Secret,
    expires_at: i64,
}

pub struct DarkbotService<S: TokenStore> {
    pub(crate) client: Arc<DarkbotClient>,
    store: Arc<S>,
    path: PathBuf,
    clock: Clock,
    on_change: OnChange,
    file_lock: Mutex<()>,
    /// Wer erneuert, an- oder abmeldet, hält diese Sperre bis zum Schluss.
    access: Mutex<Option<Access>>,
    /// Was der Server in diesem Lauf bestätigt hat, mit der ID des Kontos.
    confirmed: std::sync::Mutex<Option<(String, Profile)>>,
    pub(crate) login: std::sync::Mutex<Option<Arc<Login>>>,
}

/// Was sofort zu sagen ist, ohne DarkBot zu fragen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountState {
    /// Bleibt die Anmeldung nach dem Schließen erhalten (Schlüsselbund vorhanden)?
    pub persistent: bool,
    /// Das angemeldete Konto, Name vom letzten Kontakt mit DarkBot.
    pub account: Option<AccountName>,
    /// Vom Server in diesem Lauf bestätigt, vor allem die Rolle. `None`: noch nicht gefragt.
    pub profile: Option<Profile>,
    /// DarkBot hat die letzte Anmeldung beendet: warum und wann.
    pub signed_out: Option<SignedOut>,
    /// Laufende Anmeldung, damit die Oberfläche nach einem Neuladen weitermachen kann.
    pub login: Option<LoginUpdate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountName {
    pub name: String,
    pub username: String,
    pub darkbot_id: Option<String>,
    pub signed_in_at: i64,
    /// Liegt die Anmeldung im Schlüsselbund? Sonst gilt sie nur bis zum Schließen.
    pub kept: bool,
}

/// Ein Teil der Übersicht: entweder der Wert oder warum er fehlt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part<T> {
    pub value: Option<T>,
    pub error: Option<Problem>,
}

impl<T> From<DarkbotResult<T>> for Part<T> {
    fn from(r: DarkbotResult<T>) -> Self {
        match r {
            Ok(v) => Self { value: Some(v), error: None },
            Err(e) => Self { value: None, error: Some(e.into()) },
        }
    }
}

/// Der Stand für die DarkBot-Seite. Jeder Teil steht für sich: Fällt einer aus, bleiben die anderen.
/// Ungelesene Meldungen zählt [`DarkbotService::messages`] mit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    /// Öffentlich, auch ohne Anmeldung.
    pub service: Part<ServiceStatus>,
    pub profile: Part<Profile>,
    pub platforms: Part<BotStatus>,
    pub bots: Part<Bots>,
    pub fetched_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggedOut {
    /// Hat DarkBot das Ende bestätigt? Sonst steht das Gerät dort vielleicht noch in der Liste.
    pub confirmed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceEnded {
    /// Es war dieser Launcher: Er ist jetzt abgemeldet.
    pub current: bool,
}

#[derive(Deserialize)]
struct DeviceEndedReply {
    #[serde(default)]
    aktuell: bool,
}

impl<S: TokenStore> DarkbotService<S> {
    pub fn new(client: DarkbotClient, store: S, path: PathBuf, on_change: OnChange) -> Self {
        Self::with_clock(client, store, path, on_change, Arc::new(unix_now))
    }

    /// Mit stellbarer Uhr (Tests).
    pub fn with_clock(client: DarkbotClient, store: S, path: PathBuf, on_change: OnChange, clock: Clock) -> Self {
        Self {
            client: Arc::new(client),
            store: Arc::new(store),
            path,
            clock,
            on_change,
            file_lock: Mutex::new(()),
            access: Mutex::new(None),
            confirmed: std::sync::Mutex::new(None),
            login: std::sync::Mutex::new(None),
        }
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    pub(crate) fn changed(&self) {
        (self.on_change)();
    }

    // ── Datei und Schlüsselbund ─────────────────────────────────────────────────────────────────

    async fn file(&self) -> DarkbotResult<DarkbotFile> {
        let (path, now) = (self.path.clone(), self.now());
        Ok(blocking(move || DarkbotFile::load_or_recover(&path, now)).await?)
    }

    /// Ändert die Datei unter der Dateisperre. Geschrieben wird nur, wenn sich etwas geändert hat.
    async fn edit<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut DarkbotFile) -> T + Send + 'static,
    ) -> DarkbotResult<T> {
        let _guard = self.file_lock.lock().await;
        let (path, now) = (self.path.clone(), self.now());
        let out = blocking(move || {
            let mut file = DarkbotFile::load_or_recover(&path, now)?;
            let before = file.clone();
            let out = f(&mut file);
            if file != before {
                file.save(&path)?;
            }
            Ok(out)
        });
        Ok(out.await?)
    }

    pub(crate) async fn device_id(&self) -> DarkbotResult<String> {
        self.edit(DarkbotFile::device_id).await
    }

    async fn with_store<T: Send + 'static>(
        &self,
        id: &str,
        f: impl FnOnce(&S, &str) -> AuthResult<T> + Send + 'static,
    ) -> DarkbotResult<T> {
        let (store, id) = (self.store.clone(), id.to_string());
        Ok(blocking(move || f(&store, &id)).await?)
    }

    async fn load_token(&self, account: &SavedAccount) -> DarkbotResult<Option<Secret>> {
        // Vor dem Lesen gefragt: Kommt der Schlüsselbund gerade zurück, hieße es sonst „abgemeldet“.
        let missing = self.store.volatile_fallback();
        let token = self.with_store(&account.id, |s, id| s.load(id, TokenKind::DarkbotRefresh)).await?;
        if token.is_none() && account.in_keychain && missing {
            // Der Schlüsselbund fehlt gerade, das Token liegt noch darin. Das heißt nicht „abgemeldet“.
            return Err(DarkbotError::KeychainUnavailable("Schlüsselbund nicht erreichbar".into()));
        }
        Ok(token)
    }

    async fn save_token(&self, id: &str, token: &Secret) -> DarkbotResult<()> {
        let token = token.clone();
        self.with_store(id, move |s, id| s.save(id, TokenKind::DarkbotRefresh, &token)).await
    }

    async fn delete_token(&self, id: &str) -> DarkbotResult<()> {
        self.with_store(id, |s, id| s.delete(id, TokenKind::DarkbotRefresh)).await
    }

    async fn recheck(&self) -> DarkbotResult<()> {
        let store = self.store.clone();
        Ok(blocking(move || store.recheck()).await?)
    }

    /// „Erneut versuchen“, wenn der Schlüsselbund fehlte. Ist er jetzt da, liegt danach auch dort, was
    /// bisher nur im Arbeitsspeicher stand.
    pub async fn retry_keychain(&self) -> DarkbotResult<()> {
        self.recheck().await?;
        // Wer gerade an- oder abmeldet, soll erst fertig sein.
        let _slot = self.access.lock().await;
        let noted = self.edit(|file| {
            if let Some(account) = &mut file.account {
                account.in_keychain = true;
            }
        });
        let noted = noted.await;
        self.changed();
        noted
    }

    // ── Sitzung ─────────────────────────────────────────────────────────────────────────────────

    /// Ein brauchbares Zugriffstoken. `rejected` hat DarkBot eben abgelehnt.
    async fn access(&self, rejected: Option<&Secret>) -> DarkbotResult<Access> {
        let mut slot = self.access.lock().await;
        let usable = |a: &&Access| rejected != Some(&a.token) && a.expires_at - RENEW_BEFORE > self.now();
        if let Some(a) = slot.as_ref().filter(usable) {
            return Ok(a.clone());
        }
        self.renew(&mut slot).await
    }

    async fn renew(&self, slot: &mut Option<Access>) -> DarkbotResult<Access> {
        let Some(account) = self.file().await?.account else {
            *slot = None;
            return Err(DarkbotError::SignedOut);
        };
        let Some(refresh) = self.load_token(&account).await? else {
            return Err(self.ended(slot, &account.id, EndReason::TokenMissing).await);
        };
        let pair = match self.client.renew(&refresh).await {
            Ok(p) => p,
            Err(e) => {
                return Err(match renewal_end(&e) {
                    Some(reason) => self.ended(slot, &account.id, reason).await,
                    None => e.into(),
                })
            }
        };
        // Erst sichern, dann benutzen. Scheitert das Sichern, verfällt das neue Paar unbenutzt, und
        // beim nächsten Mal nimmt DarkBot das alte Token noch einmal an.
        self.save_token(&account.id, &pair.refresh).await?;
        let access =
            Access { account: account.id, token: pair.access, expires_at: self.now().saturating_add(pair.lifetime) };
        *slot = Some(access.clone());
        Ok(access)
    }

    /// DarkBot hat die Sitzung beendet: Token löschen, Grund merken, Oberfläche wecken.
    async fn ended(&self, slot: &mut Option<Access>, id: &str, reason: EndReason) -> DarkbotError {
        *slot = None;
        let _ = self.delete_token(id).await; // ohnehin wertlos
        let (id, at) = (id.to_string(), self.now());
        let _ = self
            .edit(move |file| {
                if file.is_account(&id) {
                    file.account = None;
                    file.signed_out = Some(SignedOut { reason, at });
                }
            })
            .await;
        self.changed();
        DarkbotError::SessionEnded(reason)
    }

    /// Anfrage im Namen des Kontos. Ein abgelaufenes Zugriffstoken wird dabei einmal erneuert.
    /// Liefert auch die ID des Kontos, für das die Antwort gilt.
    async fn signed<T: DeserializeOwned>(
        &self,
        retry: Retry,
        request: (Method, &str, Option<&Value>),
    ) -> DarkbotResult<(T, String)> {
        let mut access = self.access(None).await?;
        let mut again = false;
        loop {
            let e = match self.client.signed(&access.token, retry, request.clone()).await {
                Ok(v) => return Ok((v, access.account)),
                Err(e) => e,
            };
            if let Some(reason) = e.ended() {
                let mut slot = self.access.lock().await;
                if slot.as_ref().is_some_and(|a| a.token == access.token) {
                    return Err(self.ended(&mut slot, &access.account, reason).await);
                }
                // Inzwischen neu angemeldet oder schon abgemeldet: mit dem jetzigen Stand noch einmal.
            } else if !e.needs_renewal() {
                return Err(e.into());
            }
            if again {
                return Err(e.into());
            }
            access = self.access(Some(&access.token)).await?;
            again = true;
        }
    }

    /// Liest etwas im Namen des Kontos. Wurde inzwischen ab- oder umgemeldet, gilt die Antwort nicht
    /// mehr: Sonst stünden Daten des alten Kontos beim neuen.
    async fn read<T: DeserializeOwned>(&self, path: &str) -> DarkbotResult<(T, String)> {
        let (value, account) = self.signed(Retry::Safe, (Method::GET, path, None)).await?;
        let current = self.access.lock().await.as_ref().is_some_and(|a| a.account == account);
        current.then_some((value, account)).ok_or(DarkbotError::SignedOut)
    }

    /// Speichert eine bestätigte Anmeldung. Eine vorherige wird ersetzt und beim Server beendet.
    pub(crate) async fn adopt(&self, issued: &Issued, expires_at: i64) -> DarkbotResult<()> {
        let mut slot = self.access.lock().await;
        let id = Uuid::new_v4().to_string();
        self.save_token(&id, &issued.pair.refresh).await?;
        let account = SavedAccount {
            id: id.clone(),
            name: issued.profile.name.clone(),
            username: issued.profile.username.clone(),
            darkbot_id: issued.profile.darkbot_id.clone(),
            signed_in_at: self.now(),
            in_keychain: !self.store.volatile_fallback(),
        };
        let replaced = self.edit(move |file| {
            file.signed_out = None;
            file.account.replace(account)
        });
        let old = match replaced.await {
            Ok(old) => old,
            Err(e) => {
                let _ = self.delete_token(&id).await;
                return Err(e);
            }
        };
        let access = Access { account: id.clone(), token: issued.pair.access.clone(), expires_at };
        let old_access = slot.replace(access);
        self.confirm(&id, &issued.profile);
        if let Some(old) = old {
            let refresh = self.load_token(&old).await.ok().flatten();
            let _ = self.delete_token(&old.id).await;
            let access = old_access.filter(|a| a.account == old.id).map(|a| a.token);
            let client = self.client.clone();
            tokio::spawn(async move { client.revoke(access.as_ref(), refresh.as_ref()).await });
        }
        Ok(())
    }

    /// Meldet dieses Gerät ab: beim Server, im Schlüsselbund und in der Datei. Ist DarkBot nicht
    /// erreichbar, wird trotzdem hier abgemeldet. `anyway`: auch ohne Schlüsselbund; das Token bleibt
    /// dann dort liegen, und DarkBot erfährt vielleicht nichts davon.
    pub async fn logout(&self, anyway: bool) -> DarkbotResult<LoggedOut> {
        let mut slot = self.access.lock().await;
        let Some(account) = self.file().await?.account else { return Ok(LoggedOut { confirmed: true }) };
        let refresh = match self.load_token(&account).await {
            Err(DarkbotError::KeychainUnavailable(_)) if anyway => None,
            Err(DarkbotError::KeychainUnavailable(_)) => {
                // Vielleicht ist er inzwischen da.
                self.recheck().await?;
                self.load_token(&account).await?
            }
            known => known?,
        };
        let access = slot.take().filter(|a| a.account == account.id).map(|a| a.token);
        let confirmed = self.client.revoke(access.as_ref(), refresh.as_ref()).await;
        match self.delete_token(&account.id).await {
            Err(e) if !confirmed && !anyway => return Err(e),
            _ => {}
        }
        self.edit(|file| {
            file.account = None;
            file.signed_out = None;
        })
        .await?;
        self.changed();
        Ok(LoggedOut { confirmed })
    }

    /// Beim Beenden: Was nur im Arbeitsspeicher liegt, auch bei DarkBot beenden. Das sind eine Anmeldung,
    /// zu der noch niemand Ja gesagt hat, und ein Konto ohne Schlüsselbund. Sonst stünde dort ein Gerät,
    /// das es nicht gibt.
    pub async fn shut_down(&self) {
        tokio::join!(self.login_cancel(None), self.end_unsaved());
    }

    async fn end_unsaved(&self) {
        // Zuerst die Sperre: So wird auch ein Abmelden noch fertig, das gerade läuft.
        let mut slot = self.access.lock().await;
        if !self.store.volatile_fallback() {
            return; // Im Schlüsselbund bleibt die Anmeldung erhalten.
        }
        let Ok(DarkbotFile { account: Some(account), .. }) = self.file().await else { return };
        let Ok(Some(refresh)) = self.load_token(&account).await else { return };
        let access = slot.take().filter(|a| a.account == account.id).map(|a| a.token);
        // Ohne Bestätigung bleibt der Eintrag: Der nächste Start findet kein Token dazu und sagt es.
        if self.client.revoke(access.as_ref(), Some(&refresh)).await {
            let _ = self.edit(|file| file.account = None).await;
        }
    }

    // ── Lesen ───────────────────────────────────────────────────────────────────────────────────

    /// Merkt sich, was der Server über dieses Konto sagt. `true`, wenn es neu ist.
    fn confirm(&self, id: &str, profile: &Profile) -> bool {
        let new = Some((id.to_string(), profile.clone()));
        match self.confirmed.lock() {
            Ok(mut slot) if *slot != new => {
                *slot = new;
                true
            }
            _ => false,
        }
    }

    pub async fn state(&self) -> DarkbotResult<AccountState> {
        let file = self.file().await?;
        let confirmed = self.confirmed.lock().ok().and_then(|slot| slot.clone());
        Ok(AccountState {
            persistent: !self.store.volatile_fallback(),
            profile: confirmed.filter(|(id, _)| file.is_account(id)).map(|(_, p)| p),
            account: file.account.map(|a| AccountName {
                name: a.name,
                username: a.username,
                darkbot_id: a.darkbot_id,
                signed_in_at: a.signed_in_at,
                kept: a.in_keychain,
            }),
            signed_out: file.signed_out,
            login: self.login_update(),
        })
    }

    /// Fragt DarkBot nach dem eigenen Konto: Name, Rolle, was noch fehlt.
    pub async fn profile(&self) -> DarkbotResult<Profile> {
        let (r, id): (IchReply, _) = self.read("/ich").await?;
        let profile = Profile::from(r.konto);
        let (wanted, p) = (id.clone(), profile.clone());
        let known = self.edit(move |file| {
            let Some(a) = file.account.as_mut().filter(|a| a.id == wanted) else { return false };
            (a.name, a.username, a.darkbot_id) = (p.name, p.username, p.darkbot_id);
            true
        });
        // Nur „inzwischen abgemeldet“ zählt; eine volle Platte macht die Antwort nicht falsch.
        if known.await.unwrap_or(true) && self.confirm(&id, &profile) {
            self.changed();
        }
        Ok(profile)
    }

    /// „verboten“ heißt je nach Konto etwas anderes. Die Angaben im Konto sagen, was fehlt.
    async fn explain(&self, e: DarkbotError) -> DarkbotError {
        if e != DarkbotError::Forbidden {
            return e;
        }
        match self.profile().await {
            Ok(Profile { gate: Some(gate), .. }) => gate.into(),
            _ => e,
        }
    }

    pub async fn overview(&self) -> Overview {
        let (service, profile) = tokio::join!(self.client.public::<StatusReply>("/status"), self.profile());
        let service = service.map(ServiceStatus::from).map_err(DarkbotError::from).into();
        // Ohne freigeschaltetes Konto lehnt DarkBot den Rest ohnehin ab: gar nicht erst fragen.
        let missing = match &profile {
            Ok(p) => p.gate.map(DarkbotError::from),
            Err(e) => Some(e.clone()),
        };
        let (platforms, bots) = match missing {
            Some(e) => (Err(e.clone()), Err(e)),
            None => tokio::join!(self.platforms(), self.bots()),
        };
        Overview {
            service,
            profile: profile.into(),
            platforms: platforms.into(),
            bots: bots.into(),
            fetched_at: self.now(),
        }
    }

    async fn platforms(&self) -> DarkbotResult<BotStatus> {
        let (r, _): (BotStatusReply, _) = self.read("/darkbot/status").await?;
        Ok(r.into())
    }

    /// Nur für freigeschaltete Konten: Dort heißt „verboten“, dass kein Bot zugeordnet ist.
    async fn bots(&self) -> DarkbotResult<Bots> {
        match self.read::<BotsReply>("/bot-antraege/sessions").await {
            Ok((r, _)) => Ok(r.into()),
            Err(DarkbotError::Forbidden) => Ok(Bots::none_assigned()),
            Err(e) => Err(e),
        }
    }

    /// Eine Seite Meldungen, neueste zuerst. `before`: ID der ältesten schon gezeigten.
    pub async fn messages(&self, before: Option<i64>) -> DarkbotResult<MessagePage> {
        let older = before.filter(|id| *id > 0).map(|id| format!("&vor={id}")).unwrap_or_default();
        let path = format!("/mitteilungen?anzahl={PAGE}{older}");
        match self.read::<MessagesReply>(&path).await {
            Ok((r, _)) => Ok(r.into()),
            Err(e) => Err(self.explain(e).await),
        }
    }

    /// Markiert Meldungen als gelesen (`None`: alle) und liefert, wie viele ungelesen bleiben.
    pub async fn messages_read(&self, ids: Option<&[i64]>) -> DarkbotResult<u32> {
        let body = ids.map_or_else(|| json!({ "alle": true }), |ids| json!({ "ids": ids }));
        let request = (Method::POST, "/mitteilungen/gelesen", Some(&body));
        match self.signed::<UnreadReply>(Retry::Safe, request).await {
            Ok((r, _)) => Ok(r.ungelesen),
            Err(e) => Err(self.explain(e).await),
        }
    }

    /// Alle Geräte, die an diesem Konto angemeldet sind.
    pub async fn devices(&self) -> DarkbotResult<Vec<Device>> {
        let (r, _): (DevicesReply, _) = self.read("/sitzungen").await?;
        Ok(r.sitzungen.into_iter().map(Device::from).collect())
    }

    /// Meldet ein einzelnes Gerät ab.
    pub async fn end_device(&self, id: &str) -> DarkbotResult<DeviceEnded> {
        // Die ID landet im Pfad: nur echte Kennungen.
        let id = Uuid::parse_str(id).map_err(|_| DarkbotError::NotFound)?;
        let path = format!("/sitzungen/{id}");
        // Nicht wiederholen: Kam nur die Antwort nicht an, hieße es sonst „gibt es nicht“.
        let request = (Method::DELETE, path.as_str(), None);
        let (r, account): (DeviceEndedReply, _) = self.signed(Retry::ConnectOnly, request).await?;
        if r.aktuell {
            // Der Server hat uns gerade abgemeldet, hier also nur noch aufräumen.
            let mut slot = self.access.lock().await;
            if slot.as_ref().is_some_and(|a| a.account == account) {
                *slot = None;
            }
            let _ = self.delete_token(&account).await;
            self.edit(move |file| {
                // Auch ohne Konto: Eine gleichzeitige Anfrage kann das Ende schon bemerkt haben, aber
                // hier war es Absicht und braucht keinen Hinweis.
                if file.account.is_none() || file.is_account(&account) {
                    file.account = None;
                    file.signed_out = None;
                }
            })
            .await?;
            self.changed();
        }
        Ok(DeviceEnded { current: r.aktuell })
    }
}
