//! What the game launch needs from the login: placeholder values and token masking.
//!
//! The launch module passes arguments as a list (never through a shell). Before anything is
//! shown or logged (launch command, live log, saved log, mclo.gs upload, game output), it
//! runs through [`TokenMasker::mask`], which replaces the exact token value.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};

use crate::session::Session;
use crate::Secret;

/// Values for the auth placeholders of Mojang's version files.
#[derive(Debug, Clone)]
pub struct LaunchAuth {
    pub player_name: String,
    /// UUID without dashes (what Mojang's own launcher passes).
    pub uuid: String,
    pub access_token: Secret,
    pub xuid: String,
    pub client_id: String,
}

impl LaunchAuth {
    pub fn from_session(session: &Session, client_id: &str) -> Self {
        Self {
            player_name: session.account.name.clone(),
            uuid: session.account.mc_uuid.clone(),
            access_token: session.access_token.clone(),
            xuid: session.xuid.clone().unwrap_or_default(),
            client_id: client_id.to_string(),
        }
    }

    /// `(placeholder, value)`; the placeholder is written as in the version file.
    /// The launch module merges these with its own values and replaces all in one pass.
    pub fn values(&self) -> [(&'static str, String); 8] {
        let token = self.access_token.expose().to_string();
        [
            ("${auth_player_name}", self.player_name.clone()),
            ("${auth_uuid}", self.uuid.clone()),
            ("${auth_access_token}", token.clone()),
            ("${user_type}", "msa".into()),
            ("${auth_xuid}", self.xuid.clone()),
            ("${user_properties}", "{}".into()),
            ("${clientid}", self.client_id.clone()),
            // Very old versions (before 1.6): one combined session argument.
            ("${auth_session}", format!("token:{token}:{}", self.uuid)),
        ]
    }

    /// Fills the auth placeholders in an argument list. Other placeholders (game directory,
    /// version …) stay untouched for the launch module.
    pub fn fill(&self, args: &[String]) -> Vec<String> {
        let values = self.values();
        args.iter()
            .map(|a| {
                let mut out = a.clone();
                for (k, v) in &values {
                    if out.contains(k) {
                        out = out.replace(k, v);
                    }
                }
                out
            })
            .collect()
    }

    /// Masks the token, and also the Xbox user id and the installation id: both identify
    /// the person and must not end up in a public log (mclo.gs).
    pub fn masker(&self) -> TokenMasker {
        TokenMasker::new([self.access_token.expose(), self.xuid.as_str(), self.client_id.as_str()])
    }
}

/// Replaces exact secret values in any text with `***`. All clones share one list: what is
/// learned while the game runs (the player switched the account) is masked everywhere from then on.
#[derive(Clone, Default)]
pub struct TokenMasker {
    /// The longest first.
    secrets: Arc<RwLock<Vec<String>>>,
}

impl std::fmt::Debug for TokenMasker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TokenMasker(***)")
    }
}

impl TokenMasker {
    pub fn new<'a>(secrets: impl IntoIterator<Item = &'a str>) -> Self {
        let masker = Self::default();
        masker.learn(secrets);
        masker
    }

    /// Masks these too, in every clone.
    pub fn learn<'a>(&self, secrets: impl IntoIterator<Item = &'a str>) {
        let mut all = self.secrets.write().unwrap_or_else(PoisonError::into_inner);
        // Short values could match normal text; real tokens are hundreds of characters long.
        for s in secrets.into_iter().filter(|s| s.len() >= 8) {
            if !all.iter().any(|known| known == s) {
                all.push(s.to_string());
            }
        }
        all.sort_by_key(|s| std::cmp::Reverse(s.len()));
    }

    /// Length of the longest secret (0 without secrets): a text cut into pieces must keep
    /// this much back, so no secret is split between two pieces.
    pub fn longest(&self) -> usize {
        self.secrets.read().unwrap_or_else(PoisonError::into_inner).first().map_or(0, String::len)
    }

    pub fn mask(&self, text: &str) -> String {
        let mut out = text.to_string();
        for s in self.secrets.read().unwrap_or_else(PoisonError::into_inner).iter() {
            if out.contains(s.as_str()) {
                out = out.replace(s.as_str(), "***");
            }
        }
        out
    }
}

