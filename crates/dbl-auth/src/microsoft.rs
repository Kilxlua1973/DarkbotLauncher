//! Step 1: Microsoft OAuth 2.0 for personal accounts (`consumers` endpoint).
//!
//! - **Browser + PKCE** (default): the system browser shows Microsoft's sign-in page and
//!   redirects to `http://localhost:<port>/`, where the launcher listens briefly.
//! - **Device code** (fallback): the launcher shows a code the player enters at
//!   microsoft.com/link, e.g. on another device.
//!
//! All token requests are form-encoded, carry no client secret and no `Origin` header.

use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;
use url::Url;

use crate::config::{Endpoints, MS_SCOPE};
use crate::http::{parse, send, Ctx, Retry};
use crate::{AuthError, AuthResult, Secret};

const SERVICE: &str = "Microsoft";

/// Tokens from Microsoft. The access token is only used for the next step (Xbox Live)
/// and never stored.
#[derive(Debug, Clone, Deserialize)]
pub struct MsTokens {
    pub access_token: Secret,
    /// New refresh token. Microsoft nearly always sends one; if not, the old one stays valid.
    #[serde(default)]
    pub refresh_token: Option<Secret>,
    pub expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct OAuthError {
    error: String,
    #[serde(default)]
    error_description: String,
    #[serde(default)]
    error_codes: Vec<u64>,
}

/// What the token request was for (changes how errors are reported).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grant {
    Code,
    Refresh,
    Device,
}

/// Sign-in page URL for the browser login, built with a URL library.
pub fn authorize_url(
    ep: &Endpoints,
    client_id: &str,
    redirect_uri: &str,
    challenge: &str,
    state: &str,
) -> AuthResult<Url> {
    let mut url = Url::parse(&ep.ms_authorize).map_err(|e| AuthError::AppConfigInvalid(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("response_mode", "query")
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", MS_SCOPE)
        .append_pair("state", state)
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        // Always show the account picker, so a second account can be added.
        .append_pair("prompt", "select_account");
    Ok(url)
}

/// AADSTS numbers that mean "the app registration does not fit this login".
/// 50011 redirect URI, 9002331 wrong account type/endpoint, 7000218 wants a secret
/// (registered as Web / public flows off), 9002326 cross-origin (SPA), 700016 unknown app,
/// 70002 "client must be marked as mobile" (Azure: "Allow public client flows" is off).
const CONFIG_ERRORS: [u64; 6] = [50_011, 9_002_331, 7_000_218, 9_002_326, 700_016, 70_002];

fn aadsts(e: &OAuthError) -> Option<u64> {
    e.error_codes.first().copied().or_else(|| {
        let rest = e.error_description.split("AADSTS").nth(1)?;
        rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
    })
}

/// Translates an OAuth error answer from Microsoft.
pub(crate) fn oauth_error(status: StatusCode, body: &str, grant: Grant) -> AuthError {
    let Ok(e) = serde_json::from_str::<OAuthError>(body) else {
        return AuthError::UnexpectedStatus { service: SERVICE, status: status.as_u16() };
    };
    let code = aadsts(&e);
    if code.is_some_and(|c| CONFIG_ERRORS.contains(&c))
        || e.error == "unauthorized_client"
        || e.error == "invalid_client"
    {
        return AuthError::AppConfigInvalid(match code {
            Some(c) => format!("AADSTS{c}"),
            None => e.error,
        });
    }
    match (e.error.as_str(), grant) {
        // Refresh: the grant is gone (password changed, consent revoked …): sign in again.
        ("invalid_grant", Grant::Refresh) => AuthError::SessionExpired,
        // Code or device code no longer valid: start a new login, never retry the code.
        ("invalid_grant", _) => {
            AuthError::LoginRejected(code.map_or_else(|| "invalid_grant".into(), |c| format!("AADSTS{c}")))
        }
        ("access_denied" | "authorization_declined", _) => AuthError::LoginCancelled,
        ("expired_token", _) => AuthError::DeviceCodeExpired,
        (other, _) => AuthError::LoginRejected(code.map_or_else(|| other.to_string(), |c| format!("AADSTS{c}"))),
    }
}

async fn token_request(ctx: &Ctx<'_>, ep: &Endpoints, form: &[(&str, &str)], grant: Grant) -> AuthResult<MsTokens> {
    let r = send(ctx, SERVICE, Retry::ConnectOnly, || ctx.http.post(&ep.ms_token).form(form)).await?;
    if !r.status.is_success() {
        return Err(oauth_error(r.status, &r.body, grant));
    }
    parse(&r.body, SERVICE)
}

/// Exchange the code from the browser login for tokens. The code works only once.
pub(crate) async fn exchange_code(
    ctx: &Ctx<'_>,
    ep: &Endpoints,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> AuthResult<MsTokens> {
    let form = [
        ("client_id", client_id),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
        ("scope", MS_SCOPE),
    ];
    token_request(ctx, ep, &form, Grant::Code).await
}

/// New tokens from the stored refresh token (no browser).
pub(crate) async fn refresh(
    ctx: &Ctx<'_>,
    ep: &Endpoints,
    client_id: &str,
    refresh_token: &Secret,
) -> AuthResult<MsTokens> {
    let form = [
        ("client_id", client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token.expose()),
        ("scope", MS_SCOPE),
    ];
    token_request(ctx, ep, &form, Grant::Refresh).await
}

/// Answer to starting a device code login.
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub device_code: Secret,
    /// The code the player types in (e.g. `ABCD-EFGH`).
    pub user_code: String,
    /// Where to type it (e.g. `https://www.microsoft.com/link`).
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "default_interval")]
    pub interval: u64,
}

