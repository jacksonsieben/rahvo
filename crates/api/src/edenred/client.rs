//! Client of the Edenred app's private API (spec 10, "The Edenred app API").
//! Edenred doesn't document it: everything here comes from a test of the
//! Android app, and may change without notice.
//!
//! Every call carries the query of [`query`] and, once signed in, the token as it is in
//! `Authorization`, without `Bearer`. The cookies Edenred sets live in a
//! [`Jar`] the caller keeps: the setup's step 2 must run in step 1's cookie
//! session.
//!
//! The password, the code, the PIN and every token Edenred gives are
//! [`Secret`]s, which no `{:?}` shows. An [`Error`] says which call answered
//! what, never what was sent or what Edenred wrote.

use std::{fmt, time::Duration};

use axum::{
    body::Bytes,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
};
use rahvo_domain::sync::minor_units;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::CURRENCY;
use crate::https;

/// Edenred's own address.
pub const BASE: &str = "https://www.myedenred.pt/edenred-customer/v2";
/// The version of the Android app Rahvo says it is. Edenred may stop taking an
/// old one: then a release of Rahvo changes this. Last checked 2026-12-28,
/// against version 4.2.9 of the app (spec 10).
pub const APP_VERSION: &str = "4.2.9";
const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_BODY: usize = 4 * 1024 * 1024;

/// What every call carries.
pub fn query() -> String {
    format!("appVersion={APP_VERSION}&appType=ANDROID&channel=MOBILE")
}
/// The most cookies a jar keeps, and the longest one: more is no session.
const MOST_COOKIES: usize = 50;
const LONGEST_COOKIE: usize = 4096;

/// Something that signs in, kept out of `{:?}` and of every log.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// The cookies of one Edenred session. Only `name=value` is kept: every
/// cookie goes back to Edenred, and to nowhere else.
#[derive(Default, Clone)]
pub struct Jar {
    cookies: Vec<(String, String)>,
}

impl fmt::Debug for Jar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Jar({} cookies)", self.cookies.len())
    }
}

impl Jar {
    /// Keeps what the `Set-Cookie` headers of an answer set, and forgets what
    /// they expire.
    fn keep(&mut self, headers: &HeaderMap) {
        for line in headers.get_all(header::SET_COOKIE) {
            let Ok(line) = line.to_str() else { continue };
            let mut parts = line.split(';');
            let Some((name, value)) = parts.next().and_then(|pair| pair.split_once('=')) else {
                continue;
            };
            let (name, value) = (name.trim(), value.trim());
            if name.is_empty() || name.len() + value.len() > LONGEST_COOKIE {
                continue;
            }
            let expired = value.is_empty()
                || parts.any(|attribute| {
                    attribute.split_once('=').is_some_and(|(key, age)| {
                        key.trim().eq_ignore_ascii_case("max-age")
                            && age.trim().parse::<i64>().is_ok_and(|age| age <= 0)
                    })
                });
            self.cookies.retain(|(kept, _)| kept != name);
            if !expired && self.cookies.len() < MOST_COOKIES {
                self.cookies.push((name.to_owned(), value.to_owned()));
            }
        }
    }

    /// The `Cookie` header that sends them back, if there are any.
    fn header(&self) -> Option<HeaderValue> {
        if self.cookies.is_empty() {
            return None;
        }
        let line = self
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        let mut value = HeaderValue::from_str(&line).ok()?;
        value.set_sensitive(true);
        Some(value)
    }

    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }
}

/// Why Edenred refused, as far as its answer says. Read from what it wrote,
/// which is never kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Sign-in is blocked: too many tries, or the account is.
    Locked,
    /// The code is no longer good.
    Expired,
    /// Anything else: wrong e-mail, password, code or PIN.
    Wrong,
}

/// What to do about an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Not reached, too slow, failing or redirecting: try again later.
    Unavailable,
    /// Sent to Edenred's maintenance page: it may take hours.
    Maintenance,
    /// 4xx, and what it seems to say.
    Refused(Refusal),
    /// An answer Rahvo doesn't understand: the app's API may have changed.
    Changed,
}

