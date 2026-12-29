//! Upload a log to mclo.gs (only when the user clicks the button; the UI says that the log
//! becomes public). The log is masked already; this module never sees tokens.

use reqwest::Client;
use serde::Deserialize;

use crate::{LaunchError, LaunchResult};

pub const API: &str = "https://api.mclo.gs";
/// mclo.gs takes at most 10 MB and 25 000 lines.
const MAX_BYTES: usize = 10 * 1000 * 1000;
const MAX_LINES: usize = 25_000;

/// The end of a log within the limits (the end is where the error is).
pub fn trim_for_upload(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(MAX_LINES);
    let mut kept: Vec<&str> = Vec::new();
    let mut bytes = 0;
    for l in lines[start..].iter().rev() {
        bytes += l.len() + 1;
        if bytes > MAX_BYTES {
            break;
        }
        kept.push(l);
    }
    kept.reverse();
    kept.join("\n")
}

#[derive(Deserialize)]
struct Answer {
    success: bool,
    url: Option<String>,
    error: Option<String>,
}

pub struct McLogs {
    http: Client,
    api: String,
    official: bool,
}

impl McLogs {
    pub fn new() -> LaunchResult<Self> {
        let http = Client::builder()
            .user_agent(dbl_core::brand::user_agent())
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|e| LaunchError::Upload(e.to_string()))?;
        Ok(Self { http, api: API.into(), official: true })
    }

    /// Local mock server (tests only, feature `test-util`).
    #[cfg(any(test, feature = "test-util"))]
    pub fn for_tests(base: &str) -> Self {
        Self { http: Client::new(), api: base.trim_end_matches('/').to_string(), official: false }
    }

    /// Uploads and returns the address of the log page.
    pub async fn upload(&self, log: &str) -> LaunchResult<String> {
        let content = trim_for_upload(log);
        let resp = self
            .http
            .post(format!("{}/1/log", self.api))
            .form(&[("content", content.as_str())])
            .send()
            .await
            .map_err(|e| LaunchError::Upload(e.to_string()))?;
        let status = resp.status();
        let answer: Answer = resp.json().await.map_err(|_| LaunchError::Upload(format!("HTTP {status}")))?;
        if !answer.success {
            return Err(LaunchError::Upload(answer.error.unwrap_or_else(|| format!("HTTP {status}"))));
        }
        let url = answer.url.ok_or_else(|| LaunchError::Upload("keine Adresse".into()))?;
        // Only a mclo.gs page is ever shown or opened.
        if self.official && !url.starts_with("https://mclo.gs/") {
            return Err(LaunchError::Unsafe("unerwartete Adresse von mclo.gs".into()));
        }
        Ok(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_end_within_limits() {
        let log: String = (0..30_000).map(|i| format!("line {i}\n")).collect();
        let t = trim_for_upload(&log);
        assert_eq!(t.lines().count(), MAX_LINES);
        assert!(t.ends_with("line 29999"));
        let huge = "x".repeat(MAX_BYTES + 10);
        assert!(trim_for_upload(&format!("a\n{huge}")).len() <= MAX_BYTES);
    }
}
