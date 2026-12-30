//! Shared HTTP layer of the login: retries, rate limits, size limits, clock check. The DarkBot
//! account (`dbl-darkbot`) uses the same rules through [`client`] and [`exchange`].
//!
//! Logging rule: never log request or response bodies of login calls. Errors carry only
//! the service name, the HTTP status and a short classification.

use std::time::Duration;

use reqwest::header::{HeaderName, DATE, RETRY_AFTER};
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;

use crate::cancel::CancelToken;
use crate::{AuthError, AuthResult};

/// Largest response we read. Tokens and profiles are small.
const MAX_BODY: usize = 1024 * 1024;
/// Retries after a connection error or 5xx.
const MAX_RETRIES: u32 = 3;
/// A `Retry-After` up to this long is waited for once; longer ones end with `RATE_LIMITED`.
const MAX_RETRY_AFTER_WAIT: u64 = 5;
/// The system clock counts as wrong beyond this difference to the server's clock.
pub const CLOCK_SKEW_LIMIT_SECS: i64 = 10 * 60;

/// HTTP-Client mit den gemeinsamen Regeln: eigener User-Agent, Zeitgrenzen, nur HTTPS (außer
/// gegen einen lokalen Testserver) und nie eine Weiterleitung, denn die Anfragen tragen Tokens.
pub fn client(timeout: Duration, https_only: bool) -> AuthResult<Client> {
    Client::builder()
        .user_agent(dbl_core::brand::user_agent_login())
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .https_only(https_only)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| AuthError::NetworkOffline { service: "HTTP-Client", detail: e.to_string() })
}

/// Everything a request needs besides the request itself.
#[derive(Clone)]
pub struct Ctx<'a> {
    pub http: &'a Client,
    pub cancel: &'a CancelToken,
    pub retry_base: Duration,
}

/// When may a request be sent again after a failure?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retry {
    /// Xbox / Minecraft calls: repeat after connection errors, timeouts and 5xx.
    Safe,
    /// Microsoft token requests: a code or refresh token may already have been redeemed if
    /// the answer got lost. Repeat only if the request provably never left (connect error).
    ConnectOnly,
}

/// Eine Antwort. Bewusst ohne `Debug`: Der Inhalt kann Tokens enthalten.
pub struct Resp {
    pub status: StatusCode,
    pub body: String,
    /// `Retry-After` in Sekunden.
    pub retry_after: Option<u64>,
    /// Server time from the `Date` header (Unix seconds), for the clock check.
    pub server_time: Option<i64>,
}

fn never_sent(e: &reqwest::Error) -> bool {
    e.is_connect()
}

fn network(service: &'static str, e: &reqwest::Error) -> AuthError {
    // Never include the URL: query parameters might contain codes.
    let kind = if e.is_timeout() {
        "Zeitüberschreitung"
    } else if e.is_connect() {
        "Verbindung fehlgeschlagen"
    } else if e.is_redirect() {
        "Weiterleitung abgelehnt"
    } else {
        "Übertragungsfehler"
    };
    AuthError::NetworkOffline { service, detail: kind.into() }
}

/// Short random extra delay so many clients do not retry in lockstep.
fn jitter() -> Duration {
    let mut b = [0u8; 1];
    let _ = getrandom::fill(&mut b);
    Duration::from_millis(u64::from(b[0]))
}

async fn pause(ctx: &Ctx<'_>, d: Duration) -> AuthResult<()> {
    ctx.cancel
        .guard(async {
            tokio::time::sleep(d).await;
            Ok(())
        })
        .await
}

/// Liest Status, Kopfzeilen und Inhalt. Bei Fehlerantworten (5xx, 429) zählt der Status: Ist ihr
/// Inhalt zu groß oder bricht er ab, bleibt er leer.
async fn read(ctx: &Ctx<'_>, service: &'static str, r: Response) -> AuthResult<Resp> {
    let status = r.status();
    let header = |name: HeaderName| r.headers().get(name).and_then(|v| v.to_str().ok());
    let retry_after = header(RETRY_AFTER).and_then(|v| v.trim().parse::<u64>().ok());
    let server_time = header(DATE).and_then(parse_http_date);
    let too_large = || AuthError::InvalidResponse { service, detail: "Antwort zu groß".into() };
    let body = if r.content_length().is_some_and(|n| n > MAX_BODY as u64) {
        Err(too_large())
    } else {
        let bytes = ctx.cancel.guard(async { r.bytes().await.map_err(|e| network(service, &e)) }).await;
        match bytes {
            Ok(b) if b.len() > MAX_BODY => Err(too_large()),
            Ok(b) => Ok(String::from_utf8_lossy(&b).into_owned()),
            Err(e) => Err(e),
        }
    };
    let counts_by_status = status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
    let body = match body {
        Err(e) if counts_by_status && e != AuthError::LoginCancelled => String::new(),
        other => other?,
    };
    Ok(Resp { status, body, retry_after, server_time })
}

/// Sendet eine Anfrage (`make` baut sie für jeden Versuch neu) und gibt JEDE Antwort zurück, auch
/// 4xx, 429 und 5xx. Verbindungsfehler und 5xx werden wiederholt, so weit `retry` das erlaubt;
/// `settled` nennt Antworten, die sich durch Wiederholen nicht ändern (z. B. Wartung).
pub async fn exchange(
    ctx: &Ctx<'_>,
    service: &'static str,
    retry: Retry,
    make: impl Fn() -> RequestBuilder,
    settled: impl Fn(&Resp) -> bool,
) -> AuthResult<Resp> {
    let mut attempt = 0u32;
    loop {
        ctx.cancel.check()?;
        let sent = ctx.cancel.guard(async { Ok(make().send().await) }).await?;
        let (answer, repeat) = match sent {
            Err(e) => (Err(network(service, &e)), retry == Retry::Safe || never_sent(&e)),
            Ok(r) => match read(ctx, service, r).await {
                Ok(resp) => {
                    let repeat = resp.status.is_server_error() && retry == Retry::Safe && !settled(&resp);
                    (Ok(resp), repeat)
                }
                // Mitten in der Antwort abgerissen: wie ein Verbindungsfehler.
                Err(e @ AuthError::NetworkOffline { .. }) => (Err(e), retry == Retry::Safe),
                Err(e) => return Err(e),
            },
        };
        if !repeat || attempt >= MAX_RETRIES {
            return answer;
        }
        attempt += 1;
        pause(ctx, ctx.retry_base * 2u32.pow(attempt) + jitter()).await?;
    }
}

