//! Fehler des DarkBot-Kontos: stabiler Code für die Oberfläche, deutscher Text fürs Protokoll.
//! Hier steht nie ein Token, ein Code, ein Passwort oder der Inhalt einer Antwort.

use dbl_auth::AuthError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::view::Gate;

pub type DarkbotResult<T> = Result<T, DarkbotError>;

/// Warum dieses Gerät nicht mehr angemeldet ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EndReason {
    /// Auf einem anderen Gerät beendet, Passwort geändert oder DarkBot kennt die Anmeldung nicht mehr.
    Ended,
    /// DarkBot hat sie zur Sicherheit beendet: Ein verbrauchtes Token kam noch einmal.
    Security,
    /// Zu lange nicht benutzt.
    Expired,
    /// Der Eintrag im Schlüsselbund ist weg.
    TokenMissing,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DarkbotError {
    #[error("Anmeldung abgebrochen.")]
    Cancelled,

    #[error("Keine Verbindung zu DarkBot.")]
    Offline(String),

    #[error("DarkBot ist gerade nicht erreichbar (HTTP {0}).")]
    Unavailable(u16),

    /// Die API läuft, aber der Bot dahinter antwortet nicht oder ist nicht eingerichtet.
    #[error("Der Bot antwortet gerade nicht.")]
    BotUnreachable(String),

    #[error("DarkBot wird gerade gewartet.")]
    Maintenance { notice: Option<String> },

    #[error("Zu viele Versuche in kurzer Zeit.")]
    RateLimited { retry_after: Option<u64> },

    #[error("Kein DarkBot-Konto angemeldet.")]
    SignedOut,

    #[error("Die Anmeldung beim DarkBot-Konto ist beendet.")]
    SessionEnded(EndReason),

    #[error("Dieses DarkBot-Konto ist gesperrt.")]
    AccountLocked { notice: Option<String> },

    #[error("Die E-Mail-Adresse dieses DarkBot-Kontos ist noch nicht bestätigt.")]
    EmailUnconfirmed,

    #[error("Dieses DarkBot-Konto braucht zuerst die zweistufige Anmeldung.")]
    SecondFactorRequired,

    #[error("Dafür fehlt diesem DarkBot-Konto die Berechtigung.")]
    Forbidden,

    #[error("Das gibt es bei DarkBot nicht mehr.")]
    NotFound,

    #[error("Ohne Zustimmung geht die Anmeldung nicht.")]
    ConsentMissing,

    /// Schon hier erkannt, es wurde nichts gesendet.
    #[error("Das ist kein vollständiger DarkBot-Code.")]
    CodeFormat,

    #[error("Der Code stimmt nicht oder ist abgelaufen.")]
    CodeWrong,

    #[error("Das Passwort stimmt nicht.")]
    PasswordWrong,

    #[error("Diese Anmeldung ist abgelaufen.")]
    LoginExpired,

    #[error("DarkBot hat die Anmeldung abgelehnt.")]
    LoginRejected { notice: Option<String> },

    #[error("DarkBot verlangt einen zweiten Schritt, den dieser Launcher nicht kennt.")]
    SecondStepUnknown,

    #[error("Der Schlüsselbund des Systems ist nicht verfügbar: {0}")]
    KeychainUnavailable(String),

    #[error("darkbot.json ließ sich nicht lesen oder schreiben: {0}")]
    Storage(String),

    #[error("Der Browser konnte nicht geöffnet werden: {0}")]
    BrowserOpenFailed(String),

    /// Der Browser bleibt zu: Dort stünde nur eine Fehlerseite.
    #[error("DarkBots Seite zum Bestätigen im Browser gibt es gerade nicht.")]
    BrowserPageMissing,

    #[error("DarkBot hat unerwartet geantwortet ({0}).")]
    Unexpected(String),
}

