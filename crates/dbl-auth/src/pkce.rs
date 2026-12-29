//! PKCE (RFC 7636): schützt den Browser-Login, ohne dass die App ein Geheimnis braucht.
//!
//! Die App erzeugt einen zufälligen „Verifier“ und schickt nur dessen SHA-256-Hash
//! („Challenge“) zu Microsoft. Beim Eintauschen des Codes muss sie den Verifier zeigen.
//! Wer den Code abfängt, kann ohne den Verifier nichts damit anfangen.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};

use crate::{AuthError, AuthResult};

/// Ein PKCE-Paar plus `state` gegen untergeschobene Antworten (CSRF).
#[derive(Clone, PartialEq, Eq)]
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

impl std::fmt::Debug for Pkce {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pkce(***)")
    }
}

fn random_b64(bytes: usize) -> AuthResult<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf)
        .map_err(|e| AuthError::CallbackPortFailed(format!("Zufallszahlen nicht verfügbar: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// Challenge zu einem Verifier: base64url(sha256(verifier)) ohne Auffüllzeichen.
pub fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

impl Pkce {
    /// 32 Zufallsbytes → 43 Zeichen Verifier (Minimum laut RFC), 16 Bytes für `state`.
    pub fn generate() -> AuthResult<Self> {
        let verifier = random_b64(32)?;
        Ok(Self { challenge: challenge_for(&verifier), verifier, state: random_b64(16)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispiel_aus_rfc_7636() {
        // RFC 7636, Anhang B
        assert_eq!(
            challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn erzeugte_werte_sind_gueltig_und_verschieden() {
        let a = Pkce::generate().unwrap();
        let b = Pkce::generate().unwrap();
        assert_eq!(a.verifier.len(), 43);
        assert!(a.verifier.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(a.challenge, challenge_for(&a.verifier));
        assert_ne!(a.verifier, b.verifier);
        assert_ne!(a.state, b.state);
        assert_eq!(format!("{a:?}"), "Pkce(***)");
    }
}
