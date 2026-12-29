//! Fehler beim Herunterladen, mit verständlichen deutschen Meldungen.

use std::path::PathBuf;

use thiserror::Error;

pub type DownloadResult<T> = Result<T, DownloadError>;

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("Keine Verbindung zu {host}. Bitte Internetverbindung prüfen.")]
    Network { host: String, detail: String },

    #[error("{host} hat mit HTTP {status} geantwortet.")]
    Http { host: String, status: u16 },

    #[error("Die Datei „{datei}“ ist beschädigt angekommen (Prüfsumme passt nicht).")]
    HashMismatch { datei: String },

    #[error("Die Datei „{datei}“ hat die falsche Größe ({ist} statt {soll} Byte).")]
    SizeMismatch { datei: String, ist: u64, soll: u64 },

    #[error("Die halb geladene Datei „{datei}“ passt nicht mehr zum Server; sie wird neu geladen.")]
    RangeNotSatisfiable { datei: String },

    #[error("Download abgebrochen.")]
    Cancelled,

    #[error("Datei konnte nicht geschrieben werden ({pfad}): {detail}")]
    Io { pfad: PathBuf, detail: String },

    #[error("Die Daten von {quelle} sind unverständlich: {detail}")]
    Parse { quelle: String, detail: String },

    #[error("Unsichere Angabe in den Versionsdaten abgelehnt: {0}")]
    Unsafe(String),

    #[error("Version „{0}“ gibt es nicht.")]
    UnknownVersion(String),

    #[error("{fehler} von {gesamt} Dateien konnten nicht geladen werden. Erste Ursache: {erste}")]
    Failed { fehler: usize, gesamt: usize, erste: Box<DownloadError> },
}

impl DownloadError {
    pub(crate) fn io(pfad: impl Into<PathBuf>, e: &std::io::Error) -> Self {
        Self::Io { pfad: pfad.into(), detail: e.to_string() }
    }

    /// Die eigentliche Ursache (bei [`Self::Failed`] der erste Einzelfehler).
    pub fn root(&self) -> &DownloadError {
        match self {
            Self::Failed { erste, .. } => erste.root(),
            other => other,
        }
    }

    /// Lohnt sich ein neuer Versuch (Netz, Serverfehler, kaputt angekommen)?
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Network { .. }
            | Self::HashMismatch { .. }
            | Self::SizeMismatch { .. }
            | Self::RangeNotSatisfiable { .. } => true,
            Self::Http { status, .. } => *status == 408 || *status == 429 || *status >= 500,
            _ => false,
        }
    }
}

/// Hostname einer Adresse für Fehlermeldungen (ohne Pfad und Parameter).
pub(crate) fn host_of(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "Server".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiederholbare_fehler() {
        assert!(DownloadError::Http { host: "x".into(), status: 503 }.is_retryable());
        assert!(!DownloadError::Http { host: "x".into(), status: 404 }.is_retryable());
        assert!(DownloadError::HashMismatch { datei: "a".into() }.is_retryable());
        assert!(!DownloadError::Cancelled.is_retryable());
        assert_eq!(host_of("https://piston-data.mojang.com/v1/objects/abc?x=1"), "piston-data.mojang.com");
    }
}
