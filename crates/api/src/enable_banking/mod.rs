//! Client of the Enable Banking API (spec 02).
//!
//! Every call carries a JSON Web Token signed with the application's RSA key
//! ([`Application`]). One method is one call: trying again, following pages and
//! keeping the list of banks belong to whoever calls.
//!
//! Session ids and account ids let their holder read a bank account together
//! with the application's key, so they are shown by no `{:?}`, and an [`Error`]
//! only says which endpoint answered what, never the address or the bank's text.

mod types;

use std::{fmt, sync::Arc, time::Duration};

use aws_lc_rs::{rand::SystemRandom, rsa::KeyPair, signature::RSA_PKCS1_SHA256};
use axum::{
    body::Bytes,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, pem::PemObject};

use crate::https;
pub use types::*;

const BASE: &str = "https://api.enablebanking.com";
/// The gateway waits for the bank, and banks are slow.
const TIMEOUT: Duration = Duration::from_secs(60);
/// The banks of a country, or a page of transactions, with room to spare.
const MAX_BODY: usize = 16 * 1024 * 1024;
/// A token is made for each call. The API allows up to a day.
const TOKEN_SECONDS: i64 = 10 * 60;
/// How far behind the API's clock may be.
const CLOCK_SKEW_SECONDS: i64 = 30;

/// The application registered at Enable Banking: its id and private key. The key
/// is kept out of `{:?}`.
#[derive(Clone)]
pub struct Application {
    id: String,
    key: Arc<KeyPair>,
}

impl fmt::Debug for Application {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Application")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Application {
    /// `pem` is the file Enable Banking gives (PKCS#8 or PKCS#1). The error
    /// never has any of it.
    pub fn new(id: impl Into<String>, pem: &str) -> Result<Self, String> {
        let key = match PrivateKeyDer::from_pem_slice(pem.as_bytes()) {
            Ok(PrivateKeyDer::Pkcs8(der)) => KeyPair::from_pkcs8(der.secret_pkcs8_der()),
            Ok(PrivateKeyDer::Pkcs1(der)) => KeyPair::from_der(der.secret_pkcs1_der()),
            _ => return Err("not a private key in PEM".to_owned()),
        }
        .map_err(|error| format!("not an RSA private key Rahvo can use: {error}"))?;
        Ok(Self {
            id: id.into(),
            key: Arc::new(key),
        })
    }

    /// The token of one call, made at `now` (Unix seconds).
    fn token(&self, now: i64) -> String {
        let issued = now - CLOCK_SKEW_SECONDS;
        let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let signed = format!(
            "{}.{}",
            part(json!({ "typ": "JWT", "alg": "RS256", "kid": self.id })),
            part(json!({
                "iss": "enablebanking.com",
                "aud": "api.enablebanking.com",
                "iat": issued,
                "exp": now + TOKEN_SECONDS,
            })),
        );
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                signed.as_bytes(),
                &mut signature,
            )
            .expect("an RSA key signs into a buffer of its own length");
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature))
    }
}

/// What to do about an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Enable Banking or the bank was not reached, or failed: try again later.
    Unavailable,
    /// Too many calls: leave the account alone until the next scheduled time.
    RateLimited,
    /// The session expired, was revoked or closed: connect the bank again.
    SessionEnded,
    /// 401 or 403 without one of the session's codes. For the application
    /// itself, its id or key is wrong; for an account, the access is gone.
    Unauthorized,
    /// The bank doesn't give the days asked for: fewer may do.
    WrongPeriod,
    /// The call was wrong: trying it again won't help.
    Refused,
    /// The answer is not what the API documents.
    Unexpected,
}

/// A call that failed. Safe to log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    /// The call, without its ids: `GET /accounts/{uid}/transactions`.
    pub endpoint: &'static str,
    /// The status of the answer, if there was one.
    pub status: Option<u16>,
    /// Enable Banking's error code (`EXPIRED_SESSION`), or what failed here.
    pub reason: Option<String>,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Enable Banking, {}: ", self.endpoint)?;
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

/// The kind of an answer that is not a success, from its status and code.
fn kind(status: StatusCode, code: Option<&str>) -> ErrorKind {
    match code {
        Some("ASPSP_RATE_LIMIT_EXCEEDED") => return ErrorKind::RateLimited,
        Some(
            "EXPIRED_SESSION"
            | "CLOSED_SESSION"
            | "REVOKED_SESSION"
            | "SESSION_DOES_NOT_EXIST"
            | "WRONG_SESSION_STATUS",
        ) => return ErrorKind::SessionEnded,
        Some("WRONG_TRANSACTIONS_PERIOD") => return ErrorKind::WrongPeriod,
        Some("ASPSP_ERROR" | "ASPSP_TIMEOUT") => return ErrorKind::Unavailable,
        _ => {}
    }
    match status {
        StatusCode::TOO_MANY_REQUESTS => ErrorKind::RateLimited,
        StatusCode::REQUEST_TIMEOUT => ErrorKind::Unavailable,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ErrorKind::Unauthorized,
        status if status.is_server_error() => ErrorKind::Unavailable,
        _ => ErrorKind::Refused,
    }
}

