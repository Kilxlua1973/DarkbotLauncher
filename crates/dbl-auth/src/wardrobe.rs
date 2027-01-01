//! Skin and capes of an account, from and at Minecraft's own services.

use dbl_core::account::{Account, SkinModel, TokenKind};
use reqwest::{Method, RequestBuilder};
use serde::{Deserialize, Serialize};

use crate::accounts::AccountsFile;
use crate::http::{parse, send, Retry};
use crate::minecraft::official_texture;
use crate::service::blocking;
use crate::store::TokenStore;
use crate::{AccountService, AuthClient, AuthError, AuthResult, CancelToken, Secret};

const SERVICE: &str = "Minecraft";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wardrobe {
    pub skin_url: Option<String>,
    pub skin_model: SkinModel,
    /// All capes the account owns.
    pub capes: Vec<Cape>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cape {
    pub id: String,
    pub name: String,
    pub url: String,
    pub worn: bool,
}

/// What to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A skin as PNG (see [`is_skin`]).
    Skin {
        png: Vec<u8>,
        model: SkinModel,
    },
    /// Back to the skin the game gives to everybody.
    NoSkin,
    /// One of the account's own capes.
    Cape(String),
    NoCape,
}

/// Width and height a PNG says it has. `None`: no PNG.
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let number = |at: usize| png.get(at..at + 4).map(|b| b.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)));
    let head = png.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) && png.get(12..16) == Some(b"IHDR");
    head.then_some((number(16)?, number(20)?))
}

/// A skin file: PNG with 64 × 64 pixels, or 64 × 32 as it was until Minecraft 1.7.
pub fn is_skin(png: &[u8]) -> bool {
    matches!(png_size(png), Some((64, 64 | 32))) && png.len() <= 256 * 1024
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    skins: Vec<RawSkin>,
    #[serde(default)]
    capes: Vec<RawCape>,
}

#[derive(Deserialize)]
struct RawSkin {
    url: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    variant: String,
}

#[derive(Deserialize)]
struct RawCape {
    id: String,
    url: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    alias: String,
}

fn read(body: &str) -> AuthResult<Wardrobe> {
    let raw: Raw = parse(body, SERVICE)?;
    let active = |state: &str| state.eq_ignore_ascii_case("ACTIVE");
    let skin = raw.skins.iter().find(|s| active(&s.state));
    let cape =
        |c: RawCape| Some(Cape { url: official_texture(&c.url)?, worn: active(&c.state), name: c.alias, id: c.id });
    Ok(Wardrobe {
        skin_url: skin.and_then(|s| official_texture(&s.url)),
        skin_model: match skin {
            Some(s) if s.variant.eq_ignore_ascii_case("SLIM") => SkinModel::Slim,
            _ => SkinModel::Classic,
        },
        capes: raw.capes.into_iter().filter_map(cape).collect(),
    })
}

