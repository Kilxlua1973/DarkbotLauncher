//! Kleiner Rückruf-Server für den Browser-Login (RFC 8252, „Loopback Redirect“).
//!
//! Der Launcher lauscht kurz auf einem zufälligen Port, nur auf diesem Rechner
//! (127.0.0.1 und ::1, nie im Netzwerk). Microsoft leitet den Browser nach der Anmeldung
//! auf `http://localhost:<port>/?code=…&state=…` um. Wir prüfen `state`, nehmen den Code
//! und zeigen eine kurze Seite „Du kannst dieses Fenster schließen“.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::cancel::CancelToken;
use crate::{AuthError, AuthResult};

const MAX_REQUEST: usize = 8 * 1024;

pub struct LoopbackServer {
    v4: TcpListener,
    v6: Option<TcpListener>,
    port: u16,
}

/// Was in einer Anfrage stand.
#[derive(Debug, PartialEq, Eq)]
enum Callback {
    Code { code: String, state: String },
    Error { error: String, state: String },
    Other,
}

impl LoopbackServer {
    /// Bindet einen freien Port auf 127.0.0.1 (und, falls möglich, denselben auf ::1,
    /// weil manche Browser `localhost` zuerst als IPv6 auflösen).
    pub async fn bind() -> AuthResult<Self> {
        for _ in 0..5 {
            let v4 =
                TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| AuthError::CallbackPortFailed(e.to_string()))?;
            let port = v4.local_addr().map_err(|e| AuthError::CallbackPortFailed(e.to_string()))?.port();
            match TcpListener::bind(("::1", port)).await {
                Ok(v6) => return Ok(Self { v4, v6: Some(v6), port }),
                // The same port is taken on IPv6 by another program: a browser preferring
                // IPv6 would talk to it. Pick another port.
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => continue,
                // No IPv6 on this computer: IPv4 alone is fine.
                Err(_) => return Ok(Self { v4, v6: None, port }),
            }
        }
        Err(AuthError::CallbackPortFailed("kein freier Port für IPv4 und IPv6".into()))
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Muss zur Azure-Registrierung passen (dort: `http://localhost`, Port ist frei wählbar).
    pub fn redirect_uri(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    /// Wartet auf den Rückruf mit Code. Andere Anfragen (z. B. favicon.ico, oder Rückrufe mit
    /// falschem `state` von einer fremden Seite) werden abgewiesen, ohne den Login zu beenden.
    /// Nach `timeout` ohne Ergebnis: [`AuthError::LoginTimeout`]. Abbrechen: [`AuthError::LoginCancelled`].
    /// In jedem Fall sind danach beide Ports wieder geschlossen (`self` wird verbraucht).
    pub async fn wait_for_code(
        self,
        expected_state: &str,
        timeout: Duration,
        cancel: &CancelToken,
    ) -> AuthResult<String> {
        cancel
            .guard(async {
                tokio::time::timeout(timeout, self.accept_loop(expected_state))
                    .await
                    .map_err(|_| AuthError::LoginTimeout)?
            })
            .await
    }

    async fn accept_loop(&self, expected_state: &str) -> AuthResult<String> {
        loop {
            let accepted = match &self.v6 {
                Some(v6) => tokio::select! { r = self.v4.accept() => r, r = v6.accept() => r },
                None => self.v4.accept().await,
            };
            let Ok((mut stream, _)) = accepted else { continue };
            // Eine langsame oder kaputte Verbindung darf den Login nicht blockieren.
            let Ok(Ok(request)) = tokio::time::timeout(Duration::from_secs(5), read_request(&mut stream)).await else {
                continue;
            };
            let state_ok = |s: &str| constant_time_eq(s.as_bytes(), expected_state.as_bytes());
            match parse_callback(&request) {
                Callback::Code { code, state } if state_ok(&state) => {
                    respond(&mut stream, 200, PAGE_OK).await;
                    return Ok(code);
                }
                Callback::Error { error, state } if state_ok(&state) => {
                    respond(&mut stream, 200, PAGE_CANCELLED).await;
                    return Err(match error.as_str() {
                        "access_denied" => AuthError::LoginCancelled,
                        // The registration does not fit this login (redirect, account type …).
                        "unauthorized_client" | "invalid_client" | "unsupported_response_type" | "invalid_scope" => {
                            AuthError::AppConfigInvalid(error.clone())
                        }
                        // Nur bekannte, kurze Codes weitergeben, keine fremden Texte.
                        e if e.len() <= 64 && e.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') => {
                            AuthError::LoginRejected(e.to_string())
                        }
                        _ => AuthError::LoginRejected("unbekannter Fehler".into()),
                    });
                }
                // Falscher state: gehört nicht zu dieser Anmeldung (z. B. eine fremde Webseite,
                // die lokale Ports abklopft). Abweisen und weiter auf den echten Rückruf warten.
                Callback::Code { .. } | Callback::Error { .. } => respond(&mut stream, 400, PAGE_STATE).await,
                Callback::Other => respond(&mut stream, 404, PAGE_NOT_FOUND).await,
            }
        }
    }
}

