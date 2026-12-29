//! Steps 2 and 3: Xbox Live and XSTS.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::config::Endpoints;
use crate::http::{clock_is_skewed, parse, send, Ctx, Retry};
use crate::{AuthError, AuthResult, Secret, XboxProblem};

/// Token from Xbox Live or XSTS plus the user hash (`uhs`) Minecraft needs.
#[derive(Debug, Clone)]
pub struct XboxToken {
    pub token: Secret,
    pub uhs: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxResponse {
    token: Secret,
    display_claims: DisplayClaims,
}

#[derive(Deserialize)]
struct DisplayClaims {
    #[serde(default)]
    xui: Vec<Xui>,
}

#[derive(Deserialize)]
struct Xui {
    uhs: String,
}

fn to_token(body: &str, service: &'static str) -> AuthResult<XboxToken> {
    let r: XboxResponse = parse(body, service)?;
    let uhs = r
        .display_claims
        .xui
        .into_iter()
        .next()
        .map(|x| x.uhs)
        .filter(|u| !u.is_empty())
        .ok_or(AuthError::InvalidResponse { service, detail: "uhs fehlt".into() })?;
    Ok(XboxToken { token: r.token, uhs })
}

/// Body of the Xbox Live request. `d=` and the `http://` relying party are required as-is.
pub fn xbox_live_body(ms_access_token: &str) -> Value {
    json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}"),
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT",
    })
}

/// Body of the XSTS request. The trailing slash in the relying party is required.
pub fn xsts_body(xbox_live_token: &str) -> Value {
    json!({
        "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbox_live_token] },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT",
    })
}

/// `XErr` from an XSTS error body. It is a 64-bit number (sometimes sent as a string).
pub fn parse_xerr(body: &str) -> Option<u64> {
    let v: Value = serde_json::from_str(body).ok()?;
    match v.get("XErr")? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Microsoft access token → Xbox Live token.
pub(crate) async fn xbox_live(
    ctx: &Ctx<'_>,
    ep: &Endpoints,
    ms_access_token: &Secret,
    now: i64,
) -> AuthResult<XboxToken> {
    const SERVICE: &str = "Xbox Live";
    let body = xbox_live_body(ms_access_token.expose());
    let r = send(ctx, SERVICE, Retry::Safe, || {
        ctx.http.post(&ep.xbox_user_auth).header("Accept", "application/json").json(&body)
    })
    .await?;
    if !r.status.is_success() {
        if clock_is_skewed(r.server_time, now) {
            return Err(AuthError::ClockSkew);
        }
        return Err(AuthError::UnexpectedStatus { service: SERVICE, status: r.status.as_u16() });
    }
    to_token(&r.body, SERVICE)
}

/// Xbox Live token → XSTS token for Minecraft. Account problems (no Xbox profile, child
/// account …) arrive here as HTTP 401 with an `XErr` number.
pub(crate) async fn xsts(ctx: &Ctx<'_>, ep: &Endpoints, xbl: &XboxToken, now: i64) -> AuthResult<XboxToken> {
    const SERVICE: &str = "Xbox (XSTS)";
    let body = xsts_body(xbl.token.expose());
    let r = send(ctx, SERVICE, Retry::Safe, || {
        ctx.http.post(&ep.xsts_authorize).header("Accept", "application/json").json(&body)
    })
    .await?;
    if r.status.as_u16() == 401 {
        if let Some(code) = parse_xerr(&r.body) {
            return Err(AuthError::Xbox(XboxProblem::from_xerr(code)));
        }
    }
    if !r.status.is_success() {
        if clock_is_skewed(r.server_time, now) {
            return Err(AuthError::ClockSkew);
        }
        return Err(AuthError::UnexpectedStatus { service: SERVICE, status: r.status.as_u16() });
    }
    let t = to_token(&r.body, SERVICE)?;
    if t.uhs != xbl.uhs {
        return Err(AuthError::InvalidResponse { service: SERVICE, detail: "uhs passt nicht zu Xbox Live".into() });
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_request_bodies() {
        assert_eq!(
            xbox_live_body("MS"),
            serde_json::from_str::<Value>(
                r#"{"Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":"d=MS"},"RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"}"#
            )
            .unwrap()
        );
        assert_eq!(
            xsts_body("XBL"),
            serde_json::from_str::<Value>(
                r#"{"Properties":{"SandboxId":"RETAIL","UserTokens":["XBL"]},"RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"}"#
            )
            .unwrap()
        );
    }

    #[test]
    fn xerr_as_64_bit_number_or_string() {
        assert_eq!(parse_xerr(r#"{"Identity":"0","XErr":2148916233,"Message":""}"#), Some(2_148_916_233));
        assert_eq!(parse_xerr(r#"{"XErr":"2148916238"}"#), Some(2_148_916_238));
        assert_eq!(parse_xerr(r#"{"Message":"x"}"#), None);
        assert_eq!(parse_xerr("kaputt"), None);
    }

    #[test]
    fn response_needs_a_user_hash() {
        let t = to_token(r#"{"IssueInstant":"x","Token":"tok","DisplayClaims":{"xui":[{"uhs":"123"}]}}"#, "t").unwrap();
        assert_eq!((t.token.expose(), t.uhs.as_str()), ("tok", "123"));
        assert!(to_token(r#"{"Token":"tok","DisplayClaims":{"xui":[]}}"#, "t").is_err());
        assert!(to_token(r#"{"Token":"tok","DisplayClaims":{"xui":[{"uhs":""}]}}"#, "t").is_err());
    }
}
