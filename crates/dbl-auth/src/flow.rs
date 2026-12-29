//! The whole chain: Microsoft tokens → Xbox Live → XSTS → Minecraft → ownership + profile.
//! Browser login, device code login and refresh all share [`AuthClient::chain_from_ms`].

use std::time::Duration;

use reqwest::Client;
use serde::Serialize;
use url::Url;

use crate::cancel::CancelToken;
use crate::config::{Endpoints, CLIENT_ID};
use crate::http::Ctx;
use crate::microsoft::{self, DeviceCode, MsTokens};
use crate::minecraft::{self, Ownership, Profile};
use crate::pkce::Pkce;
use crate::{xbox, AuthError, AuthResult, Secret, XboxProblem};

/// Visible step of a login, shown in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    WaitingForBrowser,
    WaitingForCode,
    XboxLive,
    Minecraft,
    Profile,
}

/// Result of a successful login or refresh. Never serialized, never sent to the UI.
#[derive(Debug, Clone)]
pub struct LoginResult {
    pub profile: Profile,
    /// New Microsoft refresh token (if missing, the stored one stays valid).
    pub ms_refresh_token: Option<Secret>,
    pub mc_access_token: Secret,
    /// Unix seconds when the Minecraft token expires (computed from `expires_in`).
    pub mc_expires_at: i64,
    pub xuid: Option<String>,
}

/// A started browser login: the URL to open plus the secret PKCE pair.
#[derive(Debug)]
pub struct BrowserLogin {
    pub url: Url,
    pub redirect_uri: String,
    pkce: Pkce,
}

impl BrowserLogin {
    pub fn state(&self) -> &str {
        &self.pkce.state
    }
}

/// HTTP client, addresses and client ID. One instance for the whole app.
#[derive(Debug, Clone)]
pub struct AuthClient {
    http: Client,
    ep: Endpoints,
    client_id: String,
    retry_base: Duration,
    poll_unit: Duration,
}

impl AuthClient {
    /// Client with the official addresses and the registered client ID.
    pub fn official() -> AuthResult<Self> {
        Self::build(Endpoints::default(), CLIENT_ID, Duration::from_secs(30))
    }

    /// Client against a local mock server (tests only, `test-endpoints` feature).
    #[cfg(any(test, feature = "test-endpoints"))]
    pub fn for_tests(base: &str) -> AuthResult<Self> {
        let mut c = Self::build(Endpoints::with_base(base), "test-client", Duration::from_millis(800))?;
        c.retry_base = Duration::from_millis(1);
        c.poll_unit = Duration::from_millis(5);
        Ok(c)
    }

    fn build(ep: Endpoints, client_id: &str, timeout: Duration) -> AuthResult<Self> {
        let http = Client::builder()
            .user_agent(dbl_core::brand::user_agent_login())
            .connect_timeout(Duration::from_secs(10))
            .timeout(timeout)
            // Real addresses only via HTTPS; tests use a local HTTP server.
            .https_only(ep.all_https())
            // Never follow redirects on requests that carry tokens.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| AuthError::NetworkOffline { service: "HTTP-Client", detail: e.to_string() })?;
        Ok(Self {
            http,
            ep,
            client_id: client_id.to_string(),
            retry_base: Duration::from_millis(400),
            poll_unit: Duration::from_secs(1),
        })
    }

    fn ctx<'a>(&'a self, cancel: &'a CancelToken) -> Ctx<'a> {
        Ctx { http: &self.http, cancel, retry_base: self.retry_base }
    }

    /// Starts a browser login: returns the URL to open in the system browser.
    pub fn begin_browser_login(&self, redirect_uri: &str) -> AuthResult<BrowserLogin> {
        let pkce = Pkce::generate()?;
        let url = microsoft::authorize_url(&self.ep, &self.client_id, redirect_uri, &pkce.challenge, &pkce.state)?;
        Ok(BrowserLogin { url, redirect_uri: redirect_uri.to_string(), pkce })
    }

    /// Finishes a browser login with the code from the redirect.
    pub async fn finish_browser_login(
        &self,
        login: &BrowserLogin,
        code: &str,
        cancel: &CancelToken,
        now: impl Fn() -> i64,
        on_step: &(dyn Fn(Step) + Send + Sync),
    ) -> AuthResult<LoginResult> {
        let ctx = self.ctx(cancel);
        let ms =
            microsoft::exchange_code(&ctx, &self.ep, &self.client_id, code, &login.redirect_uri, &login.pkce.verifier)
                .await?;
        Self::require_refresh_token(&ms)?;
        self.chain_from_ms(ms, cancel, now, on_step).await
    }