fn default_interval() -> u64 {
    5
}

pub(crate) async fn device_start(ctx: &Ctx<'_>, ep: &Endpoints, client_id: &str) -> AuthResult<DeviceCode> {
    let form = [("client_id", client_id), ("scope", MS_SCOPE)];
    let r = send(ctx, SERVICE, Retry::Safe, || ctx.http.post(&ep.ms_device_code).form(&form)).await?;
    if !r.status.is_success() {
        return Err(oauth_error(r.status, &r.body, Grant::Device));
    }
    let d: DeviceCode = parse(&r.body, SERVICE)?;
    // Only show Microsoft's own page as the place to enter the code.
    let ok = Url::parse(&d.verification_uri).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str()
                .is_some_and(|h| h == "microsoft.com" || h.ends_with(".microsoft.com") || h.ends_with(".live.com"))
    });
    if !ok && ep.all_https() {
        return Err(AuthError::InvalidResponse {
            service: SERVICE, detail: "unerwartete Adresse für den Code".into()
        });
    }
    Ok(d)
}

/// One poll of the device code login.
#[derive(Debug)]
pub(crate) enum DevicePoll {
    Pending,
    SlowDown,
    Done(MsTokens),
}

async fn device_poll(ctx: &Ctx<'_>, ep: &Endpoints, client_id: &str, device: &DeviceCode) -> AuthResult<DevicePoll> {
    let form = [
        ("client_id", client_id),
        ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ("device_code", device.device_code.expose()),
    ];
    let r = send(ctx, SERVICE, Retry::ConnectOnly, || ctx.http.post(&ep.ms_token).form(&form)).await?;
    if r.status.is_success() {
        return parse(&r.body, SERVICE).map(DevicePoll::Done);
    }
    match serde_json::from_str::<OAuthError>(&r.body) {
        Ok(e) if e.error == "authorization_pending" => Ok(DevicePoll::Pending),
        Ok(e) if e.error == "slow_down" => Ok(DevicePoll::SlowDown),
        _ => Err(oauth_error(r.status, &r.body, Grant::Device)),
    }
}