/// A call that failed. Safe to log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub endpoint: &'static str,
    pub status: Option<u16>,
    /// What failed here, or the shape of an answer Rahvo doesn't understand:
    /// its keys and the types of its values, never a value.
    pub reason: Option<String>,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Edenred, {}: ", self.endpoint)?;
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

/// A card of the login, as `/protected/card/list` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// What opens its movements: kept only sealed.
    pub id: Secret,
    /// As Edenred shows it, which may be masked already.
    pub number: String,
    pub product: String,
    pub product_type: String,
}

/// What a card holds and its last movements, as
/// `/protected/card/{id}/accountmovement` gives them: at most 60, the newest.
#[derive(Debug, Clone, PartialEq)]
pub struct CardMovements {
    /// `availableBalance`, in minor units.
    pub available_minor: i64,
    /// Each as it came: one that can't be read doesn't spoil the others.
    pub movements: Vec<Value>,
}

/// What signing in with the PIN gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinSignIn {
    /// A token for about an hour.
    Token(Secret),
    /// Edenred wants a code again: the login must be set up again.
    Challenge,
}

/// The API, at Edenred's address or a stand-in's.
#[derive(Clone)]
pub struct EdenredApi {
    https: https::Client,
    base: String,
}

const SIGN_IN: &str = "POST /authenticate/default";
const CHALLENGE: &str = "POST /authenticate/default/challenge";
const REMEMBER: &str = "POST /protected/pin";
const PIN_SIGN_IN: &str = "POST /authenticate/pin";
const CARDS: &str = "GET /protected/card/list";
const MOVEMENTS: &str = "GET /protected/card/{id}/accountmovement";

impl EdenredApi {
    pub fn at(https: https::Client, base: String) -> Self {
        Self { https, base }
    }

