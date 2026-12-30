//! Anmelden: im Browser bestätigen oder mit dem Code aus dem Bot-Befehl `\login`, dann der zweite
//! Schritt (falls das Konto einen hat) und zuletzt „Bist du das?“.
//!
//! Erst nach dem Ja wird etwas gespeichert. Bei Nein oder Abbruch beendet der Launcher eine schon
//! ausgestellte Sitzung sofort wieder. Vorgänge und Tokens bleiben in Rust; die Oberfläche kennt nur
//! die `attempt_id` und was sie anzeigen soll. Es läuft höchstens ein Versuch.

use std::sync::Arc;
use std::time::Duration;

use dbl_auth::store::TokenStore;
use dbl_auth::{CancelToken, Secret};
use serde::Serialize;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::api::{first_step_error, second_step_error, Answer, DarkbotClient, Issued, Resent, Second, SecondWay};
use crate::service::DarkbotService;
use crate::view::Profile;
use crate::{DarkbotError, DarkbotResult};

/// So lange nach dem Ablauf wird noch gefragt, damit zuerst der Server „abgelaufen“ sagt.
const GRACE_SECS: i64 = 10;

/// Was die Oberfläche gerade zeigen soll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LoginStep {
    /// Im Browser bestätigen: Dort die Prüfzahl eintippen.
    Browser {
        /// Für „Link kopieren“, falls der Browser nicht aufging. Wirkt nur zusammen mit der Prüfzahl.
        url: String,
        number: String,
        expires_at: i64,
        browser_opened: bool,
        /// Der Link ist offen, es fehlt nur noch die Prüfzahl.
        seen: bool,
    },
    Second {
        way: SecondWay,
        expires_at: i64,
        /// Neues Gerät: Diese Zahl auf dem bekannten Gerät eintippen.
        number: Option<String>,
        /// Neues Gerät: Ein Code ist per E-Mail unterwegs.
        mail: bool,
        /// Neues Gerät: Ein bekanntes Gerät kann freigeben.
        approval: bool,
    },
    /// „Bist du das?“
    Confirm {
        profile: Profile,
        /// DarkBot hat mit diesem Code ein neues Konto angelegt.
        new_account: bool,
    },
}

