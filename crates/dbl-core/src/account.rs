//! Accounts. Im Launcher (und in jeder Datei) stehen nur ungefährliche Metadaten.
//! Zugangsdaten (Microsoft-Refresh-Token, Minecraft-Access-Token, Erneuerungstoken des
//! DarkBot-Kontos) liegen ausschließlich in der Keychain des Betriebssystems, unter dem
//! Schlüssel aus [`keychain_entry`].

use serde::{Deserialize, Serialize};

use crate::brand::APP_ID;

/// Zustand eines Kontos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    /// Anmeldung gültig (oder erneuerbar).
    #[default]
    Ready,
    /// Microsoft hat die Anmeldung beendet (z. B. Passwort geändert): neu anmelden.
    /// Das Konto und seine Instanz-Zuordnungen bleiben erhalten.
    NeedsLogin,
}

/// Skin-Modell (Arme 4 oder 3 Pixel breit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkinModel {
    #[default]
    Classic,
    Slim,
}

/// Was der Launcher über einen Account speichern darf. Keine Tokens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Interne ID dieses Launchers (Teil des Keychain-Schlüssels). Ändert sich nie.
    pub id: String,
    /// Minecraft-UUID, 32 Hex-Zeichen ohne Bindestriche. Eindeutiges Merkmal, nie der Name.
    pub mc_uuid: String,
    /// Aktueller Spielername (nur zur Anzeige, nie zur Erkennung).
    pub name: String,
    pub skin_url: Option<String>,
    #[serde(default)]
    pub skin_model: SkinModel,
    /// Adresse des aktiven offiziellen Umhangs, falls einer gewählt ist.
    #[serde(default)]
    pub cape_url: Option<String>,
    pub added_at: i64,
    pub last_used_at: Option<i64>,
    /// Zuletzt erfolgreich online bei Mojang bestätigt (Voraussetzung für den Offline-Start).
    pub last_verified_at: Option<i64>,
    /// Unix-Zeit (Sekunden), wann der gespeicherte Minecraft-Token abläuft.
    pub token_expires_at: Option<i64>,
    #[serde(default)]
    pub status: AccountStatus,
}

/// Welcher Token in der Keychain gemeint ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    MicrosoftRefresh,
    MinecraftAccess,
    /// Erneuerungstoken des DarkBot-Kontos (Crate `dbl-darkbot`).
    DarkbotRefresh,
}

/// (Dienst, Benutzer) für die Keychain. Dienst ist immer die App-ID, der Benutzer die
/// interne Konto-ID plus Token-Art.
pub fn keychain_entry(account_id: &str, kind: TokenKind) -> (&'static str, String) {
    let suffix = match kind {
        TokenKind::MicrosoftRefresh => "msa-refresh",
        TokenKind::MinecraftAccess => "mc-access",
        TokenKind::DarkbotRefresh => "darkbot-refresh",
    };
    (APP_ID, format!("{account_id}:{suffix}"))
}

/// UUID in die Form ohne Bindestriche bringen (Kleinbuchstaben). `None`, wenn es keine UUID ist.
pub fn normalize_uuid(uuid: &str) -> Option<String> {
    let plain: String = uuid.chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase();
    let dashes_ok =
        !uuid.contains('-') || (uuid.len() == 36 && [8, 13, 18, 23].iter().all(|&i| uuid.as_bytes()[i] == b'-'));
    (plain.len() == 32 && plain.bytes().all(|b| b.is_ascii_hexdigit()) && dashes_ok).then_some(plain)
}

/// UUID mit Bindestrichen (8-4-4-4-12), aus der Form ohne.
pub fn dashed_uuid(plain: &str) -> Option<String> {
    let p = normalize_uuid(plain)?;
    Some(format!("{}-{}-{}-{}-{}", &p[..8], &p[8..12], &p[12..16], &p[16..20], &p[20..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keychain_schluessel() {
        let (dienst, user) = keychain_entry("acc-1", TokenKind::MicrosoftRefresh);
        assert_eq!(dienst, "de.darkbot.launcher");
        assert_eq!(user, "acc-1:msa-refresh");
        // Jede Art hat ihren eigenen Eintrag, sonst überschreibt ein Token das andere.
        let alle = [TokenKind::MicrosoftRefresh, TokenKind::MinecraftAccess, TokenKind::DarkbotRefresh];
        let namen: std::collections::HashSet<String> = alle.iter().map(|k| keychain_entry("acc-1", *k).1).collect();
        assert_eq!(namen.len(), alle.len());
        assert!(namen.contains("acc-1:darkbot-refresh"));
    }

    #[test]
    fn metadaten_enthalten_kein_token_feld() {
        let a = Account {
            id: "acc-1".into(),
            mc_uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            name: "Steve".into(),
            skin_url: None,
            skin_model: SkinModel::Slim,
            cape_url: None,
            added_at: 1,
            last_used_at: None,
            last_verified_at: Some(2),
            token_expires_at: Some(3),
            status: AccountStatus::NeedsLogin,
        };
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("\"status\":\"needs_login\"") && json.contains("\"skinModel\":\"slim\""));
        let lower = json.to_lowercase();
        assert!(!lower.contains("token\":\"") && !lower.contains("refresh"));
    }

    #[test]
    fn uuid_mit_und_ohne_bindestriche() {
        let plain = "069a79f444e94726a5befca90e38aaf5";
        assert_eq!(normalize_uuid(plain).as_deref(), Some(plain));
        assert_eq!(normalize_uuid("069A79F4-44E9-4726-A5BE-FCA90E38AAF5").as_deref(), Some(plain));
        assert_eq!(dashed_uuid(plain).as_deref(), Some("069a79f4-44e9-4726-a5be-fca90e38aaf5"));
        assert_eq!(normalize_uuid("069a79f4-44e94726-a5be-fca90e38aaf5"), None, "Bindestriche an falscher Stelle");
        assert_eq!(normalize_uuid("zz9a79f444e94726a5befca90e38aaf5"), None);
        assert_eq!(normalize_uuid("abc"), None);
    }
}