    /// Step 1: the e-mail and the password. Edenred e-mails a code; the answer
    /// is the `challengeId` step 2 confirms.
    pub async fn sign_in(
        &self,
        jar: &mut Jar,
        email: &str,
        password: &Secret,
    ) -> Result<Secret, Error> {
        let body = json!({ "userId": email, "password": password.expose(), "rememberMe": true });
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            challenge_id: Id,
        }
        let data: Data = self.call(SIGN_IN, jar, None, Some(body)).await?;
        Ok(data.challenge_id.0)
    }

    /// Step 2: the code from the e-mail, in step 1's cookie session. The
    /// answer is the token step 3 uses.
    pub async fn confirm(
        &self,
        jar: &mut Jar,
        email: &str,
        password: &Secret,
        challenge: &Secret,
        code: &Secret,
    ) -> Result<Secret, Error> {
        let body = json!({
            "userId": email,
            "password": password.expose(),
            "rememberMe": true,
            "authenticationMfaProcessId": challenge.expose(),
            "token": code.expose(),
        });
        let data: TokenData = self.call(CHALLENGE, jar, None, Some(body)).await?;
        Ok(data.token.0)
    }

    /// Step 3: the PIN, with step 2's token. The answer is the
    /// `rememberMeToken`, which signs in with the PIN from then on.
    pub async fn remember(
        &self,
        jar: &mut Jar,
        token: &Secret,
        email: &str,
        pin: &Secret,
    ) -> Result<Secret, Error> {
        let body = json!({ "userId": email, "password": pin.expose() });
        #[derive(Deserialize)]
        struct Data {
            value: Id,
        }
        let data: Data = self.call(REMEMBER, jar, Some(token), Some(body)).await?;
        Ok(data.value.0)
    }

    /// Signs in with the `rememberMeToken` and the PIN, as each sync does.
    pub async fn sign_in_with_pin(
        &self,
        jar: &mut Jar,
        remember: &Secret,
        pin: &Secret,
    ) -> Result<PinSignIn, Error> {
        let body = json!({ "userId": remember.expose(), "password": pin.expose() });
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            token: Option<Id>,
            challenge_id: Option<Id>,
        }
        let data: Data = self.call(PIN_SIGN_IN, jar, None, Some(body)).await?;
        match (data.token, data.challenge_id) {
            (_, Some(_)) => Ok(PinSignIn::Challenge),
            (Some(token), None) => Ok(PinSignIn::Token(token.0)),
            (None, None) => Err(Error {
                kind: ErrorKind::Changed,
                endpoint: PIN_SIGN_IN,
                status: Some(200),
                reason: Some("neither a token nor a challenge".to_owned()),
            }),
        }
    }

    /// The login's cards, of every kind.
    pub async fn cards(&self, jar: &mut Jar, token: &Secret) -> Result<Vec<Card>, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Product {
            #[serde(default)]
            name: String,
            product_type: String,
        }
        #[derive(Deserialize)]
        struct Item {
            id: Id,
            #[serde(default)]
            number: String,
            product: Product,
        }
        let items: Vec<Item> = self.call(CARDS, jar, Some(token), None).await?;
        Ok(items
            .into_iter()
            .map(|item| Card {
                id: item.id.0,
                number: item.number,
                product: item.product.name,
                product_type: item.product.product_type,
            })
            .collect())
    }

    /// What a card holds and its last movements. Edenred takes no paging
    /// parameters for a meal card.
    pub async fn movements(
        &self,
        jar: &mut Jar,
        token: &Secret,
        card: &Secret,
    ) -> Result<CardMovements, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Account {
            available_balance: Value,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            account: Account,
            movement_list: Vec<Value>,
        }
        let path = MOVEMENTS
            .split_once(' ')
            .map(|(_, path)| path.replace("{id}", &segment(card.expose())))
            .expect("a method and a path");
        let data: Data = self
            .call_at(MOVEMENTS, &path, jar, Some(token), None)
            .await?;
        let available_minor = decimal(&data.account.available_balance)
            .and_then(|amount| minor_units(&amount, CURRENCY))
            .ok_or_else(|| Error {
                kind: ErrorKind::Changed,
                endpoint: MOVEMENTS,
                status: Some(200),
                reason: Some("a balance that is no amount".to_owned()),
            })?;
        Ok(CardMovements {
            available_minor,
            movements: data.movement_list,
        })
    }

    /// One call, and the `data` of its answer.
    async fn call<T: DeserializeOwned>(
        &self,
        endpoint: &'static str,
        jar: &mut Jar,
        token: Option<&Secret>,
        body: Option<Value>,
    ) -> Result<T, Error> {
        let (_, path) = endpoint.split_once(' ').expect("a method and a path");
        self.call_at(endpoint, path, jar, token, body).await
    }

    /// [`Self::call`] at a path that has something secret in it: an [`Error`]
    /// only ever names the `endpoint`.
    async fn call_at<T: DeserializeOwned>(
        &self,
        endpoint: &'static str,
        path: &str,
        jar: &mut Jar,
        token: Option<&Secret>,
        body: Option<Value>,
    ) -> Result<T, Error> {
        let (method, _) = endpoint.split_once(' ').expect("a method and a path");
        let method = if method == "GET" {
            Method::GET
        } else {
            Method::POST
        };
        let url = format!("{}{path}?{}", self.base.trim_end_matches('/'), query());
        let mut headers = HeaderMap::new();
        if let Some(token) = token {
            // The bare token: Edenred refuses `Bearer`.
            let mut value = HeaderValue::from_str(token.expose()).map_err(|_| Error {
                kind: ErrorKind::Changed,
                endpoint,
                status: None,
                reason: Some("a token that can't be a header".to_owned()),
            })?;
            value.set_sensitive(true);
            headers.insert(header::AUTHORIZATION, value);
        }
        if let Some(cookies) = jar.header() {
            headers.insert(header::COOKIE, cookies);
        }
        let body = match body {
            Some(body) => {
                headers.insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                );
                Bytes::from(body.to_string())
            }
            None => Bytes::new(),
        };
        let answer = self
            .https
            .call(https::Call {
                method,
                url: &url,
                headers,
                body,
                timeout: TIMEOUT,
                max_body: MAX_BODY,
            })
            .await
            // Not reached, or a wrong address (the server's setting): nothing
            // about Edenred changed.
            .map_err(|error| Error {
                kind: ErrorKind::Unavailable,
                endpoint,
                status: None,
                reason: Some(error.to_string()),
            })?;
        jar.keep(&answer.headers);
        let status = answer.status;
        let failed = |kind, reason: Option<String>| Error {
            kind,
            endpoint,
            status: Some(status.as_u16()),
            reason,
        };
        if status.is_redirection() {
            // Never followed: Edenred sends the app to its maintenance page.
            let maintenance = answer
                .headers
                .get(header::LOCATION)
                .and_then(|location| location.to_str().ok())
                .is_some_and(|location| location.to_ascii_lowercase().contains("maintenance"));
            let (kind, reason) = if maintenance {
                (ErrorKind::Maintenance, "to the maintenance page")
            } else {
                (ErrorKind::Unavailable, "a redirect")
            };
            return Err(failed(kind, Some(reason.to_owned())));
        }
        if status.is_server_error() || status == StatusCode::REQUEST_TIMEOUT {
            return Err(failed(ErrorKind::Unavailable, None));
        }
        if status.is_client_error() {
            return Err(failed(
                ErrorKind::Refused(refusal(status, &answer.body)),
                None,
            ));
        }
        if !status.is_success() {
            return Err(failed(ErrorKind::Changed, None));
        }
        let changed =
            |body: &[u8]| failed(ErrorKind::Changed, Some(format!("got {}", shape(body))));
        #[derive(Deserialize)]
        struct Envelope<T> {
            data: T,
        }
        serde_json::from_slice::<Envelope<T>>(&answer.body)
            .map(|envelope| envelope.data)
            .map_err(|_| changed(&answer.body))
    }
}