/// Polls in the given interval until the player is done, cancels, or the code expires.
pub(crate) async fn device_wait(
    ctx: &Ctx<'_>,
    ep: &Endpoints,
    client_id: &str,
    device: &DeviceCode,
    poll_unit: Duration,
) -> AuthResult<MsTokens> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(device.expires_in);
    let mut interval = device.interval.clamp(1, 60);
    loop {
        ctx.cancel
            .guard(async {
                tokio::time::sleep(poll_unit * u32::try_from(interval).unwrap_or(5)).await;
                Ok(())
            })
            .await?;
        if tokio::time::Instant::now() >= deadline {
            return Err(AuthError::DeviceCodeExpired);
        }
        match device_poll(ctx, ep, client_id, device).await {
            Ok(DevicePoll::Done(t)) => return Ok(t),
            Ok(DevicePoll::Pending) => {}
            Ok(DevicePoll::SlowDown) => interval += 5,
            // Rate limited with a long Retry-After: wait at least that long before the next poll.
            Err(AuthError::RateLimited { retry_after_secs: Some(after), .. }) => {
                interval = interval.max(after.min(120))
            }
            // A short outage while waiting: keep polling until the code expires.
            Err(e) if e.is_transient() => {}
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorize_url_has_every_parameter() {
        let url = authorize_url(&Endpoints::default(), "cid", "http://localhost:5555", "ch al", "st/ate").unwrap();
        assert_eq!(url.host_str(), Some("login.microsoftonline.com"));
        assert_eq!(url.path(), "/consumers/oauth2/v2.0/authorize");
        let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        let expect = [
            ("client_id", "cid"),
            ("response_type", "code"),
            ("response_mode", "query"),
            ("redirect_uri", "http://localhost:5555"),
            ("scope", "XboxLive.signin offline_access"),
            ("state", "st/ate"),
            ("code_challenge", "ch al"),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ];
        for (k, v) in expect {
            assert_eq!(q.get(k).map(String::as_str), Some(v), "{k}");
        }
        assert_eq!(q.len(), expect.len());
        // Properly encoded, not glued together
        assert!(url.as_str().contains("redirect_uri=http%3A%2F%2Flocalhost%3A5555"));
        assert!(url.as_str().contains("scope=XboxLive.signin+offline_access"));
    }

    #[test]
    fn oauth_errors_are_classified() {
        let s = StatusCode::BAD_REQUEST;
        let g = r#"{"error":"invalid_grant","error_description":"AADSTS70000: x","error_codes":[70000]}"#;
        assert_eq!(oauth_error(s, g, Grant::Refresh), AuthError::SessionExpired);
        assert_eq!(oauth_error(s, g, Grant::Code), AuthError::LoginRejected("AADSTS70000".into()));
        let redirect = r#"{"error":"invalid_request","error_description":"AADSTS50011: The redirect URI ...","error_codes":[50011]}"#;
        assert_eq!(oauth_error(s, redirect, Grant::Code), AuthError::AppConfigInvalid("AADSTS50011".into()));
        let secret = r#"{"error":"invalid_client","error_description":"AADSTS7000218: ... client_secret"}"#;
        assert_eq!(oauth_error(s, secret, Grant::Code), AuthError::AppConfigInvalid("AADSTS7000218".into()));
        for d in ["AADSTS9002331", "AADSTS9002326"] {
            let body = format!(r#"{{"error":"invalid_request","error_description":"{d}: ..."}}"#);
            assert!(matches!(oauth_error(s, &body, Grant::Code), AuthError::AppConfigInvalid(_)), "{d}");
        }
        assert_eq!(oauth_error(s, r#"{"error":"authorization_declined"}"#, Grant::Device), AuthError::LoginCancelled);
        assert_eq!(oauth_error(s, r#"{"error":"expired_token"}"#, Grant::Device), AuthError::DeviceCodeExpired);
        assert!(matches!(
            oauth_error(StatusCode::BAD_GATEWAY, "<html>", Grant::Code),
            AuthError::UnexpectedStatus { status: 502, .. }
        ));
    }
}
