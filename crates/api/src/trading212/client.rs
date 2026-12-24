//! Client of the Trading 212 public API (spec 08, "The Trading 212 public API").
//! It only reads: there is no call here that places or cancels an order.
//!
//! One method is one call; following pages and trying again belong to whoever
//! calls, except for waiting out a rate limit ([`patient`]).
//!
//! The key opens somebody's broker account, so no `{:?}` shows it, and an
//! [`Error`] only says which endpoint answered what.

use std::{fmt, time::Duration};

use axum::{
    body::Bytes,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Utc;
use rahvo_domain::investment::{Scope, is_credential, wait_for_reset};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use super::types::{Page, Position, Summary};
use crate::https;

const TIMEOUT: Duration = Duration::from_secs(30);
/// The list of every instrument is the largest answer.
const MAX_BODY: usize = 32 * 1024 * 1024;
/// The most items a page has.
pub const PAGE_ITEMS: u32 = 50;
/// The wait when a rate limit doesn't say when it ends.
const DEFAULT_WAIT: Duration = Duration::from_secs(5);
/// A limit that "ended" and still refuses is asked again after this.
const LEAST_WAIT: Duration = Duration::from_millis(250);
/// How often one call waits for a rate limit before it gives up.
const MOST_WAITS: usize = 6;

/// Real money, or Trading 212's practice account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Live,
    Demo,
}

impl Environment {
    /// The value stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Demo => "demo",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "live" => Some(Self::Live),
            "demo" => Some(Self::Demo),
            _ => None,
        }
    }

    pub(super) fn base(self) -> &'static str {
        match self {
            Self::Live => "https://live.trading212.com/api/v0",
            Self::Demo => "https://demo.trading212.com/api/v0",
        }
    }
}

/// A key and its secret, kept out of `{:?}`. Serialised only to be sealed.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credentials {
    key: String,
    secret: String,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credentials(…)")
    }
}

impl Credentials {
    /// `None` when they can't be a key and a secret, whatever Trading 212 says.
    pub fn new(key: &str, secret: &str) -> Option<Self> {
        let (key, secret) = (key.trim(), secret.trim());
        (is_credential(key) && !key.contains(':') && is_credential(secret)).then(|| Self {
            key: key.to_owned(),
            secret: secret.to_owned(),
        })
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    fn header(&self) -> HeaderValue {
        let pair = STANDARD.encode(format!("{}:{}", self.key, self.secret));
        let mut value = HeaderValue::from_str(&format!("Basic {pair}")).expect("base64 is a value");
        value.set_sensitive(true);
        value
    }
}

/// What to do about an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// 401: the key or the secret is wrong, or the key is gone.
    KeyRefused,
    /// 403: the key may not read this.
    Missing(Scope),
    /// 429, and how long until calls are taken again.
    RateLimited(Duration),
    /// Not reached, too slow, or failing: try again later.
    Unavailable,
    /// The call was wrong: trying it again won't help.
    Refused,
    /// The answer is not what the API documents.
    Unexpected,
}

/// A call that failed. Safe to log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub endpoint: &'static str,
    pub status: Option<u16>,
    /// What failed here; never what Trading 212 wrote.
    pub reason: Option<String>,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Trading 212, GET {}: ", self.endpoint)?;
        match self.status {
            Some(status) => write!(f, "{status}")?,
            None => f.write_str("no answer")?,
        }
        match &self.reason {
            Some(reason) => write!(f, " ({reason})"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Error {}

/// One of the three histories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum History {
    Transactions,
    Dividends,
    Orders,
}

impl History {
    pub const ALL: [Self; 3] = [Self::Transactions, Self::Dividends, Self::Orders];

    /// The value stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Transactions => "transactions",
            Self::Dividends => "dividends",
            Self::Orders => "orders",
        }
    }

    fn endpoint(self) -> &'static str {
        match self {
            Self::Transactions => "/equity/history/transactions",
            Self::Dividends => "/equity/history/dividends",
            Self::Orders => "/equity/history/orders",
        }
    }

    fn scope(self) -> Scope {
        match self {
            Self::Transactions => Scope::Transactions,
            Self::Dividends => Scope::Dividends,
            Self::Orders => Scope::Orders,
        }
    }
}