/// [`exchange`] für die Minecraft-Anmeldung: 5xx und 429 werden zu Fehlern, ein kurzes
/// `Retry-After` wird einmal abgewartet.
pub(crate) async fn send(
    ctx: &Ctx<'_>,
    service: &'static str,
    retry: Retry,
    make: impl Fn() -> RequestBuilder,
) -> AuthResult<Resp> {
    let mut waited_for_429 = false;
    loop {
        let resp = exchange(ctx, service, retry, &make, |_| false).await?;
        if resp.status.is_server_error() {
            return Err(AuthError::ServiceUnavailable { service, status: resp.status.as_u16() });
        }
        if resp.status != StatusCode::TOO_MANY_REQUESTS {
            return Ok(resp);
        }
        match resp.retry_after {
            Some(s) if s <= MAX_RETRY_AFTER_WAIT && !waited_for_429 => {
                waited_for_429 = true;
                pause(ctx, Duration::from_secs(s)).await?;
            }
            retry_after_secs => return Err(AuthError::RateLimited { service, retry_after_secs }),
        }
    }
}

/// JSON lesen; bei Fehlern nur die Art des Fehlers melden, nie den Inhalt.
pub fn parse<T: DeserializeOwned>(body: &str, service: &'static str) -> AuthResult<T> {
    serde_json::from_str(body).map_err(|e| AuthError::InvalidResponse {
        service,
        detail: format!("{:?} in Zeile {}", e.classify(), e.line()),
    })
}

/// Is the local clock clearly wrong compared to the server? (Xbox rejects tokens then.)
pub(crate) fn clock_is_skewed(server_time: Option<i64>, now: i64) -> bool {
    server_time.is_some_and(|t| (t - now).abs() > CLOCK_SKEW_LIMIT_SECS)
}

/// Parses an HTTP date (`Tue, 29 Dec 2026 10:00:00 GMT`, RFC 7231 IMF-fixdate).
pub fn parse_http_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let [_, day, month, year, time, "GMT"] = parts.as_slice() else { return None };
    let month = match *month {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    unix_seconds([year, &month.to_string(), day], time)
}

/// Liest einen Zeitpunkt, wie JavaScript ihn schreibt (`2026-12-30T10:00:00.000Z`, immer UTC).
pub fn parse_iso_date(s: &str) -> Option<i64> {
    let (date, time) = s.trim().strip_suffix('Z')?.split_once('T')?;
    let date: Vec<&str> = date.split('-').collect();
    unix_seconds(date.try_into().ok()?, time.split_once('.').map_or(time, |(secs, _)| secs))
}

/// Unix-Sekunden zu `[Jahr, Monat, Tag]` und `hh:mm:ss` in UTC; `None` bei unmöglichen Werten.
fn unix_seconds(date: [&str; 3], time: &str) -> Option<i64> {
    let number = |s: &str| s.parse::<u16>().ok().map(i64::from);
    let [year, month, day] = date.map(number);
    let (year, month, day) = (year?, month?, day?);
    let hms: Vec<i64> = time.split(':').map(number).collect::<Option<_>>()?;
    let [h, m, sec] = hms.as_slice() else { return None };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || *h > 23 || *m > 59 || *sec > 60 {
        return None;
    }
    // Days since 1970-01-01 (algorithm "days from civil" by Howard Hinnant).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + m * 60 + sec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_dates() {
        assert_eq!(parse_http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT"), Some(784_111_777));
        assert_eq!(parse_http_date("Tue, 29 Dec 2026 10:00:00 GMT"), Some(1_798_538_400));
        assert_eq!(parse_http_date("kaputt"), None);
        assert_eq!(parse_http_date("Tue, 29 Foo 2026 10:00:00 GMT"), None);
    }

    #[test]
    fn iso_dates() {
        assert_eq!(parse_iso_date("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(parse_iso_date("2026-12-29T10:00:00.000Z"), Some(1_798_538_400));
        assert_eq!(parse_iso_date("2026-12-29T10:00:00Z"), Some(1_798_538_400));
        assert_eq!(parse_iso_date("2028-02-29T23:59:59.999Z"), Some(1_835_481_599));
        for broken in ["", "Z", "gestern", "2026-13-01T00:00:00Z", "2026-12-32T00:00:00Z", "2026-12-29T24:00:00Z"] {
            assert_eq!(parse_iso_date(broken), None, "{broken}");
        }
        for broken in ["2026-12-29", "2026-12-29T10:00Z", "2026-12-29T10:00:00", "-2026-12-29T10:00:00Z"] {
            assert_eq!(parse_iso_date(broken), None, "{broken}");
        }
    }

    #[test]
    fn clock_check() {
        assert!(!clock_is_skewed(None, 0));
        assert!(!clock_is_skewed(Some(1000), 1000 + CLOCK_SKEW_LIMIT_SECS));
        assert!(clock_is_skewed(Some(1000), 1000 + CLOCK_SKEW_LIMIT_SECS + 1));
    }
}