async fn read_request(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    while buf.len() < MAX_REQUEST && !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Liest die erste Zeile `GET /?code=…&state=… HTTP/1.1`.
fn parse_callback(request: &str) -> Callback {
    let mut parts = request.lines().next().unwrap_or_default().split_whitespace();
    let (Some("GET"), Some(target)) = (parts.next(), parts.next()) else { return Callback::Other };
    if !target.starts_with('/') {
        return Callback::Other;
    }
    let Ok(url) = url::Url::parse(&format!("http://localhost{target}")) else { return Callback::Other };
    if url.path() != crate::config::REDIRECT_PATH {
        return Callback::Other;
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            _ => {}
        }
    }
    match (code, state, error) {
        (_, Some(state), Some(error)) => Callback::Error { error, state },
        (Some(code), Some(state), None) if !code.is_empty() => Callback::Code { code, state },
        _ => Callback::Other,
    }
}

/// Vergleich ohne frühes Abbrechen (kein Zeitunterschied, der etwas verrät).
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        _ => "Not Found",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    // Schreibfehler sind egal: Der Browser kann schon weg sein, der Login geht trotzdem weiter.
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(body.as_bytes()).await;
    let _ = stream.shutdown().await;
}

const PAGE_OK: &str = include_str!("pages/ok.html");
const PAGE_CANCELLED: &str = include_str!("pages/cancelled.html");
const PAGE_STATE: &str = include_str!("pages/state.html");
const PAGE_NOT_FOUND: &str = "<!doctype html><title>404</title>";

#[cfg(test)]
mod tests {
    use super::*;

    async fn request(port: u16, target: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    #[test]
    fn rueckruf_wird_erkannt() {
        assert_eq!(
            parse_callback("GET /?code=M.abc&state=xyz HTTP/1.1\r\n"),
            Callback::Code { code: "M.abc".into(), state: "xyz".into() }
        );
        assert_eq!(
            parse_callback("GET /?error=access_denied&state=xyz HTTP/1.1\r\n"),
            Callback::Error { error: "access_denied".into(), state: "xyz".into() }
        );
        assert_eq!(parse_callback("GET /?error=access_denied HTTP/1.1\r\n"), Callback::Other);
        assert_eq!(parse_callback("GET /favicon.ico HTTP/1.1\r\n"), Callback::Other);
        assert_eq!(parse_callback("POST /?code=a&state=b HTTP/1.1\r\n"), Callback::Other);
        assert_eq!(parse_callback("GET http://evil/?code=a&state=b HTTP/1.1\r\n"), Callback::Other);
        assert_eq!(parse_callback("GET /?code=&state=b HTTP/1.1\r\n"), Callback::Other);
    }

    #[tokio::test]
    async fn liefert_code_bei_richtigem_state() {
        let server = LoopbackServer::bind().await.unwrap();
        let port = server.port();
        assert_eq!(server.redirect_uri(), format!("http://localhost:{port}"));
        let wait =
            tokio::spawn(async move { server.wait_for_code("st", Duration::from_secs(5), &CancelToken::new()).await });
        // Erst eine fremde Anfrage (Browser fragt oft nach favicon.ico), dann der echte Rückruf.
        assert!(request(port, "/favicon.ico").await.starts_with("HTTP/1.1 404"));
        let page = request(port, "/?code=M.code123&state=st").await;
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("schließen"));
        assert_eq!(wait.await.unwrap().unwrap(), "M.code123");
    }