impl LoginStep {
    /// Muss jemand [`DarkbotService::login_wait`] laufen lassen?
    pub fn waits(&self) -> bool {
        matches!(self, Self::Browser { .. } | Self::Second { approval: true, .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginUpdate {
    pub attempt_id: String,
    pub step: LoginStep,
}

/// „Code noch einmal schicken“.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeResent {
    /// Worüber der Code kommt: `whatsapp`, `discord` oder `telegram`.
    pub channel: Option<String>,
    /// So viele Sekunden, bis es noch einmal geht.
    pub next_in: Option<u64>,
    /// DarkBot konnte nicht zustellen und lässt ohne Code weitermachen.
    pub login: Option<LoginUpdate>,
}

/// Wo ein Versuch steht, mit allem, was nicht an die Oberfläche geht.
enum Stage {
    /// Noch keine Antwort.
    Starting,
    Browser {
        ticket: Secret,
        expires_at: i64,
        poll: Duration,
    },
    Second {
        second: Second,
        expires_at: i64,
    },
    /// Ausgestellt, aber noch nicht bestätigt und nirgends gespeichert.
    Confirm {
        issued: Box<Issued>,
        access_expires_at: i64,
    },
    /// Vorbei: übernommen, abgebrochen oder gescheitert.
    Closed,
}

struct Progress {
    stage: Stage,
    /// Fragt gerade schon jemand nach?
    polling: bool,
}

/// Ein Versuch. Alle Anfragen dazu laufen nacheinander (Sperre um `progress`), damit sich Eingabe und
/// Freigabe auf dem anderen Gerät nicht gegenseitig den Vorgang wegnehmen.
pub(crate) struct Login {
    id: String,
    cancel: CancelToken,
    progress: Mutex<Progress>,
    /// Zuletzt Gezeigtes, lesbar auch während eine Anfrage läuft.
    shown: std::sync::Mutex<Option<LoginStep>>,
}

impl Login {
    fn new() -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            cancel: CancelToken::new(),
            progress: Mutex::new(Progress { stage: Stage::Starting, polling: false }),
            shown: std::sync::Mutex::new(None),
        }
    }

    fn show(&self, step: LoginStep) -> LoginUpdate {
        if let Ok(mut shown) = self.shown.lock() {
            *shown = Some(step.clone());
        }
        LoginUpdate { attempt_id: self.id.clone(), step }
    }

    fn update(&self) -> Option<LoginUpdate> {
        let step = self.shown.lock().ok()?.clone()?;
        Some(LoginUpdate { attempt_id: self.id.clone(), step })
    }

    /// Beendet den Versuch. Wartet auf eine laufende Anfrage, denn auch die kann noch eine Sitzung
    /// ausstellen, und meldet eine nicht bestätigte Sitzung beim Server wieder ab.
    async fn close(&self, client: &DarkbotClient) {
        self.cancel.cancel();
        let stage = std::mem::replace(&mut self.progress.lock().await.stage, Stage::Closed);
        if let Stage::Confirm { issued, .. } = stage {
            client.revoke(Some(&issued.pair.access), Some(&issued.pair.refresh)).await;
        }
    }

    /// Übernimmt eine Antwort. `None`: nichts Neues zu zeigen.
    fn advance(&self, progress: &mut Progress, answer: Answer, now: i64) -> Option<LoginUpdate> {
        match answer {
            Answer::Waiting => None,
            Answer::Opened => match self.update()?.step {
                LoginStep::Browser { url, number, expires_at, browser_opened, seen: false } => {
                    Some(self.show(LoginStep::Browser { url, number, expires_at, browser_opened, seen: true }))
                }
                _ => None,
            },
            Answer::Second(second) => {
                let expires_at = now.saturating_add(second.valid_secs);
                let step = LoginStep::Second {
                    way: second.way,
                    expires_at,
                    number: second.number.clone(),
                    mail: second.mail,
                    approval: second.approval,
                };
                progress.stage = Stage::Second { second, expires_at };
                Some(self.show(step))
            }
            Answer::Issued(issued) => {
                let step = LoginStep::Confirm { profile: issued.profile.clone(), new_account: issued.new_account };
                let access_expires_at = now.saturating_add(issued.pair.lifetime);
                progress.stage = Stage::Confirm { issued, access_expires_at };
                Some(self.show(step))
            }
        }
    }
}

/// Bringt eine Eingabe wie `dark abcd efgh` in die Form `DARK-ABCD-EFGH`. Alles andere wird gar nicht
/// erst gesendet: DarkBot zählt falsche Codes mit.
fn normal_code(input: &str) -> Option<Secret> {
    let plain: String = input.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_uppercase();
    let code = plain.strip_prefix("DARK").filter(|c| c.len() == 8)?;
    Some(Secret::new(format!("DARK-{}-{}", &code[..4], &code[4..])))
}

/// Damit ist der Versuch vorbei; bei allen anderen Fehlern darf man es im selben Schritt noch einmal
/// probieren (Tippfehler, Netz, Bremse).
fn is_final(e: &DarkbotError) -> bool {
    matches!(e, DarkbotError::LoginExpired | DarkbotError::LoginRejected { .. } | DarkbotError::AccountLocked { .. })
}

impl<S: TokenStore> DarkbotService<S> {
    /// Neuer Versuch. Ein laufender wird ersetzt und im Hintergrund sauber beendet.
    fn begin(&self) -> Arc<Login> {
        let login = Arc::new(Login::new());
        let old = self.login.lock().ok().and_then(|mut slot| slot.replace(login.clone()));
        if let Some(old) = old {
            old.cancel.cancel();
            let client = self.client.clone();
            tokio::spawn(async move { old.close(&client).await });
        }
        login
    }

    fn running(&self, attempt: &str) -> DarkbotResult<Arc<Login>> {
        let current = self.login.lock().ok().and_then(|slot| slot.clone());
        current.filter(|l| l.id == attempt).ok_or(DarkbotError::Cancelled)
    }

    fn forget(&self, login: &Login) {
        if let Ok(mut slot) = self.login.lock() {
            if slot.as_ref().is_some_and(|l| l.id == login.id) {
                *slot = None;
            }
        }
    }

    pub(crate) fn login_update(&self) -> Option<LoginUpdate> {
        self.login.lock().ok()?.as_ref()?.update()
    }

    /// Weg A: im Browser bestätigen. `open` öffnet den Systembrowser. Danach wartet
    /// [`Self::login_wait`] auf die Bestätigung.
    pub async fn login_browser(&self, open: impl FnOnce(&str) -> Result<(), String>) -> DarkbotResult<LoginUpdate> {
        let login = self.begin();
        let started = async {
            let device = self.device_id().await?;
            let mut progress = login.progress.lock().await;
            let start = self.client.qr_start(&login.cancel, &device).await.map_err(first_step_error)?;
            // Nur DarkBots eigene Seite kommt in den Browser.
            let url = self.client.allowed_link(&start.link);
            let url = url.ok_or_else(|| DarkbotError::Unexpected("link".into()))?;
            login.cancel.check()?;
            let expires_at = self.now().saturating_add(start.valid_secs);
            progress.stage = Stage::Browser { ticket: start.ticket, expires_at, poll: start.poll };
            let browser_opened = open(&url).is_ok();
            Ok(login.show(LoginStep::Browser { url, number: start.number, expires_at, browser_opened, seen: false }))
        }
        .await;
        if started.is_err() {
            self.forget(&login);
        }
        started
    }

