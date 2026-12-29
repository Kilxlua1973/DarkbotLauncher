//! Typed login errors with a stable code, a retry flag and safe details.
//!
//! The UI translates [`AuthError::code`] with its i18n system (German and English).
//! `Display` is a German fallback for logs. Nothing here may ever contain a token,
//! an authorization code or a raw response body.

use thiserror::Error;

pub type AuthResult<T> = Result<T, AuthError>;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AuthError {
    #[error("Anmeldung abgebrochen.")]
    LoginCancelled,

    #[error("Die Anmeldung hat zu lange gedauert.")]
    LoginTimeout,

    #[error("Der Browser konnte nicht geöffnet werden: {0}")]
    BrowserOpenFailed(String),

    #[error("Die Rückmeldung vom Browser ist blockiert: {0}")]
    CallbackPortFailed(String),

    #[error("Keine Verbindung zu {service}.")]
    NetworkOffline { service: &'static str, detail: String },

    #[error("Zu viele Anfragen bei {service}.")]
    RateLimited { service: &'static str, retry_after_secs: Option<u64> },

    #[error("{service} ist gerade nicht erreichbar (HTTP {status}).")]
    ServiceUnavailable { service: &'static str, status: u16 },

    #[error("Die Anmeldung ist abgelaufen.")]
    SessionExpired,

    #[error("Der Darkbot Launcher ist von Mojang noch nicht freigeschaltet.")]
    AppNotApproved,

    #[error("Der Launcher ist falsch eingerichtet ({0}).")]
    AppConfigInvalid(String),

    #[error("Microsoft hat den Anmeldecode abgelehnt ({0}).")]
    LoginRejected(String),

    #[error("Der Anmeldecode ist abgelaufen.")]
    DeviceCodeExpired,

    #[error("Dieser Account besitzt Minecraft: Java Edition nicht.")]
    GameNotOwned,

    #[error("Für diesen Account gibt es noch kein Minecraft-Profil.")]
    ProfileMissing,

    #[error("Der Schlüsselbund des Systems ist nicht verfügbar: {0}")]
    KeychainUnavailable(String),

    #[error("Die Uhrzeit dieses Computers weicht stark ab.")]
    ClockSkew,

    #[error("{0}")]
    Xbox(XboxProblem),

    #[error("{service} hat unerwartet geantwortet (HTTP {status}).")]
    UnexpectedStatus { service: &'static str, status: u16 },

    #[error("Die Antwort von {service} war unverständlich ({detail}).")]
    InvalidResponse { service: &'static str, detail: String },

    #[error("Die Kontoliste konnte nicht gespeichert werden: {0}")]
    Storage(String),

    #[error("Unbekanntes Konto.")]
    AccountNotFound,

    #[error("Für diese Instanz ist ein Konto eingestellt, das es nicht mehr gibt.")]
    InstanceAccountMissing,

    #[error("Kein Konto angemeldet.")]
    NoAccount,
}

/// Known Xbox error codes (`XErr`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum XboxProblem {
    #[error("Xbox hat diesen Account gesperrt.")]
    Banned,
    #[error("Dieser Account hat noch kein Xbox-Profil.")]
    NoXboxProfile,
    #[error("Xbox Live ist in dieser Region nicht verfügbar.")]
    RegionUnavailable,
    #[error("Für diesen Account ist eine Altersbestätigung bei Xbox nötig.")]
    AgeVerificationRequired,
    #[error("Dieser Kinder-Account muss von einem Erwachsenen zu einer Microsoft-Familie hinzugefügt werden.")]
    ChildNotInFamily,
    #[error("Xbox hat die Anfrage abgelehnt (abgelaufene oder ungültige Xbox-Anmeldung).")]
    InvalidRequest,
    #[error("Xbox-Fehler {0}.")]
    Other(u64),
}

impl XboxProblem {
    pub fn from_xerr(code: u64) -> Self {
        match code {
            2_148_916_227 => Self::Banned,
            2_148_916_233 => Self::NoXboxProfile,
            2_148_916_235 => Self::RegionUnavailable,
            2_148_916_236 | 2_148_916_237 => Self::AgeVerificationRequired,
            2_148_916_238 => Self::ChildNotInFamily,
            2_148_916_262 => Self::InvalidRequest,
            other => Self::Other(other),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Banned => "XBOX_BANNED",
            Self::NoXboxProfile => "XBOX_NO_PROFILE",
            Self::RegionUnavailable => "XBOX_REGION_UNAVAILABLE",
            Self::AgeVerificationRequired => "XBOX_AGE_VERIFICATION",
            Self::ChildNotInFamily => "XBOX_CHILD_ACCOUNT",
            Self::InvalidRequest | Self::Other(_) => "XBOX_ERROR",
        }
    }
}

/// Every code the UI must be able to translate. A frontend test checks that German and
/// English texts exist for all of them.
pub const ALL_CODES: [&str; 29] = [
    "LOGIN_CANCELLED",
    "LOGIN_TIMEOUT",
    "BROWSER_OPEN_FAILED",
    "CALLBACK_PORT_FAILED",
    "NETWORK_OFFLINE",
    "RATE_LIMITED",
    "SERVICE_UNAVAILABLE",
    "SESSION_EXPIRED",
    "APP_NOT_APPROVED",
    "APP_CONFIG_INVALID",
    "LOGIN_REJECTED",
    "DEVICE_CODE_EXPIRED",
    "GAME_NOT_OWNED",
    "PROFILE_MISSING",
    "KEYCHAIN_UNAVAILABLE",
    "CLOCK_SKEW",
    "XBOX_BANNED",
    "XBOX_NO_PROFILE",
    "XBOX_REGION_UNAVAILABLE",
    "XBOX_AGE_VERIFICATION",
    "XBOX_CHILD_ACCOUNT",
    "XBOX_ERROR",
    "UNEXPECTED_RESPONSE",
    "STORAGE_ERROR",
    "ACCOUNT_NOT_FOUND",
    "INSTANCE_ACCOUNT_MISSING",
    "NO_ACCOUNT",
    "LOGIN_BUSY",
    "UNKNOWN_ERROR",
];

impl AuthError {
    /// Stable code for the UI and for logs.
    pub fn code(&self) -> &'static str {
        match self {
            Self::LoginCancelled => "LOGIN_CANCELLED",
            Self::LoginTimeout => "LOGIN_TIMEOUT",
            Self::BrowserOpenFailed(_) => "BROWSER_OPEN_FAILED",
            Self::CallbackPortFailed(_) => "CALLBACK_PORT_FAILED",
            Self::NetworkOffline { .. } => "NETWORK_OFFLINE",
            Self::RateLimited { .. } => "RATE_LIMITED",
            Self::ServiceUnavailable { .. } => "SERVICE_UNAVAILABLE",
            Self::SessionExpired => "SESSION_EXPIRED",
            Self::AppNotApproved => "APP_NOT_APPROVED",
            Self::AppConfigInvalid(_) => "APP_CONFIG_INVALID",
            Self::LoginRejected(_) => "LOGIN_REJECTED",
            Self::DeviceCodeExpired => "DEVICE_CODE_EXPIRED",
            Self::GameNotOwned => "GAME_NOT_OWNED",
            Self::ProfileMissing => "PROFILE_MISSING",
            Self::KeychainUnavailable(_) => "KEYCHAIN_UNAVAILABLE",
            Self::ClockSkew => "CLOCK_SKEW",
            Self::Xbox(p) => p.code(),
            Self::UnexpectedStatus { .. } | Self::InvalidResponse { .. } => "UNEXPECTED_RESPONSE",
            Self::Storage(_) => "STORAGE_ERROR",
            Self::AccountNotFound => "ACCOUNT_NOT_FOUND",
            Self::InstanceAccountMissing => "INSTANCE_ACCOUNT_MISSING",
            Self::NoAccount => "NO_ACCOUNT",
        }
    }

    /// May the player simply try again?
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            Self::LoginTimeout
                | Self::NetworkOffline { .. }
                | Self::RateLimited { .. }
                | Self::ServiceUnavailable { .. }
                | Self::LoginRejected(_)
                | Self::DeviceCodeExpired
                | Self::Xbox(XboxProblem::InvalidRequest)
                | Self::UnexpectedStatus { .. }
                | Self::InvalidResponse { .. }
        )
    }

    /// Temporary outage (no network, rate limit, server error). Such errors never sign a
    /// player out and allow the offline start of an already verified account.
    pub fn is_transient(&self) -> bool {
        matches!(self, Self::NetworkOffline { .. } | Self::RateLimited { .. } | Self::ServiceUnavailable { .. })
    }

    /// Safe technical detail for a "details" expander (never tokens or bodies).
    pub fn detail(&self) -> Option<String> {
        match self {
            Self::Xbox(XboxProblem::Other(n)) => Some(format!("XErr {n}")),
            Self::AppConfigInvalid(d) | Self::LoginRejected(d) => Some(d.clone()),
            Self::UnexpectedStatus { service, status } | Self::ServiceUnavailable { service, status } => {
                Some(format!("{service}: HTTP {status}"))
            }
            Self::RateLimited { retry_after_secs: Some(s), .. } => Some(format!("Retry-After {s}s")),
            Self::InvalidResponse { service, detail } => Some(format!("{service}: {detail}")),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_xerr_from_the_table() {
        let cases = [
            (2_148_916_227, XboxProblem::Banned, "XBOX_BANNED"),
            (2_148_916_233, XboxProblem::NoXboxProfile, "XBOX_NO_PROFILE"),
            (2_148_916_235, XboxProblem::RegionUnavailable, "XBOX_REGION_UNAVAILABLE"),
            (2_148_916_236, XboxProblem::AgeVerificationRequired, "XBOX_AGE_VERIFICATION"),
            (2_148_916_237, XboxProblem::AgeVerificationRequired, "XBOX_AGE_VERIFICATION"),
            (2_148_916_238, XboxProblem::ChildNotInFamily, "XBOX_CHILD_ACCOUNT"),
            (2_148_916_262, XboxProblem::InvalidRequest, "XBOX_ERROR"),
            (1_234, XboxProblem::Other(1_234), "XBOX_ERROR"),
        ];
        for (n, p, code) in cases {
            assert_eq!(XboxProblem::from_xerr(n), p);
            assert_eq!(AuthError::Xbox(p).code(), code);
        }
        assert_eq!(AuthError::Xbox(XboxProblem::Other(42)).detail().as_deref(), Some("XErr 42"));
    }

    #[test]
    fn every_code_is_listed_once() {
        let samples = [
            AuthError::LoginCancelled,
            AuthError::LoginTimeout,
            AuthError::BrowserOpenFailed(String::new()),
            AuthError::CallbackPortFailed(String::new()),
            AuthError::NetworkOffline { service: "x", detail: String::new() },
            AuthError::RateLimited { service: "x", retry_after_secs: None },
            AuthError::ServiceUnavailable { service: "x", status: 503 },
            AuthError::SessionExpired,
            AuthError::AppNotApproved,
            AuthError::AppConfigInvalid(String::new()),
            AuthError::LoginRejected(String::new()),
            AuthError::DeviceCodeExpired,
            AuthError::GameNotOwned,
            AuthError::ProfileMissing,
            AuthError::KeychainUnavailable(String::new()),
            AuthError::ClockSkew,
            AuthError::UnexpectedStatus { service: "x", status: 400 },
            AuthError::Storage(String::new()),
            AuthError::AccountNotFound,
            AuthError::InstanceAccountMissing,
            AuthError::NoAccount,
        ];
        for e in samples {
            assert!(ALL_CODES.contains(&e.code()), "{} fehlt in ALL_CODES", e.code());
        }
        let mut sorted = ALL_CODES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL_CODES.len());
    }

    #[test]
    fn only_outages_are_transient() {
        assert!(AuthError::NetworkOffline { service: "x", detail: String::new() }.is_transient());
        assert!(AuthError::ServiceUnavailable { service: "x", status: 502 }.is_transient());
        assert!(!AuthError::SessionExpired.is_transient());
        assert!(!AuthError::GameNotOwned.is_transient());
        assert!(!AuthError::AppNotApproved.retryable());
    }
}