/// Random installation ID for `${clientid}`, created once and kept in the data folder.
pub fn installation_id(path: &Path) -> std::io::Result<String> {
    if let Ok(existing) = std::fs::read_to_string(path) {
        let t = existing.trim();
        if uuid::Uuid::parse_str(t).is_ok() {
            return Ok(t.to_string());
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(id.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&tmp, path)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auth() -> LaunchAuth {
        LaunchAuth {
            player_name: "DB_Tester".into(),
            uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            access_token: Secret::new("eyJhbGciOi.TOKEN.signature"),
            xuid: "2535412345678901".into(),
            client_id: "c0ffee00-0000-4000-8000-000000000000".into(),
        }
    }

    fn split(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn modern_version_arguments() {
        // Plain-string part of "arguments.game" of a current version file.
        let args = split(
            "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} \
             --uuid ${auth_uuid} --accessToken ${auth_access_token} --clientId ${clientid} --xuid ${auth_xuid} \
             --userType ${user_type} --versionType ${version_type}",
        );
        let out = auth().fill(&args);
        assert_eq!(out[1], "DB_Tester");
        assert_eq!(out[3], "${version_name}", "fremde Platzhalter bleiben");
        assert_eq!(out[7], "069a79f444e94726a5befca90e38aaf5");
        assert_eq!(out[9], "eyJhbGciOi.TOKEN.signature");
        assert_eq!(out[11], "c0ffee00-0000-4000-8000-000000000000");
        assert_eq!(out[13], "2535412345678901");
        assert_eq!(out[15], "msa");
    }

    #[test]
    fn old_version_arguments() {
        // 1.12.2 "minecraftArguments" and the pre-1.6 combined session form.
        let out = auth().fill(&split("--username ${auth_player_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties ${user_properties} --userType ${user_type}"));
        assert_eq!(out[7], "{}");
        let very_old = auth().fill(&split("${auth_player_name} ${auth_session}"));
        assert_eq!(very_old, vec!["DB_Tester", "token:eyJhbGciOi.TOKEN.signature:069a79f444e94726a5befca90e38aaf5"]);
    }

    #[test]
    fn tokens_are_masked_everywhere() {
        let a = auth();
        let m = a.masker();
        let cmd = a.fill(&split("--accessToken ${auth_access_token} --session ${auth_session}")).join(" ");
        let masked = m.mask(&cmd);
        assert!(!masked.contains("TOKEN"), "{masked}");
        assert_eq!(masked, "--accessToken *** --session token:***:069a79f444e94726a5befca90e38aaf5");
        // Game output of old versions that print the session id
        assert_eq!(m.mask("Setting user: DB_Tester, eyJhbGciOi.TOKEN.signature"), "Setting user: DB_Tester, ***");
        assert_eq!(TokenMasker::new(["abc"]).mask("abc"), "abc", "zu kurze Werte werden nicht maskiert");
        // Xbox user id and installation id are personal: masked too.
        assert_eq!(
            m.mask("--xuid 2535412345678901 --clientId c0ffee00-0000-4000-8000-000000000000"),
            "--xuid *** --clientId ***"
        );
        assert_eq!(m.longest(), "c0ffee00-0000-4000-8000-000000000000".len(), "longest of all secrets");
        assert_eq!(format!("{:?}", a.access_token), "Secret(***)");
    }

    #[test]
    fn a_new_token_is_masked_in_every_clone() {
        let m = auth().masker();
        let used_by_the_log = m.clone();
        let other = "eyJhbGciOi.ANOTHER-AND-LONGER-ACCOUNT.signature";
        assert_eq!(used_by_the_log.mask(other), other);
        m.learn([other, "short"]);
        assert_eq!(used_by_the_log.mask(&format!("session {other} short")), "session *** short");
        assert_eq!(used_by_the_log.longest(), other.len());
        assert_eq!(used_by_the_log.mask("eyJhbGciOi.TOKEN.signature"), "***", "the first one stays masked");
        assert_eq!(format!("{m:?}"), "TokenMasker(***)");
    }

    #[test]
    fn installation_id_is_stable() {
        let p = std::env::temp_dir().join(format!("dbl-instid-{}", std::process::id())).join("installation_id");
        let a = installation_id(&p).unwrap();
        assert_eq!(installation_id(&p).unwrap(), a);
        assert!(uuid::Uuid::parse_str(&a).is_ok());
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }
}