    /// Weg B: Code aus dem Bot-Befehl `\login`. `consent` ist die Zustimmung zu Datenschutz,
    /// Nutzungsbedingungen und Mindestalter. Ohne sie wird nichts gesendet, der Code bleibt gültig.
    pub async fn login_code(&self, code: &str, consent: bool) -> DarkbotResult<LoginUpdate> {
        if !consent {
            return Err(DarkbotError::ConsentMissing);
        }
        let code = normal_code(code).ok_or(DarkbotError::CodeFormat)?;
        let login = self.begin();
        let started = async {
            let device = self.device_id().await?;
            let mut progress = login.progress.lock().await;
            login.cancel.check()?;
            let answer = self.client.bot_code(&code, &device).await.map_err(first_step_error)?;
            let update = login.advance(&mut progress, answer, self.now());
            // Inzwischen abgebrochen? Dann meldet `close` die Sitzung gleich wieder ab.
            login.cancel.check()?;
            update.ok_or_else(|| DarkbotError::Unexpected("status".into()))
        }
        .await;
        if started.is_err() {
            self.forget(&login);
        }
        started
    }

    /// Zweiter Schritt: Passwort oder Code, je nach [`LoginStep::Second`]. Nach einem Tippfehler darf
    /// man es noch einmal versuchen, nach fünf falschen beendet DarkBot den Versuch.
    pub async fn login_second(&self, attempt: &str, input: &Secret) -> DarkbotResult<LoginUpdate> {
        let login = self.running(attempt)?;
        let mut progress = login.progress.lock().await;
        login.cancel.check()?;
        let second = match &progress.stage {
            Stage::Second { second, .. } => second,
            // Die Freigabe auf dem anderen Gerät war schneller als die Eingabe.
            Stage::Confirm { .. } => return login.update().ok_or(DarkbotError::LoginExpired),
            _ => return Err(DarkbotError::LoginExpired),
        };
        if input.expose().trim().is_empty() {
            let password = second.way == SecondWay::Password;
            return Err(if password { DarkbotError::PasswordWrong } else { DarkbotError::CodeWrong });
        }
        match self.client.second_step(second.way, &second.ticket, input).await.map_err(second_step_error) {
            Ok(answer) => {
                let update = login.advance(&mut progress, answer, self.now());
                login.cancel.check()?;
                update.ok_or_else(|| DarkbotError::Unexpected("status".into()))
            }
            Err(e) => {
                if is_final(&e) {
                    progress.stage = Stage::Closed;
                    self.forget(&login);
                }
                Err(e)
            }
        }
    }

    /// Nur für [`SecondWay::Bot`]: DarkBot schickt den Code noch einmal.
    pub async fn login_resend(&self, attempt: &str) -> DarkbotResult<CodeResent> {
        let login = self.running(attempt)?;
        let mut progress = login.progress.lock().await;
        login.cancel.check()?;
        let ticket = match &progress.stage {
            Stage::Second { second, .. } if second.way == SecondWay::Bot => &second.ticket,
            _ => return Err(DarkbotError::LoginExpired),
        };
        match self.client.resend(ticket).await.map_err(second_step_error) {
            Ok(Resent::Sent { channel, next_in }) => Ok(CodeResent { channel, next_in, login: None }),
            Ok(Resent::Skipped(answer)) => {
                let update = login.advance(&mut progress, answer, self.now());
                login.cancel.check()?;
                Ok(CodeResent { channel: None, next_in: None, login: update })
            }
            Err(e) => {
                if is_final(&e) {
                    progress.stage = Stage::Closed;
                    self.forget(&login);
                }
                Err(e)
            }
        }
    }

    /// Wartet auf die Bestätigung im Browser bzw. auf einem bekannten Gerät und meldet jeden neuen
    /// Schritt. Endet, sobald wieder der Nutzer dran ist. Ein Fehler (außer `Cancelled`) beendet den
    /// Versuch. Läuft das Warten schon, kehrt ein zweiter Aufruf sofort zurück.
    pub async fn login_wait(&self, attempt: &str, on_step: &(dyn Fn(LoginUpdate) + Send + Sync)) -> DarkbotResult<()> {
        let login = self.running(attempt)?;
        if std::mem::replace(&mut login.progress.lock().await.polling, true) {
            return Ok(());
        }
        self.poll(&login, on_step).await
    }

