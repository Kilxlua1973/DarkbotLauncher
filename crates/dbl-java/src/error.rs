//! Java errors with stable codes (translated in the UI) and German fallback texts.

use dbl_download::DownloadError;
use thiserror::Error;

pub type JavaResult<T> = Result<T, JavaError>;

#[derive(Debug, Error)]
pub enum JavaError {
    #[error("Für dieses System gibt es keine passende Java-Version {major} zum Herunterladen.")]
    Unavailable { major: u32 },

    #[error("Java konnte nicht geladen werden: {0}")]
    Download(#[from] DownloadError),

    #[error("Keine Verbindung zu {host}.")]
    Network { host: String, detail: String },

    #[error("{host} hat mit HTTP {status} geantwortet.")]
    Http { host: String, status: u16 },

    #[error("Die Java-Daten von {source_name} sind unverständlich: {detail}")]
    Parse { source_name: &'static str, detail: String },

    #[error("Unsichere Angabe abgelehnt: {0}")]
    Unsafe(String),

    #[error("Unter diesem Pfad gibt es kein Java: {0}")]
    NotFound(String),

    #[error("Dieses Java startet nicht richtig: {0}")]
    Broken(String),

    #[error("Datei konnte nicht geschrieben werden: {0}")]
    Io(String),

    #[error("Abgebrochen.")]
    Cancelled,
}

impl JavaError {
    /// Stable code for the UI.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable { .. } => "JAVA_UNAVAILABLE",
            Self::Download(DownloadError::Cancelled) | Self::Cancelled => "CANCELLED",
            Self::Download(e) if matches!(e.root(), DownloadError::Network { .. }) => "NETWORK_OFFLINE",
            Self::Download(e) if matches!(e.root(), DownloadError::Cancelled) => "CANCELLED",
            Self::Download(e) if matches!(e.root(), DownloadError::Unsafe(_)) => "JAVA_UNSAFE",
            Self::Download(e) if matches!(e.root(), DownloadError::Io { .. }) => "JAVA_IO",
            Self::Network { .. } => "NETWORK_OFFLINE",
            Self::Download(_) | Self::Http { .. } | Self::Parse { .. } => "JAVA_DOWNLOAD_FAILED",
            Self::Unsafe(_) => "JAVA_UNSAFE",
            Self::NotFound(_) => "JAVA_NOT_FOUND",
            Self::Broken(_) => "JAVA_BROKEN",
            Self::Io(_) => "JAVA_IO",
        }
    }

    pub(crate) fn io(e: &std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert_eq!(JavaError::Unavailable { major: 8 }.code(), "JAVA_UNAVAILABLE");
        assert_eq!(JavaError::Download(DownloadError::Cancelled).code(), "CANCELLED");
        let net = DownloadError::Failed {
            fehler: 1,
            gesamt: 1,
            erste: Box::new(DownloadError::Network { host: "x".into(), detail: String::new() }),
        };
        assert_eq!(JavaError::Download(net).code(), "NETWORK_OFFLINE");
        assert_eq!(JavaError::NotFound("x".into()).code(), "JAVA_NOT_FOUND");
        let io = DownloadError::Io { pfad: "x".into(), detail: "voll".into() };
        assert_eq!(JavaError::Download(io).code(), "JAVA_IO");
        assert_eq!(JavaError::Download(DownloadError::Unsafe("x".into())).code(), "JAVA_UNSAFE");
    }
}