/// Jeder Code, den die Oberfläche übersetzen muss. Gleiche Bedeutung heißt gleich wie in `dbl-auth`.
pub const ALL_CODES: [&str; 25] = [
    "LOGIN_CANCELLED",
    "NETWORK_OFFLINE",
    "SERVICE_UNAVAILABLE",
    "BOT_UNREACHABLE",
    "MAINTENANCE",
    "RATE_LIMITED",
    "SIGNED_OUT",
    "SESSION_ENDED",
    "ACCOUNT_LOCKED",
    "EMAIL_UNCONFIRMED",
    "SECOND_FACTOR_REQUIRED",
    "FORBIDDEN",
    "NOT_FOUND",
    "CONSENT_MISSING",
    "CODE_FORMAT",
    "CODE_WRONG",
    "PASSWORD_WRONG",
    "LOGIN_EXPIRED",
    "LOGIN_REJECTED",
    "SECOND_STEP_UNKNOWN",
    "KEYCHAIN_UNAVAILABLE",
    "STORAGE_ERROR",
    "BROWSER_OPEN_FAILED",
    "BROWSER_PAGE_MISSING",
    "UNEXPECTED_RESPONSE",
];

impl DarkbotError {
    /// Stabiler Code für Oberfläche und Protokoll.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Cancelled => "LOGIN_CANCELLED",
            Self::Offline(_) => "NETWORK_OFFLINE",
            Self::Unavailable(_) => "SERVICE_UNAVAILABLE",
            Self::BotUnreachable(_) => "BOT_UNREACHABLE",
            Self::Maintenance { .. } => "MAINTENANCE",
            Self::RateLimited { .. } => "RATE_LIMITED",
            Self::SignedOut => "SIGNED_OUT",
            Self::SessionEnded(_) => "SESSION_ENDED",
            Self::AccountLocked { .. } => "ACCOUNT_LOCKED",
            Self::EmailUnconfirmed => "EMAIL_UNCONFIRMED",
            Self::SecondFactorRequired => "SECOND_FACTOR_REQUIRED",
            Self::Forbidden => "FORBIDDEN",
            Self::NotFound => "NOT_FOUND",
            Self::ConsentMissing => "CONSENT_MISSING",
            Self::CodeFormat => "CODE_FORMAT",
            Self::CodeWrong => "CODE_WRONG",
            Self::PasswordWrong => "PASSWORD_WRONG",
            Self::LoginExpired => "LOGIN_EXPIRED",
            Self::LoginRejected { .. } => "LOGIN_REJECTED",
            Self::SecondStepUnknown => "SECOND_STEP_UNKNOWN",
            Self::KeychainUnavailable(_) => "KEYCHAIN_UNAVAILABLE",
            Self::Storage(_) => "STORAGE_ERROR",
            Self::BrowserOpenFailed(_) => "BROWSER_OPEN_FAILED",
            Self::BrowserPageMissing => "BROWSER_PAGE_MISSING",
            Self::Unexpected(_) => "UNEXPECTED_RESPONSE",
        }
    }

    /// Hilft es, dasselbe einfach noch einmal zu versuchen?
    pub fn retryable(&self) -> bool {
        self.is_transient() || matches!(self, Self::LoginExpired | Self::BrowserOpenFailed(_) | Self::Unexpected(_))
    }

    /// Vorübergehend (Netz, Wartung, Bremse, Ausfall). Solche Fehler melden nie jemanden ab.
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Offline(_)
                | Self::Unavailable(_)
                | Self::BotUnreachable(_)
                | Self::Maintenance { .. }
                | Self::RateLimited { .. }
        )
    }

    /// Technischer Hinweis zum Aufklappen, ohne Tokens und ohne Inhalte.
    pub fn detail(&self) -> Option<String> {
        match self {
            Self::Unavailable(status) => Some(format!("HTTP {status}")),
            Self::Offline(d)
            | Self::BotUnreachable(d)
            | Self::KeychainUnavailable(d)
            | Self::Storage(d)
            | Self::BrowserOpenFailed(d)
            | Self::Unexpected(d) => Some(d.clone()),
            _ => None,
        }
    }
}

impl From<AuthError> for DarkbotError {
    fn from(e: AuthError) -> Self {
        match e {
            AuthError::LoginCancelled => Self::Cancelled,
            AuthError::NetworkOffline { detail, .. } => Self::Offline(detail),
            AuthError::RateLimited { retry_after_secs, .. } => Self::RateLimited { retry_after: retry_after_secs },
            AuthError::ServiceUnavailable { status, .. } => Self::Unavailable(status),
            AuthError::KeychainUnavailable(d) => Self::KeychainUnavailable(d),
            AuthError::Storage(d) => Self::Storage(d),
            AuthError::InvalidResponse { detail, .. } => Self::Unexpected(detail),
            other => Self::Unexpected(other.code().to_string()),
        }
    }
}

