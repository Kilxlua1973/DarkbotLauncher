//! The line between the launcher and the DarkBot menu in the game it started: which accounts
//! there are and, when the player picks one, what the game needs to go on as that one. And the
//! player's own capes, which only they see.
//!
//! - Only on this computer (127.0.0.1) and only while this game runs.
//! - The game gets the port and a key in an environment variable (not in the command, which every
//!   program on the computer can read). The key opens one line, once.
//! - One JSON object per line: questions of the game with a number, our answers with the same one,
//!   and what we say without being asked (`tell`). Nothing of it is logged; a new token goes to the
//!   [`dbl_auth::launch::TokenMasker`] before it goes to the game (that is up to [`Answers`]).
//!
//! The other end is `companion-mod/common/…/link/Launcher.java`.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use dbl_auth::Secret;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

/// `<port>:<key>`
pub const VARIABLE: &str = "DARKBOT_LINK";

/// A question is never longer.
const MOST: u64 = 64 * 1024;
/// Whoever connects has to show the key within this time.
const GREETING: Duration = Duration::from_secs(10);
/// Strangers that connect at the same time and say nothing.
const WAITING: usize = 8;
/// Questions answered at the same time.
const AT_ONCE: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkAccount {
    pub id: String,
    pub name: String,
    pub uuid: String,
    pub active: bool,
}

/// What the game needs to go on as another account.
#[derive(Debug, Clone)]
pub struct LinkSession {
    pub name: String,
    pub uuid: String,
    pub token: Secret,
    pub xuid: Option<String>,
    pub client_id: Option<String>,
}

/// One of the player's own capes: a picture on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkCape {
    pub id: String,
    pub name: String,
    pub file: String,
}

/// A "no" with a code the menu has its own words for, and words in case it has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: String,
    pub text: String,
}

impl Refusal {
    pub fn new(code: impl Into<String>, text: impl Into<String>) -> Self {
        Self { code: code.into(), text: text.into() }
    }
}

/// The launcher behind the line.
pub trait Answers: Send + Sync + 'static {
    fn accounts(&self) -> impl Future<Output = Result<Vec<LinkAccount>, Refusal>> + Send;
    fn session(&self, account: String) -> impl Future<Output = Result<LinkSession, Refusal>> + Send;
    /// Shows the launcher where an account can be added.
    fn login(&self) -> impl Future<Output = Result<(), Refusal>> + Send;
    /// The player's own capes.
    fn capes(&self) -> impl Future<Output = Result<Vec<LinkCape>, Refusal>> + Send;
    /// Puts one of them on, or takes it off. Every game hears it over the `cape` of [`Link::serve`].
    fn wear(&self, cape: Option<String>) -> impl Future<Output = Result<(), Refusal>> + Send;
    /// Shows the launcher where capes are made.
    fn cape_page(&self) -> impl Future<Output = Result<(), Refusal>> + Send;
}

pub struct Link {
    listener: TcpListener,
    port: u16,
    key: Arc<str>,
}

#[derive(Deserialize)]
struct Question {
    id: i64,
    ask: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    account: String,
    #[serde(default)]
    cape: String,
}

type Line = (BufReader<OwnedReadHalf>, OwnedWriteHalf, Question);

