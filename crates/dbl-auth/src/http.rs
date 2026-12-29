//! Shared HTTP layer of the login: retries, rate limits, size limits, clock check.
//!
//! Logging rule: never log request or response bodies of login calls. Errors carry only
//! the service name, the HTTP status and a short classification.

use std::time::Duration;

use reqwest::header::{DATE, RETRY_AFTER};
use reqwest::{Client, RequestBuilder, StatusCode};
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

/// Everything a request needs besides the request itself.
#[derive(Clone)]
pub(crate) struct Ctx<'a> {
    pub http: &'a Client,
    pub cancel: &'a CancelToken,
    pub retry_base: Duration,
}

/// When may a request be sent again after a failure?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Retry {
    /// Xbox / Minecraft calls: repeat after connection errors, timeouts and 5xx.
    Safe,
    /// Microsoft token requests: a code or refresh token may already have been redeemed if
    /// the answer got lost. Repeat only if the request provably never left (connect error).
    ConnectOnly,
}

pub(crate) struct Resp {
    pub status: StatusCode,
    pub body: String,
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

/// Sends a request built by `make` (called again for each retry), with retries for
/// connection errors and 5xx, and `Retry-After` handling for 429.
pub(crate) async fn send(
    ctx: &Ctx<'_>,
    service: &'static str,
    retry: Retry,
    make: impl Fn() -> RequestBuilder,
) -> AuthResult<Resp> {
    let mut attempt = 0u32;
    let mut waited_for_429 = false;
    loop {
        ctx.cancel.check()?;
        let sent = ctx.cancel.guard(async { Ok(make().send().await) }).await?;
        let resp = match sent {
            Ok(r) => r,
            Err(e) if attempt < MAX_RETRIES && (retry == Retry::Safe || never_sent(&e)) => {
                attempt += 1;
                pause(ctx, ctx.retry_base * 2u32.pow(attempt) + jitter()).await?;
                continue;
            }
            Err(e) => return Err(network(service, &e)),
        };
        let status = resp.status();
        if status.is_server_error() {
            if attempt < MAX_RETRIES && retry == Retry::Safe {
                attempt += 1;
                pause(ctx, ctx.retry_base * 2u32.pow(attempt) + jitter()).await?;
                continue;
            }
            return Err(AuthError::ServiceUnavailable { service, status: status.as_u16() });
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            let retry_after = resp
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok());
            match retry_after {
                Some(s) if s <= MAX_RETRY_AFTER_WAIT && !waited_for_429 => {
                    waited_for_429 = true;
                    pause(ctx, Duration::from_secs(s)).await?;
                    continue;
                }
                _ => return Err(AuthError::RateLimited { service, retry_after_secs: retry_after }),
            }
        }
        let server_time = resp.headers().get(DATE).and_then(|v| v.to_str().ok()).and_then(parse_http_date);
        if resp.content_length().is_some_and(|n| n > MAX_BODY as u64) {
            return Err(AuthError::InvalidResponse { service, detail: "Antwort zu groß".into() });
        }
        let bytes = ctx.cancel.guard(async { resp.bytes().await.map_err(|e| network(service, &e)) }).await?;
        if bytes.len() > MAX_BODY {
            return Err(AuthError::InvalidResponse { service, detail: "Antwort zu groß".into() });
        }
        return Ok(Resp { status, body: String::from_utf8_lossy(&bytes).into_owned(), server_time });
    }
}

/// JSON lesen; bei Fehlern nur die Art des Fehlers melden, nie den Inhalt.
pub(crate) fn parse<T: DeserializeOwned>(body: &str, service: &'static str) -> AuthResult<T> {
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
    let (day, year): (i64, i64) = (day.parse().ok()?, year.parse().ok()?);
    let hms: Vec<i64> = time.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [h, m, sec] = hms.as_slice() else { return None };
    if !(1..=31).contains(&day) || *h > 23 || *m > 59 || *sec > 60 {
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
    fn clock_check() {
        assert!(!clock_is_skewed(None, 0));
        assert!(!clock_is_skewed(Some(1000), 1000 + CLOCK_SKEW_LIMIT_SECS));
        assert!(clock_is_skewed(Some(1000), 1000 + CLOCK_SKEW_LIMIT_SECS + 1));
    }
}
