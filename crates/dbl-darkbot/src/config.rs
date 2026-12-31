//! Feste Adressen der DarkBot-API. Der Launcher ist dort nur ein weiteres Gerät des vorhandenen
//! DarkBot-Kontos: kein eigenes Backend und keine einstellbare Adresse.

use url::Url;

/// Basis aller Anfragen. Steht hier und nirgends sonst.
pub const API_BASE: &str = "https://dark-bot.eu/api/app/v1";

/// Wohin der Link zum Bestätigen im Browser führen darf.
const LINK_HOST: &str = "dark-bot.eu";

/// Adresse der API und erlaubtes Ziel des Bestätigungslinks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    base: String,
    link_host: String,
}

impl Default for Endpoint {
    fn default() -> Self {
        Self { base: API_BASE.into(), link_host: LINK_HOST.into() }
    }
}

impl Endpoint {
    /// Attrappe oder Testumgebung statt der echten API. Nur mit dem Feature `test-endpoints`.
    #[cfg(any(test, feature = "test-endpoints"))]
    pub fn with_base(base: &str) -> Self {
        let host = Url::parse(base).ok().and_then(|u| u.host_str().map(str::to_string));
        Self { base: base.trim_end_matches('/').to_string(), link_host: host.unwrap_or_default() }
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub(crate) fn https(&self) -> bool {
        self.base.starts_with("https://")
    }

    /// Prüft den Bestätigungslink aus der Antwort, bevor er in den Systembrowser geht: nur DarkBots
    /// eigene Seite (oder eine Unteradresse davon) über HTTPS.
    pub(crate) fn allowed_link(&self, link: &str) -> Option<String> {
        let url = Url::parse(link).ok()?;
        let host = url.host_str()?;
        let known = host == self.link_host || host.strip_suffix(&self.link_host).is_some_and(|h| h.ends_with('.'));
        let scheme = url.scheme() == "https" || (!self.https() && url.scheme() == "http");
        (known && scheme && url.username().is_empty() && url.password().is_none()).then(|| url.to_string())
    }
}

/// Seiten, die der Launcher auf Klick im Browser öffnet. Die Oberfläche nennt nur den Namen, nie
/// eine Adresse.
pub fn page(name: &str) -> Option<&'static str> {
    match name {
        "privacy" => Some("https://dark-bot.eu/datenschutz"),
        "terms" => Some("https://dark-bot.eu/nutzungsbedingungen"),
        // Hier bestätigt man seine E-Mail oder richtet die zweistufige Anmeldung ein.
        "account" => Some("https://dark-bot.eu/app/konto.html"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_base_is_fixed_and_https() {
        let e = Endpoint::default();
        assert_eq!(e.url("/ich"), "https://dark-bot.eu/api/app/v1/ich");
        assert!(e.https());
    }

    #[test]
    fn pages_for_the_browser_are_fixed() {
        for name in ["privacy", "terms"] {
            assert!(page(name).unwrap().starts_with("https://dark-bot.eu/"), "{name}");
        }
        // Unter /app/ liegt nur der Download der App.
        assert_eq!(page("account"), Some("https://dark-bot.eu/app/konto.html"));
        assert_eq!(page("https://example.org"), None);
    }

    #[test]
    fn only_links_to_darkbot_are_opened() {
        let e = Endpoint::default();
        let good = "https://dark-bot.eu/app/qr.html#dbq_abc";
        assert_eq!(e.allowed_link(good).as_deref(), Some(good));
        assert!(e.allowed_link("https://app.dark-bot.eu/qr.html#dbq_abc").is_some());
        for bad in [
            "http://dark-bot.eu/app/qr.html",
            "https://dark-bot.eu.example.org/app/qr.html",
            "https://evil-dark-bot.eu/app/qr.html",
            "https://dark-bot.eu@example.org/",
            "https://nutzer:wort@dark-bot.eu/",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "dark-bot.eu/app/qr.html",
            "",
        ] {
            assert_eq!(e.allowed_link(bad), None, "{bad}");
        }
    }

    #[test]
    fn test_base_accepts_only_its_own_host() {
        let e = Endpoint::with_base("http://127.0.0.1:4711/");
        assert_eq!(e.url("/status"), "http://127.0.0.1:4711/status");
        assert!(!e.https());
        assert!(e.allowed_link("http://127.0.0.1:4711/app/qr.html#dbq_x").is_some());
        assert_eq!(e.allowed_link("http://example.org/app/qr.html"), None);
    }
}