impl Link {
    pub async fn open() -> std::io::Result<Self> {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|e| std::io::Error::other(e.to_string()))?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        Ok(Self { listener, port, key: URL_SAFE_NO_PAD.encode(key).into() })
    }

    /// The secret in [`Self::value`], for the masker of the log.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The value of [`VARIABLE`] for the game.
    pub fn value(&self) -> String {
        format!("{}:{}", self.port, self.key)
    }

    /// Waits for the game and answers it until it hangs up. `cape` is the own cape that is on right
    /// now: the game hears it at the start and with every change. Drop the future when the game has
    /// ended.
    pub async fn serve(self, answers: impl Answers, cape: watch::Receiver<Option<LinkCape>>) {
        let (reader, writer, hello) = self.game().await;
        // From here on nobody else gets in.
        let answers = Arc::new(answers);
        let (tx, rx) = mpsc::channel::<String>(AT_ONCE);
        tokio::select! {
            () = questions(reader, hello, answers, tx.clone(), cape.clone()) => {}
            () = tell(cape, tx) => {}
            () = write(writer, rx) => {}
        }
    }

    /// The first one that knows the key. A stranger that says nothing keeps nobody waiting.
    async fn game(self) -> Line {
        let mut trying: JoinSet<Option<Line>> = JoinSet::new();
        loop {
            tokio::select! {
                new = self.listener.accept(), if trying.len() < WAITING => match new {
                    Ok((stream, _)) => {
                        trying.spawn(greet(stream, self.key.clone()));
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
                },
                Some(done) = trying.join_next() => if let Ok(Some(line)) = done {
                    return line;
                },
            }
        }
    }
}

/// Every byte is looked at, however early the first difference is.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |different, (x, y)| different | (x ^ y)) == 0
}

