//! Fehler des Kerns. Jede Variante hat eine verständliche deutsche Meldung für Nutzer.

use thiserror::Error;

/// Ergebnis-Typ des Kerns.
pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {
    #[error("Ungültige Eingabe bei „{feld}“: {grund}")]
    Ungueltig { feld: &'static str, grund: String },

    #[error("Die Datei ist kein gültiges {was}: {grund}")]
    Format { was: &'static str, grund: String },
}

impl CoreError {
    pub(crate) fn ungueltig(feld: &'static str, grund: impl Into<String>) -> Self {
        Self::Ungueltig { feld, grund: grund.into() }
    }
}