/// The skin as a form with a file, as the service wants it.
fn form(png: &[u8], model: SkinModel, boundary: &str) -> Vec<u8> {
    let variant = if model == SkinModel::Slim { "slim" } else { "classic" };
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{variant}\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\n\
         Content-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

impl AuthClient {
    async fn wardrobe(&self, token: &Secret, change: Option<&Change>) -> AuthResult<Wardrobe> {
        let base = &self.ep.mc_profile;
        let to =
            |method: Method, path: &str| self.http.request(method, format!("{base}{path}")).bearer_auth(token.expose());
        let make = || -> RequestBuilder {
            match change {
                None => to(Method::GET, ""),
                Some(Change::Skin { png, model }) => {
                    let boundary = format!("----{}", uuid::Uuid::new_v4().simple());
                    to(Method::POST, "/skins")
                        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
                        .body(form(png, *model, &boundary))
                }
                Some(Change::NoSkin) => to(Method::DELETE, "/skins/active"),
                Some(Change::Cape(id)) => to(Method::PUT, "/capes/active").json(&serde_json::json!({ "capeId": id })),
                Some(Change::NoCape) => to(Method::DELETE, "/capes/active"),
            }
        };
        let cancel = CancelToken::new();
        // Doing any of it twice changes nothing, so it may be repeated.
        let answer = send(&self.ctx(&cancel), SERVICE, Retry::Safe, make).await?;
        if !answer.status.is_success() {
            return Err(AuthError::UnexpectedStatus { service: SERVICE, status: answer.status.as_u16() });
        }
        read(&answer.body)
    }
}

impl<S: TokenStore> AccountService<S> {
    /// Skin and capes of an account, after `change` if there is one. What the launcher shows of the
    /// account changes with it.
    pub async fn wardrobe(&self, account_id: &str, change: Option<Change>) -> AuthResult<Wardrobe> {
        let session = self.session(account_id).await?;
        let found = match self.client.wardrobe(&session.access_token, change.as_ref()).await {
            // Ended earlier than it said: once more with a new one.
            Err(AuthError::UnexpectedStatus { status: 401, .. }) => {
                self.forget_session(account_id).await?;
                let session = self.session(account_id).await?;
                self.client.wardrobe(&session.access_token, change.as_ref()).await?
            }
            other => other?,
        };
        let (id, new) = (account_id.to_string(), found.clone());
        self.edit(move |file, _| {
            if let Some(a) = file.get_mut(&id) {
                a.skin_url = new.skin_url;
                a.skin_model = new.skin_model;
                a.cape_url = new.capes.into_iter().find(|c| c.worn).map(|c| c.url);
            }
            Ok(())
        })
        .await?;
        Ok(found)
    }

    /// The saved Minecraft token does not work any more, whatever its date says.
    async fn forget_session(&self, account_id: &str) -> AuthResult<()> {
        let (path, store, id, now) = (self.path.clone(), self.store.clone(), account_id.to_string(), self.now());
        blocking(move || {
            let account: Option<Account> = AccountsFile::load_or_recover(&path, now)?.get(&id).cloned();
            match account {
                Some(a) => store.delete(&a.id, TokenKind::MinecraftAccess),
                None => Err(AuthError::AccountNotFound),
            }
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
        out.extend_from_slice(b"IHDR");
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&height.to_be_bytes());
        out
    }

    #[test]
    fn what_is_a_skin() {
        assert!(is_skin(&png(64, 64)) && is_skin(&png(64, 32)));
        for bad in [png(128, 128), png(64, 63), png(32, 64), b"GIF89a".to_vec(), Vec::new(), png(64, 64)[..18].to_vec()]
        {
            assert!(!is_skin(&bad));
        }
        let mut huge = png(64, 64);
        huge.resize(300 * 1024, 0);
        assert!(!is_skin(&huge));
    }

    #[test]
    fn only_official_pictures() {
        let body = r#"{"id":"x","name":"y",
            "skins":[{"id":"1","state":"ACTIVE","url":"http://textures.minecraft.net/texture/ab","variant":"SLIM"}],
            "capes":[{"id":"c1","state":"INACTIVE","url":"https://textures.minecraft.net/texture/c1","alias":"Migrator"},
                     {"id":"c2","state":"ACTIVE","url":"https://evil.example/c2","alias":"Falsch"}]}"#;
        let w = read(body).unwrap();
        assert_eq!(w.skin_url.as_deref(), Some("https://textures.minecraft.net/texture/ab"));
        assert_eq!((w.skin_model, w.capes.len(), w.capes[0].name.as_str()), (SkinModel::Slim, 1, "Migrator"));
    }

    #[test]
    fn the_form_has_both_parts() {
        let body = String::from_utf8(form(b"BILD", SkinModel::Slim, "xx")).unwrap();
        assert!(
            body.contains("name=\"variant\"\r\n\r\nslim\r\n--xx")
                && body.contains("image/png\r\n\r\nBILD\r\n--xx--\r\n")
        );
    }
}
