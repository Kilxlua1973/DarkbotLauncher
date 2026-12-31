//! Steps 4 and 5: Minecraft token, ownership and profile.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use dbl_core::account::{normalize_uuid, SkinModel};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::config::Endpoints;
use crate::http::{parse, send, Ctx, Retry};
use crate::xbox::XboxToken;
use crate::{AuthError, AuthResult, Secret};

const SERVICE: &str = "Minecraft";

#[derive(Debug, Clone, Deserialize)]
pub struct McToken {
    pub access_token: Secret,
    /// Validity in seconds; the expiry is always computed from this, never assumed.
    pub expires_in: u64,
    // `username` in this answer is NOT the player name or UUID and is deliberately ignored.
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// UUID without dashes, lower case.
    pub id: String,
    pub name: String,
    pub skin_url: Option<String>,
    pub skin_model: SkinModel,
    pub cape_url: Option<String>,
}

#[derive(Deserialize)]
struct RawProfile {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<RawTexture>,
    #[serde(default)]
    capes: Vec<RawTexture>,
}

#[derive(Deserialize)]
struct RawTexture {
    url: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    variant: String,
}

/// Only Mojang's official texture server over HTTPS.
pub(crate) fn official_texture(url: &str) -> Option<String> {
    let u = url.replacen("http://textures.minecraft.net/", "https://textures.minecraft.net/", 1);
    u.starts_with("https://textures.minecraft.net/texture/").then_some(u)
}

fn active(list: &[RawTexture]) -> Option<&RawTexture> {
    list.iter().find(|t| t.state.eq_ignore_ascii_case("ACTIVE"))
}

/// The exact `identityToken` format: `XBL3.0 x=<uhs>;<xsts token>`.
pub fn identity_token(uhs: &str, xsts_token: &str) -> String {
    format!("XBL3.0 x={uhs};{xsts_token}")
}

/// XSTS token → Minecraft access token.
pub(crate) async fn login_with_xbox(ctx: &Ctx<'_>, ep: &Endpoints, xsts: &XboxToken) -> AuthResult<McToken> {
    let body = json!({ "identityToken": identity_token(&xsts.uhs, xsts.token.expose()) });
    let r = send(ctx, SERVICE, Retry::Safe, || {
        ctx.http.post(&ep.mc_login).header("Accept", "application/json").json(&body)
    })
    .await?;
    if r.status.as_u16() == 403 {
        // New Azure apps are blocked until Mojang approves them: "Invalid app registration".
        let lower = r.body.to_ascii_lowercase();
        if lower.contains("invalid app registration") || lower.contains("appreginfo") {
            return Err(AuthError::AppNotApproved);
        }
        return Err(AuthError::UnexpectedStatus { service: SERVICE, status: 403 });
    }
    if !r.status.is_success() {
        return Err(AuthError::UnexpectedStatus { service: SERVICE, status: r.status.as_u16() });
    }
    let t: McToken = parse(&r.body, SERVICE)?;
    if t.access_token.is_empty() || t.expires_in == 0 {
        return Err(AuthError::InvalidResponse { service: SERVICE, detail: "kein Token".into() });
    }
    Ok(t)
}

/// Profile. `None` if there is none yet (HTTP 404 or error `NOT_FOUND`).
pub(crate) async fn profile(ctx: &Ctx<'_>, ep: &Endpoints, mc: &Secret) -> AuthResult<Option<Profile>> {
    let r = send(ctx, SERVICE, Retry::Safe, || ctx.http.get(&ep.mc_profile).bearer_auth(mc.expose())).await?;
    let not_found_body = serde_json::from_str::<Value>(&r.body)
        .ok()
        .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_string));
    if r.status.as_u16() == 404 || not_found_body.as_deref() == Some("NOT_FOUND") {
        return Ok(None);
    }
    if !r.status.is_success() {
        return Err(AuthError::UnexpectedStatus { service: SERVICE, status: r.status.as_u16() });
    }
    parse_profile(&r.body).map(Some)
}

pub fn parse_profile(body: &str) -> AuthResult<Profile> {
    let p: RawProfile = parse(body, SERVICE)?;
    let id = normalize_uuid(&p.id)
        .ok_or(AuthError::InvalidResponse { service: SERVICE, detail: "ungültige UUID".into() })?;
    // Player names are 1–16 characters of [A-Za-z0-9_]; anything else is not shown.
    let name_ok =
        !p.name.is_empty() && p.name.len() <= 16 && p.name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !name_ok {
        return Err(AuthError::InvalidResponse { service: SERVICE, detail: "ungültiger Name".into() });
    }
    let skin = active(&p.skins).or(p.skins.first());
    Ok(Profile {
        id,
        name: p.name,
        skin_url: skin.and_then(|s| official_texture(&s.url)),
        skin_model: if skin.is_some_and(|s| s.variant.eq_ignore_ascii_case("SLIM")) {
            SkinModel::Slim
        } else {
            SkinModel::Classic
        },
        cape_url: active(&p.capes).and_then(|c| official_texture(&c.url)),
    })
}