#[derive(Deserialize)]
struct TokenData {
    token: Id,
}

/// A value Edenred gives as a string or a number: kept as a [`Secret`].
struct Id(Secret);

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::String(text) if !text.trim().is_empty() => Ok(Self(Secret(text))),
            Value::Number(number) => Ok(Self(Secret(number.to_string()))),
            _ => Err(serde::de::Error::custom("not an id")),
        }
    }
}

/// An amount as Edenred writes it, a number or a string, as decimal text.
pub(super) fn decimal(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.trim().to_owned()),
        _ => None,
    }
}

/// A card's id as one part of a path, whatever it has in it.
fn segment(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for byte in id.trim().bytes() {
        if byte.is_ascii_alphanumeric() || b"-_~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// What a refusal seems to say. The status first, then words of the answer;
/// Edenred's error bodies aren't known well, so anything else is `Wrong`.
fn refusal(status: StatusCode, body: &[u8]) -> Refusal {
    if matches!(status.as_u16(), 423 | 429) {
        return Refusal::Locked;
    }
    let text = String::from_utf8_lossy(body).to_lowercase();
    if ["block", "bloque", "locked", "too many", "demasiad"]
        .iter()
        .any(|word| text.contains(word))
    {
        Refusal::Locked
    } else if text.contains("expir") {
        Refusal::Expired
    } else {
        Refusal::Wrong
    }
}

/// The shape of an answer, for the log: its keys and the types of its values,
/// a few levels deep, never a value. A token in it stays out of the log.
pub fn shape(body: &[u8]) -> String {
    fn of(value: &Value, depth: usize, out: &mut String) {
        match value {
            Value::Null => out.push_str("null"),
            Value::Bool(_) => out.push_str("bool"),
            Value::Number(_) => out.push_str("number"),
            Value::String(_) => out.push_str("string"),
            Value::Array(items) => {
                out.push('[');
                match items.first() {
                    Some(_) if depth >= 4 => out.push('…'),
                    Some(first) => of(first, depth + 1, out),
                    None => {}
                }
                out.push(']');
            }
            Value::Object(fields) => {
                out.push('{');
                if depth >= 4 {
                    out.push('…');
                } else {
                    for (n, (key, value)) in fields.iter().take(20).enumerate() {
                        if n > 0 {
                            out.push_str(", ");
                        }
                        // A key is a name the app's API chose; a long or odd
                        // one could be data, so it isn't shown.
                        if key.len() <= 40
                            && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                        {
                            out.push_str(key);
                        } else {
                            out.push('?');
                        }
                        out.push_str(": ");
                        of(value, depth + 1, out);
                    }
                }
                out.push('}');
            }
        }
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(value) => {
            let mut out = String::new();
            of(&value, 0, &mut out);
            out
        }
        Err(_) if body.is_empty() => "nothing".to_owned(),
        Err(_) => format!("{} bytes that aren't JSON", body.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_has_the_app_version() {
        assert_eq!(query(), "appVersion=4.2.9&appType=ANDROID&channel=MOBILE");
    }

    #[test]
    fn a_secret_is_never_shown() {
        let secret = Secret::new("an invented token");
        assert_eq!(format!("{secret:?}"), "Secret(…)");
        assert_eq!(secret.expose(), "an invented token");
        let card = Card {
            id: Secret::new("991"),
            number: "4821".into(),
            product: "Refeição".into(),
            product_type: "RESTAURANT".into(),
        };
        assert!(!format!("{card:?}").contains("991"));
    }

    #[test]
    fn a_card_id_is_one_part_of_a_path() {
        assert_eq!(segment("invented-card_1001"), "invented-card_1001");
        assert_eq!(segment(" a/b?c=ç "), "a%2Fb%3Fc%3D%C3%A7");
        assert_eq!(segment(".."), "%2E%2E");
    }

    #[test]
    fn an_amount_is_read_as_it_is_written() {
        let minor = |text: &str| {
            let value: Value = serde_json::from_str(text).unwrap();
            decimal(&value).and_then(|amount| minor_units(&amount, CURRENCY))
        };
        assert_eq!(minor("-9.80"), Some(-980));
        assert_eq!(minor("117.3"), Some(11_730));
        assert_eq!(minor("176"), Some(17_600));
        assert_eq!(minor("0.07"), Some(7));
        assert_eq!(minor("\"-9.80\""), Some(-980));
        for none in ["null", "\"n/a\"", "1.234", "{}"] {
            assert_eq!(minor(none), None, "{none}");
        }
    }

    fn set_cookies(lines: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for line in lines {
            headers.append(header::SET_COOKIE, HeaderValue::from_str(line).unwrap());
        }
        headers
    }

    #[test]
    fn the_jar_keeps_and_forgets_cookies() {
        let mut jar = Jar::default();
        assert!(jar.header().is_none());
        jar.keep(&set_cookies(&[
            "SESSION=abc; Path=/; Secure; HttpOnly",
            "lb=one; Max-Age=3600",
            "broken",
        ]));
        let header = jar.header().unwrap();
        assert!(header.is_sensitive());
        assert_eq!(header, "SESSION=abc; lb=one");
        jar.keep(&set_cookies(&["SESSION=def", "lb=; Max-Age=0"]));
        assert_eq!(jar.header().unwrap(), "SESSION=def");
        jar.keep(&set_cookies(&["SESSION=x; max-age=0"]));
        assert!(jar.is_empty());
    }

    #[test]
    fn a_refusal_says_what_it_can() {
        let wrong = br#"{"message":"Invalid credentials"}"#;
        assert_eq!(refusal(StatusCode::UNAUTHORIZED, wrong), Refusal::Wrong);
        assert_eq!(refusal(StatusCode::BAD_REQUEST, b""), Refusal::Wrong);
        assert_eq!(
            refusal(StatusCode::FORBIDDEN, br#"{"message":"User blocked"}"#),
            Refusal::Locked
        );
        assert_eq!(refusal(StatusCode::TOO_MANY_REQUESTS, b""), Refusal::Locked);
        assert_eq!(
            refusal(StatusCode::BAD_REQUEST, br#"{"message":"Token expired"}"#),
            Refusal::Expired
        );
    }

    #[test]
    fn a_shape_has_no_value() {
        let body = br#"{"data":{"token":"an-invented-token","n":3,"list":[{"a":true}]},"x":null}"#;
        let shown = shape(body);
        assert_eq!(
            shown,
            "{data: {list: [{a: bool}], n: number, token: string}, x: null}"
        );
        assert!(!shown.contains("invented"));
        assert_eq!(shape(b""), "nothing");
        assert_eq!(shape(b"<html>"), "6 bytes that aren't JSON");
        let odd = shape(br#"{"an-invented-token-as-a-key":1}"#);
        assert_eq!(odd, "{?: number}");
    }
}
