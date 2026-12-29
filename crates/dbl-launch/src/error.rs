//! Launch errors with stable codes (translated in the UI) and German fallback texts.

use thiserror::Error;

pub type LaunchResult<T> = Result<T, LaunchError>;

#[derive(Debug, Error)]
pub enum LaunchError {
    #[error("Die Version ist nicht vollständig installiert ({missing} Dateien fehlen, z. B. {first}). Bitte „Installieren / Reparieren“.")]
    NotInstalled { missing: usize, first: String },

    #[error("Die Versionsdatei ist unverständlich: {0}")]
    Parse(String),

    #[error("Unsichere Angabe abgelehnt: {0}")]
    Unsafe(String),

    #[error("Datei-Fehler: {0}")]
    Io(String),

    #[error("Das Spiel konnte nicht gestartet werden: {0}")]
    Spawn(String),

    #[error("Diese Version braucht Java {need}, eingestellt ist Java {have}.")]
    JavaMismatch { need: u32, have: u32 },

    #[error("Hochladen zu mclo.gs fehlgeschlagen: {0}")]
    Upload(String),
}

impl LaunchError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotInstalled { .. } => "LAUNCH_NOT_INSTALLED",
            Self::Parse(_) => "LAUNCH_BAD_VERSION",
            Self::Unsafe(_) => "LAUNCH_UNSAFE",
            Self::Io(_) => "LAUNCH_IO",
            Self::Spawn(_) => "LAUNCH_SPAWN",
            Self::JavaMismatch { .. } => "LAUNCH_WRONG_JAVA",
            Self::Upload(_) => "LOG_UPLOAD_FAILED",
        }
    }

    pub(crate) fn io(e: &std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}