    #[tokio::test]
    async fn fremde_rueckrufe_beenden_den_login_nicht() {
        let server = LoopbackServer::bind().await.unwrap();
        let port = server.port();
        let wait =
            tokio::spawn(
                async move { server.wait_for_code("richtig", Duration::from_secs(5), &CancelToken::new()).await },
            );
        // Falscher state (Code oder Fehler) wird abgewiesen, der Login wartet weiter.
        assert!(request(port, "/?code=x&state=falsch").await.starts_with("HTTP/1.1 400"));
        assert!(request(port, "/?error=access_denied&state=falsch").await.starts_with("HTTP/1.1 400"));
        assert!(request(port, "/?error=access_denied").await.starts_with("HTTP/1.1 404"));
        assert!(!wait.is_finished());
        assert!(request(port, "/?code=echt&state=richtig").await.starts_with("HTTP/1.1 200"));
        assert_eq!(wait.await.unwrap().unwrap(), "echt");
    }

    #[tokio::test]
    async fn configuration_errors_from_the_redirect() {
        let server = LoopbackServer::bind().await.unwrap();
        let port = server.port();
        let wait =
            tokio::spawn(async move { server.wait_for_code("s", Duration::from_secs(5), &CancelToken::new()).await });
        request(port, "/?error=unauthorized_client&error_description=AADSTS700016&state=s").await;
        assert_eq!(wait.await.unwrap().unwrap_err(), AuthError::AppConfigInvalid("unauthorized_client".into()));
    }

    #[tokio::test]
    async fn fremde_fehlertexte_werden_nicht_weitergegeben() {
        let server = LoopbackServer::bind().await.unwrap();
        let port = server.port();
        let wait =
            tokio::spawn(async move { server.wait_for_code("s", Duration::from_secs(5), &CancelToken::new()).await });
        request(port, "/?error=%3Cscript%3EKaufe%20jetzt&state=s").await;
        let err = wait.await.unwrap().unwrap_err();
        assert_eq!(err, AuthError::LoginRejected("unbekannter Fehler".into()));
    }

    #[tokio::test]
    async fn abbruch_und_zeitlimit() {
        let server = LoopbackServer::bind().await.unwrap();
        let port = server.port();
        let wait =
            tokio::spawn(async move { server.wait_for_code("s", Duration::from_secs(5), &CancelToken::new()).await });
        request(port, "/?error=access_denied&state=s").await;
        assert!(matches!(wait.await.unwrap(), Err(AuthError::LoginCancelled)));

        let server = LoopbackServer::bind().await.unwrap();
        let r = server.wait_for_code("s", Duration::from_millis(50), &CancelToken::new()).await;
        assert!(matches!(r, Err(AuthError::LoginTimeout)));

        // Abbrechen-Knopf: der Login endet sofort, und der Port ist danach zu
        let server = LoopbackServer::bind().await.unwrap();
        let port = server.port();
        let cancel = CancelToken::new();
        let c = cancel.clone();
        let wait = tokio::spawn(async move { server.wait_for_code("s", Duration::from_secs(30), &c).await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        cancel.cancel();
        assert!(matches!(wait.await.unwrap(), Err(AuthError::LoginCancelled)));
        assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err(), "Port muss geschlossen sein");
    }
}