    async fn poll(&self, login: &Login, on_step: &(dyn Fn(LoginUpdate) + Send + Sync)) -> DarkbotResult<()> {
        // Zusätzliche Pause, wenn DarkBot bremst.
        let mut extra = Duration::ZERO;
        loop {
            let pause = {
                let mut progress = login.progress.lock().await;
                match &progress.stage {
                    Stage::Browser { poll, .. } => *poll,
                    Stage::Second { second, .. } if second.approval => self.client.poll_every(None),
                    _ => {
                        progress.polling = false;
                        return Ok(());
                    }
                }
            };
            let sleep = async {
                tokio::time::sleep(pause + extra).await;
                Ok(())
            };
            login.cancel.guard(sleep).await?;

            let mut progress = login.progress.lock().await;
            login.cancel.check()?;
            let (answer, expires_at) = match &progress.stage {
                Stage::Browser { ticket, expires_at, .. } => {
                    (self.client.qr_status(ticket).await.map_err(first_step_error), *expires_at)
                }
                Stage::Second { second, expires_at } if second.approval => {
                    (self.client.approval(&second.ticket).await.map_err(second_step_error), *expires_at)
                }
                _ => continue, // Die Eingabe war schneller; oben endet das Warten.
            };
            extra = Duration::ZERO;
            let failed = match answer {
                Ok(answer) => {
                    let update = login.advance(&mut progress, answer, self.now());
                    login.cancel.check()?;
                    if let Some(update) = update {
                        drop(progress);
                        on_step(update);
                        continue;
                    }
                    None
                }
                // Kurzer Aussetzer: weiterfragen, solange der Vorgang noch gilt.
                Err(DarkbotError::Offline(_) | DarkbotError::Unavailable(_)) => None,
                Err(DarkbotError::RateLimited { retry_after }) => {
                    extra = Duration::from_secs(retry_after.unwrap_or(5).min(60));
                    None
                }
                Err(e) => Some(e),
            };
            let over = self.now() > expires_at.saturating_add(GRACE_SECS);
            if let Some(e) = failed.or_else(|| over.then_some(DarkbotError::LoginExpired)) {
                progress.stage = Stage::Closed;
                self.forget(login);
                return Err(e);
            }
        }
    }

    /// „Ja, das bin ich“: jetzt erst speichern. Klappt das nicht (Schlüsselbund gesperrt), bleibt der
    /// Schritt offen und ein zweites Ja geht.
    pub async fn login_confirm(&self, attempt: &str) -> DarkbotResult<()> {
        let login = self.running(attempt)?;
        let mut progress = login.progress.lock().await;
        login.cancel.check()?;
        let Stage::Confirm { issued, access_expires_at } = &progress.stage else {
            return Err(DarkbotError::LoginExpired);
        };
        self.adopt(issued, *access_expires_at).await?;
        progress.stage = Stage::Closed;
        drop(progress);
        self.forget(&login);
        self.changed();
        Ok(())
    }

    /// „Abbrechen“ und „Nein, das bin ich nicht“. `None` meint den laufenden Versuch, auch wenn seine
    /// ID noch unterwegs ist. Unbekannte Versuche werden übergangen.
    pub async fn login_cancel(&self, attempt: Option<&str>) {
        let current = self.login.lock().ok().and_then(|slot| slot.clone());
        if let Some(login) = current.filter(|l| attempt.is_none_or(|id| l.id == id)) {
            login.cancel.cancel();
            self.forget(&login);
            login.close(&self.client).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_accepted_the_way_people_type_them() {
        let code = |s: &str| normal_code(s).map(|c| c.expose().to_string());
        for good in ["DARK-ABCD-EFGH", "dark abcd efgh", " DarkAbcdEfgh ", "DARK–ABCD–EFGH", "dark-abcd efgh\n"] {
            assert_eq!(code(good).as_deref(), Some("DARK-ABCD-EFGH"), "{good}");
        }
        for bad in ["", "DARK", "ABCD-EFGH", "DARK-ABCD", "DARK-ABCD-EFGHJ", "ABCD-EFGH-DARK", "DÄRK-ABCD-EFGH"] {
            assert_eq!(code(bad), None, "{bad}");
        }
    }

    #[test]
    fn steps_for_the_interface() {
        let step = LoginStep::Second {
            way: SecondWay::Device,
            expires_at: 5,
            number: Some("42".into()),
            mail: true,
            approval: true,
        };
        assert!(step.waits());
        assert_eq!(
            serde_json::to_value(LoginUpdate { attempt_id: "a".into(), step }).unwrap(),
            serde_json::json!({ "attemptId": "a", "step": {
                "kind": "second", "way": "device", "expiresAt": 5, "number": "42", "mail": true, "approval": true } })
        );
    }
}