/// An answer, and how long to leave the endpoint alone after it.
struct Answered {
    body: Bytes,
    rest: Duration,
}

/// The API, with one key.
#[derive(Clone)]
pub struct Trading212Api {
    https: https::Client,
    base: String,
    credentials: Credentials,
}

impl Trading212Api {
    /// With another base address than Trading 212's own: a stand-in, for the
    /// preview and tests.
    pub fn at(https: https::Client, base: String, credentials: Credentials) -> Self {
        Self {
            https,
            base,
            credentials,
        }
    }

    pub async fn summary(&self) -> Result<Summary, Error> {
        let endpoint = "/equity/account/summary";
        let answered = self.get(endpoint, "", Scope::Account).await?;
        read(endpoint, &answered.body)
    }

    /// The holdings; one that can't be read fails the whole call, because the
    /// rest would pass for everything.
    pub async fn positions(&self) -> Result<Vec<Position>, Error> {
        let endpoint = "/equity/positions";
        let answered = self.get(endpoint, "", Scope::Portfolio).await?;
        read(endpoint, &answered.body)
    }

    /// The page of a history that `query` names, or its first one, and how long
    /// to wait before asking for the next.
    pub async fn history(
        &self,
        history: History,
        query: Option<&str>,
    ) -> Result<(Page, Duration), Error> {
        let endpoint = history.endpoint();
        let first = format!("limit={PAGE_ITEMS}");
        let answered = self
            .get(endpoint, query.unwrap_or(&first), history.scope())
            .await?;
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Body {
            items: Vec<Value>,
            next_page_path: Option<String>,
        }
        let body: Body = read(endpoint, &answered.body)?;
        let page = Page {
            items: body.items,
            next: body.next_page_path.as_deref().and_then(next_query),
        };
        Ok((page, answered.rest))
    }

    /// Whether the key may read what `scope` covers: its smallest call.
    pub async fn allows(&self, scope: Scope) -> Result<(), Error> {
        let (endpoint, query) = match scope {
            Scope::Account => ("/equity/account/summary", ""),
            Scope::Portfolio => ("/equity/positions", ""),
            Scope::Orders => (History::Orders.endpoint(), "limit=1"),
            Scope::Dividends => (History::Dividends.endpoint(), "limit=1"),
            Scope::Transactions => (History::Transactions.endpoint(), "limit=1"),
            Scope::Metadata => ("/equity/metadata/instruments", ""),
        };
        self.get(endpoint, query, scope).await.map(|_| ())
    }

    async fn get(
        &self,
        endpoint: &'static str,
        query: &str,
        scope: Scope,
    ) -> Result<Answered, Error> {
        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, self.credentials.header());
        let separator = if query.is_empty() { "" } else { "?" };
        let url = format!("{}{endpoint}{separator}{query}", self.base);
        let answer = self
            .https
            .call(https::Call {
                method: Method::GET,
                url: &url,
                headers,
                body: Bytes::new(),
                timeout: TIMEOUT,
                max_body: MAX_BODY,
            })
            .await
            .map_err(|error| Error {
                kind: match error {
                    https::CallError::Invalid(_) => ErrorKind::Refused,
                    https::CallError::Failed(_) => ErrorKind::Unavailable,
                },
                endpoint,
                status: None,
                reason: Some(error.to_string()),
            })?;
        if answer.status.is_success() {
            let used_up = number(&answer.headers, "x-ratelimit-remaining") == Some(0);
            return Ok(Answered {
                rest: if used_up {
                    until_reset(&answer.headers)
                } else {
                    Duration::ZERO
                },
                body: answer.body,
            });
        }
        Err(Error {
            kind: match answer.status {
                StatusCode::UNAUTHORIZED => ErrorKind::KeyRefused,
                StatusCode::FORBIDDEN => ErrorKind::Missing(scope),
                StatusCode::TOO_MANY_REQUESTS => {
                    ErrorKind::RateLimited(until_reset(&answer.headers))
                }
                StatusCode::REQUEST_TIMEOUT => ErrorKind::Unavailable,
                status if status.is_server_error() => ErrorKind::Unavailable,
                _ => ErrorKind::Refused,
            },
            endpoint,
            status: Some(answer.status.as_u16()),
            reason: None,
        })
    }
}

