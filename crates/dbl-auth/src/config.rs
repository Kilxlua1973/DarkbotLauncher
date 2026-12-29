//! Fixed configuration of the Microsoft / Minecraft login.
//!
//! The client ID is the single source of truth for the Azure app registration
//! "Darkbot Launcher" (personal Microsoft accounts only, public desktop client,
//! no client secret). It is not a secret: it ships inside every build.

/// Azure application (client) ID. Defined here and nowhere else.
pub const CLIENT_ID: &str = "8e690ae7-4381-4e7a-9e25-8c5956a1b488";

/// Scopes: Xbox Live sign-in plus a refresh token (`offline_access`).
pub const MS_SCOPE: &str = "XboxLive.signin offline_access";

/// Host part of the registered redirect URI. Microsoft ignores the port for `localhost`
/// redirect URIs but compares the path exactly (case-sensitive).
pub const REDIRECT_HOST: &str = "http://localhost";

/// Path of the registered redirect URI. `http://localhost` is registered without a path,
/// which the browser requests as `/`.
pub const REDIRECT_PATH: &str = "/";

/// All service addresses in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    pub ms_authorize: String,
    pub ms_token: String,
    pub ms_device_code: String,
    pub xbox_user_auth: String,
    pub xsts_authorize: String,
    pub mc_login: String,
    pub mc_entitlements: String,
    pub mc_profile: String,
}

impl Default for Endpoints {
    /// The real, official addresses. `consumers` = personal Microsoft accounts only.
    fn default() -> Self {
        Self {
            ms_authorize: "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize".into(),
            ms_token: "https://login.microsoftonline.com/consumers/oauth2/v2.0/token".into(),
            ms_device_code: "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode".into(),
            xbox_user_auth: "https://user.auth.xboxlive.com/user/authenticate".into(),
            xsts_authorize: "https://xsts.auth.xboxlive.com/xsts/authorize".into(),
            mc_login: "https://api.minecraftservices.com/authentication/login_with_xbox".into(),
            mc_entitlements: "https://api.minecraftservices.com/entitlements/mcstore".into(),
            mc_profile: "https://api.minecraftservices.com/minecraft/profile".into(),
        }
    }
}

impl Endpoints {
    /// Every address under one base URL, for tests against a local mock server.
    /// Only with the `test-endpoints` feature (tests): the app uses the official addresses.
    #[cfg(any(test, feature = "test-endpoints"))]
    pub fn with_base(base: &str) -> Self {
        let b = base.trim_end_matches('/');
        Self {
            ms_authorize: format!("{b}/ms/authorize"),
            ms_token: format!("{b}/ms/token"),
            ms_device_code: format!("{b}/ms/devicecode"),
            xbox_user_auth: format!("{b}/xbl/user/authenticate"),
            xsts_authorize: format!("{b}/xsts/authorize"),
            mc_login: format!("{b}/mc/authentication/login_with_xbox"),
            mc_entitlements: format!("{b}/mc/entitlements/mcstore"),
            mc_profile: format!("{b}/mc/minecraft/profile"),
        }
    }

    pub(crate) fn all_https(&self) -> bool {
        [
            &self.ms_authorize,
            &self.ms_token,
            &self.ms_device_code,
            &self.xbox_user_auth,
            &self.xsts_authorize,
            &self.mc_login,
            &self.mc_entitlements,
            &self.mc_profile,
        ]
        .iter()
        .all(|u| u.starts_with("https://"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_addresses_use_consumers_and_https() {
        let e = Endpoints::default();
        for url in [&e.ms_authorize, &e.ms_token, &e.ms_device_code] {
            assert!(url.starts_with("https://login.microsoftonline.com/consumers/oauth2/v2.0/"), "{url}");
        }
        assert!(e.xbox_user_auth.starts_with("https://user.auth.xboxlive.com/"));
        assert!(e.xsts_authorize.starts_with("https://xsts.auth.xboxlive.com/"));
        for url in [&e.mc_login, &e.mc_entitlements, &e.mc_profile] {
            assert!(url.starts_with("https://api.minecraftservices.com/"));
        }
        assert!(e.all_https());
        assert!(!Endpoints::with_base("http://127.0.0.1:1").all_https());
    }

    #[test]
    fn client_id_is_the_registered_one() {
        assert_eq!(CLIENT_ID, "8e690ae7-4381-4e7a-9e25-8c5956a1b488");
    }
}
