//! Wires the line to the DarkBot menu in a running game ([`dbl_launch::link`]) to the accounts and
//! to the player's own capes.

use dbl_auth::launch::TokenMasker;
use dbl_launch::link::{Answers, LinkAccount, LinkCape, LinkSession, Refusal};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::accounts::{AccountsState, CommandError};
use crate::capes::{self, Capes};
use crate::content::blocking;
use crate::downloads;
use crate::shell::show_main;

/// The window opens the sign-in when it hears this.
const LOGIN_EVENT: &str = "account-login-wanted";
/// … and the page with the capes when it hears this.
const CAPES_EVENT: &str = "capes-wanted";

/// The launcher as the menu in one running game sees it.
pub struct GameLine {
    pub app: AppHandle,
    /// Of this game's log: learns every token before the game gets it.
    pub masker: TokenMasker,
    pub client_id: String,
}

/// The menu has its own words for what happens most; for everything else ours are shown.
fn refusal(e: &CommandError) -> Refusal {
    let code = match e.code {
        "NETWORK_OFFLINE" | "SERVICE_UNAVAILABLE" | "RATE_LIMITED" => "OFFLINE",
        "SESSION_EXPIRED" | "LOGIN_REJECTED" => "LOGIN_NEEDED",
        other => other,
    };
    Refusal::new(code, e.message.clone())
}

/// Everything about capes happens on this computer: what goes wrong is told in our words.
fn cape_refusal(e: downloads::CommandError) -> Refusal {
    log::warn!("Capes im Spiel: {} {}", e.code, e.message);
    Refusal::new(e.code, e.message)
}

impl Answers for GameLine {
    async fn accounts(&self) -> Result<Vec<LinkAccount>, Refusal> {
        let found = self.app.state::<AccountsState>().summaries().await.map_err(|e| refusal(&e))?;
        Ok(found
            .into_iter()
            .map(|a| LinkAccount { id: a.id, name: a.name, uuid: a.mc_uuid, active: a.active })
            .collect())
    }

    async fn session(&self, account: String) -> Result<LinkSession, Refusal> {
        let session =
            self.app.state::<AccountsState>().switch_session(&self.app, &account).await.map_err(|e| refusal(&e))?;
        self.masker.learn([session.access_token.expose(), session.xuid.as_deref().unwrap_or_default()]);
        log::info!("Im Spiel wurde der Account gewechselt");
        Ok(LinkSession {
            name: session.account.name,
            uuid: session.account.mc_uuid,
            token: session.access_token,
            xuid: session.xuid,
            client_id: Some(self.client_id.clone()),
        })
    }

    async fn login(&self) -> Result<(), Refusal> {
        show_main(&self.app);
        let _ = self.app.emit(LOGIN_EVENT, ());
        Ok(())
    }

    async fn capes(&self) -> Result<Vec<LinkCape>, Refusal> {
        let capes = self.app.state::<Capes>().inner().clone();
        blocking(move || capes.for_games()).await.map_err(cape_refusal)
    }

    async fn wear(&self, cape: Option<String>) -> Result<(), Refusal> {
        let id = match cape.as_deref().map(Uuid::parse_str) {
            None => None,
            Some(Ok(id)) => Some(id),
            Some(Err(_)) => return Err(Refusal::new("CONTENT_NOT_FOUND", "unbekanntes Cape")),
        };
        let capes = self.app.state::<Capes>().inner().clone();
        let all = blocking(move || capes.wear(id)).await.map_err(cape_refusal)?;
        capes::tell(&self.app, &all);
        Ok(())
    }

    async fn cape_page(&self) -> Result<(), Refusal> {
        show_main(&self.app);
        let _ = self.app.emit(CAPES_EVENT, ());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbl_auth::AuthError;

    #[test]
    fn what_the_menu_has_words_for() {
        let code = |e: AuthError| refusal(&CommandError::from(e)).code;
        assert_eq!(code(AuthError::NetworkOffline { service: "Microsoft", detail: String::new() }), "OFFLINE");
        assert_eq!(code(AuthError::SessionExpired), "LOGIN_NEEDED");
        let other = refusal(&CommandError::from(AuthError::GameNotOwned));
        assert_eq!(other.code, "GAME_NOT_OWNED");
        assert!(!other.text.is_empty(), "the menu shows our words");
        // The codes the mod knows (`accounts.error.<code>`).
        let texts = include_str!("../../../../companion-mod/common/src/main/resources/darkbot/lang/de.json");
        for known in ["OFFLINE", "LOGIN_NEEDED"] {
            assert!(texts.contains(&format!("\"accounts.error.{known}\"")), "{known}");
        }
    }
}