#[derive(Deserialize)]
struct Entitlements {
    #[serde(default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    name: String,
}

/// What the entitlements say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ownership {
    /// Java Edition bought, or PC Game Pass.
    Java,
    /// Nothing that allows Java Edition (Bedrock alone does not count).
    None,
}

/// Java Edition = `product_minecraft` / `game_minecraft`; PC Game Pass also counts.
/// Bedrock-only entries (`product_minecraft_bedrock` …) do not.
pub fn ownership_from(body: &str) -> AuthResult<Ownership> {
    let e: Entitlements = parse(body, SERVICE)?;
    let java = e.items.iter().any(|i| {
        let n = i.name.as_str();
        n == "product_minecraft" || n == "game_minecraft" || (n.contains("game_pass") && !n.contains("bedrock"))
    });
    Ok(if java { Ownership::Java } else { Ownership::None })
}

pub(crate) async fn ownership(ctx: &Ctx<'_>, ep: &Endpoints, mc: &Secret) -> AuthResult<Ownership> {
    let r = send(ctx, SERVICE, Retry::Safe, || ctx.http.get(&ep.mc_entitlements).bearer_auth(mc.expose())).await?;
    if !r.status.is_success() {
        return Err(AuthError::UnexpectedStatus { service: SERVICE, status: r.status.as_u16() });
    }
    ownership_from(&r.body)
}

/// The `xuid` claim of the Minecraft token (for `${auth_xuid}`), if present. The token is a
/// JWT; only its payload is read, nothing is verified or stored.
pub fn xuid_from_token(token: &Secret) -> Option<String> {
    let payload = token.expose().split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let x = v.get("xuid")?;
    let s = x.as_str().map(str::to_string).or_else(|| x.as_u64().map(|n| n.to_string()))?;
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_token_format() {
        assert_eq!(identity_token("123", "eyJx"), "XBL3.0 x=123;eyJx");
    }

    #[test]
    fn profile_with_slim_skin_and_cape() {
        let p = parse_profile(
            r#"{"id":"069a79f444e94726a5befca90e38aaf5","name":"DB_Tester",
                "skins":[{"id":"1","state":"ACTIVE","url":"http://textures.minecraft.net/texture/abc","variant":"SLIM"}],
                "capes":[{"id":"c","state":"INACTIVE","url":"https://textures.minecraft.net/texture/x"},
                         {"id":"d","state":"ACTIVE","url":"https://textures.minecraft.net/texture/cape1"}]}"#,
        )
        .unwrap();
        assert_eq!(p.skin_url.as_deref(), Some("https://textures.minecraft.net/texture/abc"));
        assert_eq!(p.skin_model, SkinModel::Slim);
        assert_eq!(p.cape_url.as_deref(), Some("https://textures.minecraft.net/texture/cape1"));
    }

    #[test]
    fn foreign_textures_and_bad_names_are_rejected() {
        let p = parse_profile(
            r#"{"id":"069a79f4-44e9-4726-a5be-fca90e38aaf5","name":"Steve","skins":[{"state":"ACTIVE","url":"https://evil.example/x.png"}]}"#,
        )
        .unwrap();
        assert_eq!(p.id, "069a79f444e94726a5befca90e38aaf5", "UUID mit Bindestrichen wird normalisiert");
        assert_eq!(p.skin_url, None);
        assert!(parse_profile(r#"{"id":"069a79f444e94726a5befca90e38aaf5","name":"<script>"}"#).is_err());
        assert!(parse_profile(r#"{"id":"nope","name":"Steve"}"#).is_err());
    }

    #[test]
    fn ownership_table() {
        let java =
            r#"{"items":[{"name":"product_minecraft","signature":"x"},{"name":"game_minecraft","signature":"y"}]}"#;
        assert_eq!(ownership_from(java).unwrap(), Ownership::Java);
        let game_pass = r#"{"items":[{"name":"product_game_pass_pc"},{"name":"game_minecraft_bedrock"}]}"#;
        assert_eq!(ownership_from(game_pass).unwrap(), Ownership::Java);
        let bedrock = r#"{"items":[{"name":"product_minecraft_bedrock"},{"name":"game_minecraft_bedrock"}]}"#;
        assert_eq!(ownership_from(bedrock).unwrap(), Ownership::None);
        assert_eq!(ownership_from(r#"{"items":[]}"#).unwrap(), Ownership::None);
    }

    #[test]
    fn xuid_from_jwt_payload() {
        let payload = URL_SAFE_NO_PAD.encode(br#"{"xuid":"2535412345678901","sub":"x"}"#);
        let t = Secret::new(format!("eyJhbGciOiJIUzI1NiJ9.{payload}.sig"));
        assert_eq!(xuid_from_token(&t).as_deref(), Some("2535412345678901"));
        assert_eq!(xuid_from_token(&Secret::new("kein-jwt")), None);
        let evil = URL_SAFE_NO_PAD.encode(br#"{"xuid":"12; rm -rf"}"#);
        assert_eq!(xuid_from_token(&Secret::new(format!("a.{evil}.b"))), None);
    }
}