/// The error code of an answer. The text beside it is the bank's and may name an
/// account, so it is dropped, and so is a code that doesn't look like one.
fn error_code(body: &[u8]) -> Option<String> {
    #[derive(Deserialize)]
    struct Body {
        error: Option<String>,
    }
    serde_json::from_slice::<Body>(body)
        .ok()?
        .error
        .filter(|code| {
            code.len() <= 64 && code.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
        })
}

/// The person at the screen, when they asked for the call themselves. Sent as
/// Enable Banking's `Psu-*` headers, so the bank counts the call as attended and
/// not against its few unattended calls a day.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Psu {
    pub ip_address: Option<std::net::IpAddr>,
    pub user_agent: Option<String>,
}

/// The API, as one application.
#[derive(Clone)]
pub struct EnableBanking {
    application: Application,
    https: https::Client,
    base: String,
    psu: Option<Psu>,
}

impl EnableBanking {
    pub fn new(application: Application) -> Self {
        Self::at(BASE, application)
    }

    /// The API at another address, for tests.
    pub fn at(base: impl Into<String>, application: Application) -> Self {
        Self {
            application,
            https: https::Client::default(),
            base: base.into(),
            psu: None,
        }
    }

    /// The same API, for calls the person at the screen asked for.
    pub fn attended(&self, psu: Psu) -> Self {
        Self {
            psu: Some(psu),
            ..self.clone()
        }
    }

    /// The application as Enable Banking has it: shows that the id and key work.
    pub async fn application(&self) -> Result<ApplicationInfo, Error> {
        self.get("GET /application", "/application", &[]).await
    }

    /// The banks of `country` (`FI`) whose personal accounts can be read.
    pub async fn banks(&self, country: &str) -> Result<Vec<Bank>, Error> {
        #[derive(Deserialize)]
        struct Banks {
            aspsps: Vec<Bank>,
        }
        let query = [
            ("country", country),
            ("psu_type", "personal"),
            ("service", "AIS"),
        ];
        let banks: Banks = self.get("GET /aspsps", "/aspsps", &query).await?;
        Ok(banks.aspsps)
    }

    /// Begins a consent: the user goes to the answer's `url`, and comes back to
    /// `redirect_url` with a code for [`Self::create_session`].
    pub async fn authorize(
        &self,
        request: &AuthorizationRequest,
    ) -> Result<AuthorizationStarted, Error> {
        self.post("POST /auth", "/auth", request).await
    }

    /// Trades the code of a consent for a session and its accounts.
    pub async fn create_session(&self, code: &str) -> Result<NewSession, Error> {
        self.post("POST /sessions", "/sessions", &json!({ "code": code }))
            .await
    }

    pub async fn session(&self, session: &SessionId) -> Result<Session, Error> {
        let path = format!("/sessions/{}", segment(session.secret()));
        self.get("GET /sessions/{id}", &path, &[]).await
    }

    /// Ends the consent at the bank.
    pub async fn delete_session(&self, session: &SessionId) -> Result<(), Error> {
        let endpoint = "DELETE /sessions/{id}";
        let path = format!("/sessions/{}", segment(session.secret()));
        self.send(endpoint, Method::DELETE, &path, Bytes::new())
            .await
            .map(|_| ())
    }

    pub async fn account(&self, account: &AccountUid) -> Result<Account, Error> {
        let path = format!("/accounts/{}/details", segment(account.secret()));
        self.get("GET /accounts/{uid}/details", &path, &[]).await
    }

    pub async fn balances(&self, account: &AccountUid) -> Result<Vec<Balance>, Error> {
        #[derive(Deserialize)]
        struct Balances {
            balances: Vec<Balance>,
        }
        let path = format!("/accounts/{}/balances", segment(account.secret()));
        let found: Balances = self.get("GET /accounts/{uid}/balances", &path, &[]).await?;
        Ok(found.balances)
    }

    /// One page of an account's transactions. There is more while the answer has
    /// a `continuation_key`: ask again with it and the same `query`. A page may
    /// be empty and still not be the last.
    pub async fn transactions(
        &self,
        account: &AccountUid,
        query: &TransactionQuery,
        continuation_key: Option<&str>,
    ) -> Result<TransactionPage, Error> {
        let (from, to) = (
            query.date_from.map(|day| day.to_string()),
            query.date_to.map(|day| day.to_string()),
        );
        let mut pairs = Vec::new();
        if let Some(from) = &from {
            pairs.push(("date_from", from.as_str()));
        }
        if let Some(to) = &to {
            pairs.push(("date_to", to));
        }
        if query.longest {
            pairs.push(("strategy", "longest"));
        }
        if let Some(key) = continuation_key {
            pairs.push(("continuation_key", key));
        }
        let path = format!("/accounts/{}/transactions", segment(account.secret()));
        self.get("GET /accounts/{uid}/transactions", &path, &pairs)
            .await
    }

