//! Hülle für Tokens: zeigt sich in Logs und Fehlermeldungen nie im Klartext.

use std::fmt;

use serde::{Deserialize, Deserializer};

/// Ein geheimer Wert (Token). `Debug`/`Display` geben nur `***` aus.
/// Bewusst kein `Serialize`, damit ein Token nicht aus Versehen in eine Datei rutscht.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Klartext, nur dort benutzen, wo der Token wirklich gesendet oder gespeichert wird.
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(Secret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_erscheint_nie_in_ausgaben() {
        let s = Secret::new("eyJhbGciOi.geheim");
        assert_eq!(format!("{s:?}"), "Secret(***)");
        assert_eq!(format!("{s}"), "***");
        assert_eq!(s.expose(), "eyJhbGciOi.geheim");
    }
}