    /// Starts a device code login.
    pub async fn device_start(&self, cancel: &CancelToken) -> AuthResult<DeviceCode> {
        microsoft::device_start(&self.ctx(cancel), &self.ep, &self.client_id).await
    }

    /// Waits for the device code login and runs the rest of the chain.
    pub async fn device_finish(
        &self,
        device: &DeviceCode,
        cancel: &CancelToken,
        now: impl Fn() -> i64,
        on_step: &(dyn Fn(Step) + Send + Sync),
    ) -> AuthResult<LoginResult> {
        let ms = microsoft::device_wait(&self.ctx(cancel), &self.ep, &self.client_id, device, self.poll_unit).await?;
        Self::require_refresh_token(&ms)?;
        self.chain_from_ms(ms, cancel, now, on_step).await
    }

    /// Step 1 of a refresh only, so the caller can save a new refresh token before the
    /// later steps (Xbox, Minecraft) run.
    pub async fn refresh_microsoft(&self, refresh_token: &Secret, cancel: &CancelToken) -> AuthResult<MsTokens> {
        microsoft::refresh(&self.ctx(cancel), &self.ep, &self.client_id, refresh_token).await
    }

    /// The first login must yield a refresh token, otherwise the player would silently be
    /// signed out after a day.
    fn require_refresh_token(ms: &MsTokens) -> AuthResult<()> {
        if ms.refresh_token.as_ref().is_none_or(Secret::is_empty) {
            return Err(AuthError::LoginRejected("kein refresh_token".into()));
        }
        Ok(())
    }

    /// Steps 2–5, shared by browser login, device code login and refresh.
    pub async fn chain_from_ms(
        &self,
        ms: MsTokens,
        cancel: &CancelToken,
        now: impl Fn() -> i64,
        on_step: &(dyn Fn(Step) + Send + Sync),
    ) -> AuthResult<LoginResult> {
        let ctx = self.ctx(cancel);
        on_step(Step::XboxLive);
        let xsts = match self.xbox_pair(&ctx, &ms.access_token, now()).await {
            // 2148916262: invalid or expired Xbox token → once more with fresh Xbox tokens.
            Err(AuthError::Xbox(XboxProblem::InvalidRequest)) => self.xbox_pair(&ctx, &ms.access_token, now()).await?,
            other => other?,
        };
        drop(ms.access_token); // not needed any more

        cancel.check()?;
        on_step(Step::Minecraft);
        let mc = minecraft::login_with_xbox(&ctx, &self.ep, &xsts).await?;
        let expires_in = i64::try_from(mc.expires_in).unwrap_or(0);

        cancel.check()?;
        on_step(Step::Profile);
        let profile = match minecraft::profile(&ctx, &self.ep, &mc.access_token).await? {
            Some(p) => p,
            // No profile: either the game is missing or no name was chosen yet. A failing
            // entitlements request stays a temporary error (never "game not owned").
            None => {
                return Err(match minecraft::ownership(&ctx, &self.ep, &mc.access_token).await? {
                    Ownership::Java => AuthError::ProfileMissing,
                    Ownership::None => AuthError::GameNotOwned,
                })
            }
        };
        cancel.check()?;
        Ok(LoginResult {
            xuid: minecraft::xuid_from_token(&mc.access_token),
            profile,
            ms_refresh_token: ms.refresh_token,
            mc_access_token: mc.access_token,
            mc_expires_at: now().saturating_add(expires_in),
        })
    }

    async fn xbox_pair(&self, ctx: &Ctx<'_>, ms_access: &Secret, now: i64) -> AuthResult<xbox::XboxToken> {
        let xbl = xbox::xbox_live(ctx, &self.ep, ms_access, now).await?;
        ctx.cancel.check()?;
        xbox::xsts(ctx, &self.ep, &xbl, now).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_browser_login_gets_fresh_secrets() {
        let c = AuthClient::official().unwrap();
        let a = c.begin_browser_login("http://localhost:1234").unwrap();
        let b = c.begin_browser_login("http://localhost:1234").unwrap();
        assert!(a.url.as_str().contains("client_id=8e690ae7-4381-4e7a-9e25-8c5956a1b488"));
        assert!(a.url.as_str().contains(&format!("state={}", a.state())));
        assert_ne!(a.state(), b.state());
        assert_ne!(a.pkce.verifier, b.pkce.verifier);
    }
}