impl From<Gate> for DarkbotError {
    fn from(gate: Gate) -> Self {
        match gate {
            Gate::Email => Self::EmailUnconfirmed,
            Gate::SecondFactor => Self::SecondFactorRequired,
        }
    }
}

/// Ein Fehler, wie ihn die Oberfläche bekommt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub code: &'static str,
    /// Deutscher Text fürs Protokoll; die Oberfläche übersetzt `code`.
    pub message: String,
    pub retryable: bool,
    pub detail: Option<String>,
    /// Bremse: so viele Sekunden warten.
    pub retry_after: Option<u64>,
    /// Hinweis von DarkBot selbst, z. B. der Wartungstext des Teams.
    pub notice: Option<String>,
    /// Nur bei `SESSION_ENDED`.
    pub reason: Option<EndReason>,
}

impl From<DarkbotError> for Problem {
    fn from(e: DarkbotError) -> Self {
        let (code, message, retryable, detail) = (e.code(), e.to_string(), e.retryable(), e.detail());
        let mut p = Self { code, message, retryable, detail, retry_after: None, notice: None, reason: None };
        match e {
            DarkbotError::RateLimited { retry_after } => p.retry_after = retry_after,
            DarkbotError::Maintenance { notice }
            | DarkbotError::AccountLocked { notice }
            | DarkbotError::LoginRejected { notice } => p.notice = notice,
            DarkbotError::SessionEnded(reason) => p.reason = Some(reason),
            _ => {}
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_listed_once() {
        let d = String::new;
        let samples = [
            DarkbotError::Cancelled,
            DarkbotError::Offline(d()),
            DarkbotError::Unavailable(502),
            DarkbotError::BotUnreachable(d()),
            DarkbotError::Maintenance { notice: None },
            DarkbotError::RateLimited { retry_after: None },
            DarkbotError::SignedOut,
            DarkbotError::SessionEnded(EndReason::Ended),
            DarkbotError::AccountLocked { notice: None },
            DarkbotError::EmailUnconfirmed,
            DarkbotError::SecondFactorRequired,
            DarkbotError::Forbidden,
            DarkbotError::NotFound,
            DarkbotError::ConsentMissing,
            DarkbotError::CodeFormat,
            DarkbotError::CodeWrong,
            DarkbotError::PasswordWrong,
            DarkbotError::LoginExpired,
            DarkbotError::LoginRejected { notice: None },
            DarkbotError::SecondStepUnknown,
            DarkbotError::KeychainUnavailable(d()),
            DarkbotError::Storage(d()),
            DarkbotError::BrowserOpenFailed(d()),
            DarkbotError::BrowserPageMissing,
            DarkbotError::Unexpected(d()),
        ];
        assert_eq!(samples.map(|e| e.code()), ALL_CODES);
        let mut sorted = ALL_CODES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL_CODES.len());
    }

    #[test]
    fn waiting_time_and_team_notice_reach_the_interface() {
        let p = Problem::from(DarkbotError::RateLimited { retry_after: Some(42) });
        assert_eq!((p.code, p.retry_after, p.retryable), ("RATE_LIMITED", Some(42), true));
        let p = Problem::from(DarkbotError::Maintenance { notice: Some("Gleich zurück".into()) });
        assert_eq!((p.code, p.notice.as_deref()), ("MAINTENANCE", Some("Gleich zurück")));
        let json = serde_json::to_value(Problem::from(DarkbotError::SessionEnded(EndReason::TokenMissing))).unwrap();
        assert_eq!(json["reason"], "tokenMissing");
        assert_eq!(json["retryAfter"], serde_json::Value::Null);
    }

    #[test]
    fn outages_never_count_as_signed_out() {
        assert!(DarkbotError::Offline(String::new()).is_transient());
        assert!(DarkbotError::Maintenance { notice: None }.is_transient());
        assert!(!DarkbotError::SessionEnded(EndReason::Security).is_transient());
        assert!(!DarkbotError::CodeWrong.retryable(), "derselbe Code hilft nicht");
    }
}