/// Makes a call, and again each time a rate limit ends, if it does within
/// `most`.
pub async fn patient<T, F, Fut>(most: Duration, mut once: F) -> Result<T, Error>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, Error>>,
{
    let mut waits = 0;
    loop {
        match once().await {
            Err(Error {
                kind: ErrorKind::RateLimited(wait),
                ..
            }) if wait <= most && waits < MOST_WAITS => {
                waits += 1;
                tokio::time::sleep(wait.max(LEAST_WAIT)).await;
            }
            answer => return answer,
        }
    }
}

fn number(headers: &HeaderMap, name: &str) -> Option<i64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

fn until_reset(headers: &HeaderMap) -> Duration {
    number(headers, "x-ratelimit-reset")
        .and_then(|reset| wait_for_reset(reset, Utc::now()).to_std().ok())
        .unwrap_or(DEFAULT_WAIT)
}

/// The query of `nextPagePath`, which is a whole path
/// (`/api/v0/equity/history/orders?limit=50&cursor=…`) or only a query. Only this
/// part is used, on the endpoint Rahvo knows: the key goes nowhere an answer says.
fn next_query(path: &str) -> Option<String> {
    let query = path.split_once('?').map_or(path, |(_, query)| query).trim();
    (query.contains('=') && query.bytes().all(|b| b.is_ascii_graphic() && b != b'#'))
        .then(|| query.to_owned())
}

/// Reads a successful answer. What serde says may quote it, so the error only has
/// the place.
fn read<T: DeserializeOwned>(endpoint: &'static str, body: &[u8]) -> Result<T, Error> {
    serde_json::from_slice(body).map_err(|error| Error {
        kind: ErrorKind::Unexpected,
        endpoint,
        status: Some(200),
        reason: Some(format!(
            "unexpected JSON at line {}, column {}",
            error.line(),
            error.column()
        )),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_never_shown() {
        let credentials = Credentials::new(" key-1 ", "hush\n").unwrap();
        assert_eq!(format!("{credentials:?}"), "Credentials(…)");
        assert_eq!(credentials.key(), "key-1");
        let header = credentials.header();
        assert!(header.is_sensitive());
        assert_eq!(header, format!("Basic {}", STANDARD.encode("key-1:hush")));
        for (key, secret) in [("", "hush"), ("key", ""), ("a:b", "hush"), ("a b", "hush")] {
            assert!(Credentials::new(key, secret).is_none(), "{key}");
        }
    }

    #[test]
    fn the_next_page_is_only_a_query() {
        let next = |path| next_query(path);
        assert_eq!(
            next("/api/v0/equity/history/orders?limit=2&cursor=1760346100000").as_deref(),
            Some("limit=2&cursor=1760346100000")
        );
        assert_eq!(
            next("limit=50&cursor=abc&time=2026-12-01T00:00:00Z").as_deref(),
            Some("limit=50&cursor=abc&time=2026-12-01T00:00:00Z")
        );
        assert_eq!(
            next("https://elsewhere.example.com/x?cursor=1").as_deref(),
            Some("cursor=1"),
            "not where it leads"
        );
        for nothing in ["", "/api/v0/equity/history/orders", "cursor=a b", "a=1#b"] {
            assert_eq!(next(nothing), None, "{nothing}");
        }
    }
}