    async fn get<T: DeserializeOwned>(
        &self,
        endpoint: &'static str,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        let path = match query {
            [] => path.to_owned(),
            query => format!("{path}?{}", https::encode_form(query)),
        };
        let body = self
            .send(endpoint, Method::GET, &path, Bytes::new())
            .await?;
        read(endpoint, &body)
    }

    async fn post<T: DeserializeOwned>(
        &self,
        endpoint: &'static str,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T, Error> {
        let body = serde_json::to_vec(body).expect("requests are plain JSON");
        let body = self.send(endpoint, Method::POST, path, body.into()).await?;
        read(endpoint, &body)
    }

    async fn send(
        &self,
        endpoint: &'static str,
        method: Method,
        path: &str,
        body: Bytes,
    ) -> Result<Bytes, Error> {
        let mut headers = HeaderMap::new();
        let token = self.application.token(Utc::now().timestamp());
        let mut bearer =
            HeaderValue::from_str(&format!("Bearer {token}")).expect("a token is base64 and dots");
        bearer.set_sensitive(true);
        headers.insert(header::AUTHORIZATION, bearer);
        if !body.is_empty() {
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
        }
        if let Some(psu) = &self.psu {
            if let Some(ip) = psu.ip_address
                && let Ok(value) = HeaderValue::from_str(&ip.to_string())
            {
                headers.insert("psu-ip-address", value);
            }
            if let Some(value) = psu
                .user_agent
                .as_deref()
                .and_then(|agent| HeaderValue::from_str(agent).ok())
            {
                headers.insert("psu-user-agent", value);
            }
        }
        let url = format!("{}{path}", self.base);
        let https::Answer { status, body, .. } = self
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
            .map_err(|error| Error {
                kind: match error {
                    https::CallError::Invalid(_) => ErrorKind::Refused,
                    https::CallError::Failed(_) => ErrorKind::Unavailable,
                },
                endpoint,
                status: None,
                reason: Some(error.to_string()),
            })?;
        if status.is_success() {
            return Ok(body);
        }
        let code = error_code(&body);
        Err(Error {
            kind: kind(status, code.as_deref()),
            endpoint,
            status: Some(status.as_u16()),
            reason: code,
        })
    }
}

/// Reads a successful answer. What serde says may quote the answer, so the error
/// only has the place.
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

/// One segment of a path: anything but letters, digits, `-` and `_` is escaped,
/// so an id can't lead to another address.
fn segment(id: &str) -> String {
    id.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_say_what_to_do() {
        use ErrorKind::*;
        for (status, code, expected) in [
            (429, None, RateLimited),
            (400, Some("ASPSP_RATE_LIMIT_EXCEEDED"), RateLimited),
            (401, Some("EXPIRED_SESSION"), SessionEnded),
            (400, Some("CLOSED_SESSION"), SessionEnded),
            (403, Some("REVOKED_SESSION"), SessionEnded),
            (404, Some("SESSION_DOES_NOT_EXIST"), SessionEnded),
            (401, None, Unauthorized),
            (403, Some("ACCESS_DENIED"), Unauthorized),
            (400, Some("ASPSP_ERROR"), Unavailable),
            (408, None, Unavailable),
            (500, None, Unavailable),
            (503, Some("ASPSP_TIMEOUT"), Unavailable),
            (422, Some("WRONG_TRANSACTIONS_PERIOD"), WrongPeriod),
            (422, Some("WRONG_REQUEST_PARAMETERS"), Refused),
            (404, None, Refused),
        ] {
            let status = StatusCode::from_u16(status).unwrap();
            assert_eq!(kind(status, code), expected, "{status} {code:?}");
        }
    }

    #[test]
    fn only_a_code_is_taken_from_an_error() {
        let code = |body: &str| error_code(body.as_bytes());
        assert_eq!(
            code(r#"{"message":"FI21 1234","error":"EXPIRED_SESSION"}"#).as_deref(),
            Some("EXPIRED_SESSION")
        );
        for body in [
            r#"{"error":"account FI21 1234"}"#,
            r#"{"message":"FI21 1234"}"#,
            "<html>",
            "",
        ] {
            assert_eq!(code(body), None, "{body}");
        }
    }

    #[test]
    fn an_id_stays_one_segment() {
        assert_eq!(segment("0f3c-a_1"), "0f3c-a_1");
        assert_eq!(segment("../a?b#c/é"), "%2E%2E%2Fa%3Fb%23c%2F%C3%A9");
    }

    #[test]
    fn a_key_that_is_not_one_says_so_without_it() {
        let wrong = "-----BEGIN PRIVATE KEY-----\naHVzaA==\n-----END PRIVATE KEY-----\n";
        for pem in ["", "hush", wrong] {
            let error = Application::new("app", pem).unwrap_err();
            assert!(
                !error.contains("hush") && !error.contains("aHVzaA"),
                "{error}"
            );
        }
    }
}
