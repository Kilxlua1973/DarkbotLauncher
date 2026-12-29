//! Rollen. Wichtig: Der Launcher entscheidet NIE selbst über Rechte. Diese Logik läuft
//! im Backend bei jeder Anfrage; der Launcher nutzt den Typ nur zur Anzeige dessen,
//! was der Server bestätigt hat.
//!
//! Wer Owner ist, steht ausschließlich in der Server-Konfiguration (`OWNER_MC_UUID`).
//! Die Owner-Rolle kann deshalb über die API weder vergeben noch entzogen werden.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Moderator,
    Admin,
    Owner,
}

impl Role {
    /// Darf `self` einer Person mit Rolle `current` die Rolle `new` geben?
    /// Regel laut Auftrag: Nur der Owner vergibt und entzieht Rollen, und „Owner“ selbst
    /// ist nie vergebbar und nie entziehbar.
    pub fn may_change_role(self, current: Role, new: Role) -> bool {
        self == Role::Owner && current != Role::Owner && new != Role::Owner
    }

    /// Darf diese Rolle moderieren (stummschalten, Meldungen bearbeiten)?
    pub fn can_moderate(self) -> bool {
        self >= Role::Moderator
    }

    /// Abzeichen neben dem Namen (Freundesliste, Chat, Profil). Nutzer haben keins.
    pub fn badge(self) -> Option<&'static str> {
        match self {
            Role::Owner => Some("owner"),
            Role::Admin => Some("admin"),
            Role::Moderator => Some("moderator"),
            Role::User => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_owner_vergibt_rollen() {
        assert!(Role::Owner.may_change_role(Role::User, Role::Admin));
        assert!(Role::Owner.may_change_role(Role::Admin, Role::User));
        assert!(!Role::Admin.may_change_role(Role::User, Role::Moderator));
        assert!(!Role::Moderator.may_change_role(Role::User, Role::Moderator));
    }

    #[test]
    fn owner_ist_weder_vergebbar_noch_entziehbar() {
        assert!(!Role::Owner.may_change_role(Role::User, Role::Owner));
        assert!(!Role::Owner.may_change_role(Role::Owner, Role::User));
    }

    #[test]
    fn json_klein_geschrieben() {
        assert_eq!(serde_json::to_string(&Role::Moderator).unwrap(), "\"moderator\"");
        assert_eq!(Role::User.badge(), None);
        assert!(Role::Admin.can_moderate() && !Role::User.can_moderate());
    }
}