async fn greet(stream: TcpStream, key: Arc<str>) -> Option<Line> {
    let _ = stream.set_nodelay(true);
    let (read, write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let hello = tokio::time::timeout(GREETING, next(&mut reader)).await.ok()??;
    (hello.ask == "hello" && same(&hello.key, &key)).then_some((reader, write, hello))
}

/// The next question; `None`: the end, or something that is none.
async fn next(reader: &mut BufReader<OwnedReadHalf>) -> Option<Question> {
    let mut line = Vec::new();
    reader.take(MOST).read_until(b'\n', &mut line).await.ok()?;
    if !line.ends_with(b"\n") {
        return None;
    }
    serde_json::from_slice(&line).ok()
}

async fn questions<A: Answers>(
    mut reader: BufReader<OwnedReadHalf>,
    hello: Question,
    answers: Arc<A>,
    tx: mpsc::Sender<String>,
    cape: watch::Receiver<Option<LinkCape>>,
) {
    let mut working = JoinSet::new();
    let mut question = Some(hello);
    while let Some(q) = question {
        // A new sign-in at Microsoft takes seconds; the list of accounts does not wait for it.
        while working.len() >= AT_ONCE {
            working.join_next().await;
        }
        let (answers, tx, cape) = (answers.clone(), tx.clone(), cape.clone());
        working.spawn(async move {
            let _ = tx.send(answer(q, &*answers, &cape).await).await;
        });
        question = next(&mut reader).await;
    }
}

/// Every change of the own cape, wherever it was made: in the launcher or in another game.
async fn tell(mut cape: watch::Receiver<Option<LinkCape>>, tx: mpsc::Sender<String>) {
    while cape.changed().await.is_ok() {
        let line = json!({ "tell": "cape", "cape": *cape.borrow_and_update() });
        if tx.send(format!("{line}\n")).await.is_err() {
            break;
        }
    }
    // Nothing more to say; the questions go on.
    std::future::pending().await
}

async fn write(mut to: OwnedWriteHalf, mut rx: mpsc::Receiver<String>) {
    while let Some(line) = rx.recv().await {
        if to.write_all(line.as_bytes()).await.is_err() {
            return;
        }
    }
}

async fn answer(q: Question, answers: &impl Answers, cape: &watch::Receiver<Option<LinkCape>>) -> String {
    let found: Result<Value, Refusal> = match q.ask.as_str() {
        "hello" | "accounts" => {
            answers.accounts().await.map(|accounts| json!({ "accounts": accounts, "cape": *cape.borrow() }))
        }
        "session" => answers.session(q.account).await.map(|s| {
            let mut out = json!({ "name": s.name, "uuid": s.uuid, "token": s.token.expose() });
            for (field, value) in [("xuid", s.xuid), ("clientId", s.client_id)] {
                if let Some(value) = value {
                    out[field] = value.into();
                }
            }
            out
        }),
        "login" => answers.login().await.map(|()| json!({})),
        "capes" => answers.capes().await.map(|capes| json!({ "capes": capes })),
        "cape" => answers.wear(Some(q.cape).filter(|c| !c.is_empty())).await.map(|()| json!({})),
        "capepage" => answers.cape_page().await.map(|()| json!({})),
        _ => Err(Refusal::new("UNKNOWN", "Das kennt dieser Launcher noch nicht.")),
    };
    let line = match found {
        Ok(ok) => json!({ "id": q.id, "ok": ok }),
        Err(no) => json!({ "id": q.id, "error": { "code": no.code, "text": no.text } }),
    };
    format!("{line}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(watch::Sender<Option<LinkCape>>);

    fn stripes() -> LinkCape {
        LinkCape { id: "s".into(), name: "Streifen".into(), file: "/capes/s.png".into() }
    }

    impl Answers for Fake {
        async fn accounts(&self) -> Result<Vec<LinkAccount>, Refusal> {
            Ok(vec![LinkAccount { id: "a".into(), name: "Eins".into(), uuid: "0a".into(), active: true }])
        }

        async fn session(&self, account: String) -> Result<LinkSession, Refusal> {
            match account.as_str() {
                "a" => Ok(LinkSession {
                    name: "Eins".into(),
                    uuid: "0a".into(),
                    token: Secret::new("geheimes-token"),
                    xuid: Some("77".into()),
                    client_id: None,
                }),
                "slow" => std::future::pending().await,
                _ => Err(Refusal::new("LOGIN_NEEDED", "Bitte neu anmelden.")),
            }
        }

        async fn login(&self) -> Result<(), Refusal> {
            Ok(())
        }

        async fn capes(&self) -> Result<Vec<LinkCape>, Refusal> {
            Ok(vec![stripes()])
        }

        async fn wear(&self, cape: Option<String>) -> Result<(), Refusal> {
            self.0.send_replace(cape.map(|_| stripes()));
            Ok(())
        }

        async fn cape_page(&self) -> Result<(), Refusal> {
            Ok(())
        }
    }

    struct Game {
        r: BufReader<OwnedReadHalf>,
        w: OwnedWriteHalf,
    }

    impl Game {
        async fn connect(port: u16) -> Self {
            let (r, w) = TcpStream::connect(("127.0.0.1", port)).await.unwrap().into_split();
            Self { r: BufReader::new(r), w }
        }

        async fn say(&mut self, what: Value) {
            self.w.write_all(format!("{what}\n").as_bytes()).await.unwrap();
        }

        /// `None`: hung up.
        async fn hear(&mut self) -> Option<Value> {
            let mut line = String::new();
            let read = tokio::time::timeout(Duration::from_secs(5), self.r.read_line(&mut line)).await.unwrap();
            (read.unwrap_or(0) > 0).then(|| serde_json::from_str(&line).unwrap())
        }
    }

    /// Port, key and the running line.
    async fn start() -> (u16, String, tokio::task::JoinHandle<()>) {
        let link = Link::open().await.unwrap();
        let value = link.value();
        let (port, key) = value.split_once(':').unwrap();
        let (cape, on) = watch::channel(None);
        (port.parse().unwrap(), key.to_string(), tokio::spawn(link.serve(Fake(cape), on)))
    }

    #[tokio::test]
    async fn accounts_and_a_session() {
        let (port, key, _task) = start().await;
        assert!(key.len() >= 40 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'), "{key}");
        let mut game = Game::connect(port).await;
        game.say(json!({ "id": 1, "ask": "hello", "key": key, "version": "26.4.1" })).await;
        let list = json!([{ "id": "a", "name": "Eins", "uuid": "0a", "active": true }]);
        assert_eq!(game.hear().await.unwrap(), json!({ "id": 1, "ok": { "accounts": list, "cape": null } }));
        game.say(json!({ "id": 2, "ask": "session", "account": "a" })).await;
        assert_eq!(
            game.hear().await.unwrap(),
            json!({ "id": 2, "ok": { "name": "Eins", "uuid": "0a", "token": "geheimes-token", "xuid": "77" } })
        );
        game.say(json!({ "id": 3, "ask": "session", "account": "b" })).await;
        assert_eq!(
            game.hear().await.unwrap(),
            json!({ "id": 3, "error": { "code": "LOGIN_NEEDED", "text": "Bitte neu anmelden." } })
        );
        game.say(json!({ "id": 4, "ask": "login" })).await;
        assert_eq!(game.hear().await.unwrap(), json!({ "id": 4, "ok": {} }));
        game.say(json!({ "id": 5, "ask": "delete everything" })).await;
        assert_eq!(game.hear().await.unwrap()["error"]["code"], "UNKNOWN");
    }

    #[tokio::test]
    async fn own_capes_and_every_change_of_them() {
        let (port, key, _task) = start().await;
        let mut game = Game::connect(port).await;
        game.say(json!({ "id": 1, "ask": "hello", "key": key })).await;
        game.hear().await.unwrap();
        game.say(json!({ "id": 2, "ask": "capes" })).await;
        let cape = json!({ "id": "s", "name": "Streifen", "file": "/capes/s.png" });
        assert_eq!(game.hear().await.unwrap(), json!({ "id": 2, "ok": { "capes": [cape.clone()] } }));
        // On, in the list of the accounts too, and off again. Told without being asked.
        for (id, name, on) in [(3, "s", cape), (5, "", Value::Null)] {
            game.say(json!({ "id": id, "ask": "cape", "cape": name })).await;
            let both = [game.hear().await.unwrap(), game.hear().await.unwrap()];
            assert!(both.contains(&json!({ "id": id, "ok": {} })), "{both:?}");
            assert!(both.contains(&json!({ "tell": "cape", "cape": on })), "{both:?}");
            game.say(json!({ "id": id + 1, "ask": "accounts" })).await;
            assert_eq!(game.hear().await.unwrap()["ok"]["cape"], on);
        }
        game.say(json!({ "id": 7, "ask": "capepage" })).await;
        assert_eq!(game.hear().await.unwrap(), json!({ "id": 7, "ok": {} }));
    }

    #[tokio::test]
    async fn the_list_does_not_wait_for_a_slow_sign_in() {
        let (port, key, _task) = start().await;
        let mut game = Game::connect(port).await;
        game.say(json!({ "id": 1, "ask": "hello", "key": key })).await;
        game.hear().await.unwrap();
        game.say(json!({ "id": 2, "ask": "session", "account": "slow" })).await;
        game.say(json!({ "id": 3, "ask": "accounts" })).await;
        assert_eq!(game.hear().await.unwrap()["id"], 3);
    }

    #[tokio::test]
    async fn without_the_key_nothing_is_said() {
        let (port, key, task) = start().await;
        // Says nothing, and stays.
        let _silent = Game::connect(port).await;
        for wrong in [
            json!({ "id": 1, "ask": "hello", "key": "falsch" }),
            json!({ "id": 1, "ask": "hello" }),
            json!({ "id": 1, "ask": "accounts", "key": key }),
            json!("hello"),
        ] {
            let mut stranger = Game::connect(port).await;
            stranger.say(wrong).await;
            assert_eq!(stranger.hear().await, None);
        }
        let mut endless = Game::connect(port).await;
        // The other end hangs up while this one still writes.
        let _ = endless.w.write_all(&vec![b'x'; 2 * MOST as usize]).await;
        assert_eq!(endless.hear().await, None);
        // All of that did not take the place of the game.
        let mut game = Game::connect(port).await;
        game.say(json!({ "id": 1, "ask": "hello", "key": key })).await;
        assert_eq!(game.hear().await.unwrap()["id"], 1);
        // The key works once.
        assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
        drop(game);
        tokio::time::timeout(Duration::from_secs(5), task).await.unwrap().unwrap();
    }
}
