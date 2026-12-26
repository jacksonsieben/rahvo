//! The few HTTPS calls Rahvo makes itself: JSON from a sign-in provider, from
//! Enable Banking ([`crate::enable_banking`]) or from Trading 212
//! ([`crate::trading212`]).
//!
//! One connection per call, no redirects, a time limit and a size limit.
//! Certificates are checked against Mozilla's list of authorities. Plain HTTP
//! is refused, except to this machine itself (tests and the preview).
//!
//! The key exchange is hybrid, X25519MLKEM768, when the other side has it, so
//! traffic recorded today stays closed to a quantum computer (spec 02,
//! "Post-quantum protection").

use std::{fmt, sync::Arc, time::Duration};

use axum::{
    body::Bytes,
    http::{HeaderMap, Method, Request, StatusCode, Uri, header},
};
use http_body_util::{BodyExt, Full, Limited};
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use serde_json::Value;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{
        ClientConfig, RootCertStore,
        crypto::{
            CryptoProvider,
            aws_lc_rs::{self, kx_group},
        },
        pki_types::ServerName,
    },
};

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY: usize = 256 * 1024;
/// GitHub refuses a request without one.
const USER_AGENT: &str = "rahvo";

/// What went wrong, for the log: never a secret, a code or a token.
pub type Error = String;

#[derive(Clone)]
pub struct Client {
    tls: TlsConnector,
}

impl Default for Client {
    fn default() -> Self {
        let roots: RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
        let config = ClientConfig::builder_with_provider(Arc::new(crypto()))
            .with_safe_default_protocol_versions()
            .expect("aws-lc-rs supports the default TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        Self {
            tls: TlsConnector::from(Arc::new(config)),
        }
    }
}

/// The cryptography of a connection: the hybrid key exchange first, then the
/// classical ones for a server without it.
fn crypto() -> CryptoProvider {
    CryptoProvider {
        kx_groups: vec![
            kx_group::X25519MLKEM768,
            kx_group::X25519,
            kx_group::SECP256R1,
            kx_group::SECP384R1,
        ],
        ..aws_lc_rs::default_provider()
    }
}

/// One call, for [`Client::call`].
pub struct Call<'a> {
    pub method: Method,
    pub url: &'a str,
    /// `Host`, `User-Agent` and `Accept` are added.
    pub headers: HeaderMap,
    pub body: Bytes,
    pub timeout: Duration,
    pub max_body: usize,
}

/// Why [`Client::call`] got no answer. Never has the URL, which may carry
/// something secret: the caller says which call it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// The call itself is wrong: trying again won't help.
    Invalid(String),
    /// The other side was not reached, or did not answer in time.
    Failed(String),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(why) | Self::Failed(why) => f.write_str(why),
        }
    }
}

/// What the other side answered.
pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl Client {
    /// Makes one call and gives its answer, whatever the status is.
    pub async fn call(&self, call: Call<'_>) -> Result<Answer, CallError> {
        let target = Target::parse(call.url)
            .map_err(|_| CallError::Invalid("not an address Rahvo calls".to_owned()))?;
        let mut request = Request::builder()
            .method(call.method)
            .uri(target.path.as_str())
            .body(Full::new(call.body))
            .map_err(|error| CallError::Invalid(error.to_string()))?;
        let headers = request.headers_mut();
        *headers = call.headers;
        let host = target
            .authority
            .parse()
            .map_err(|_| CallError::Invalid("not a host".to_owned()))?;
        headers.insert(header::HOST, host);
        headers.insert(
            header::USER_AGENT,
            header::HeaderValue::from_static(USER_AGENT),
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/json"),
        );
        tokio::time::timeout(call.timeout, self.exchange(&target, request, call.max_body))
            .await
            .map_err(|_| CallError::Failed(format!("no answer in {} s", call.timeout.as_secs())))?
            .map_err(CallError::Failed)
    }

    /// `GET url`, with `Authorization: {authorization}` if any.
    pub async fn get(&self, url: &str, authorization: Option<&str>) -> Result<Value, Error> {
        self.send(Method::GET, url, authorization, None).await
    }

    /// `POST url` with a form.
    pub async fn post_form(
        &self,
        url: &str,
        authorization: Option<&str>,
        form: &[(&str, &str)],
    ) -> Result<Value, Error> {
        self.send(Method::POST, url, authorization, Some(encode_form(form)))
            .await
    }

    async fn send(
        &self,
        method: Method,
        url: &str,
        authorization: Option<&str>,
        form: Option<String>,
    ) -> Result<Value, Error> {
        check_url(url)?;
        let mut headers = HeaderMap::new();
        if let Some(authorization) = authorization {
            let value = authorization
                .parse()
                .map_err(|error| format!("{url}: {error}"))?;
            headers.insert(header::AUTHORIZATION, value);
        }
        if form.is_some() {
            headers.insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("application/x-www-form-urlencoded"),
            );
        }
        let Answer { status, body, .. } = self
            .call(Call {
                method,
                url,
                headers,
                body: Bytes::from(form.unwrap_or_default()),
                timeout: TIMEOUT,
                max_body: MAX_BODY,
            })
            .await
            .map_err(|error| format!("{url}: {error}"))?;
        let body: Option<Value> = serde_json::from_slice(&body).ok();
        if !status.is_success() {
            let code = body
                .as_ref()
                .and_then(|body| body["error"].as_str())
                .unwrap_or("no reason given");
            return Err(format!("{url} answered {status}: {code}"));
        }
        body.ok_or_else(|| format!("{url} did not answer JSON"))
    }

    async fn exchange(
        &self,
        target: &Target,
        request: Request<Full<Bytes>>,
        max_body: usize,
    ) -> Result<Answer, Error> {
        let stream = TcpStream::connect((target.host.as_str(), target.port))
            .await
            .map_err(|error| format!("cannot connect: {error}"))?;
        if !target.tls {
            return over(stream, request, max_body).await;
        }
        let name = ServerName::try_from(target.host.clone())
            .map_err(|error| format!("not a server name: {error}"))?;
        let stream = self
            .tls
            .connect(name, stream)
            .await
            .map_err(|error| format!("no TLS connection: {error}"))?;
        over(stream, request, max_body).await
    }
}

/// Sends one request over an open connection and reads the whole answer.
async fn over<S>(stream: S, request: Request<Full<Bytes>>, max_body: usize) -> Result<Answer, Error>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, connection) = http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|error| error.to_string())?;
    // It ends when `sender` and the body are dropped, or the server hangs up.
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            tracing::debug!(%error, "a provider's connection ended early");
        }
    });
    let response = sender
        .send_request(request)
        .await
        .map_err(|error| error.to_string())?;
    let (head, body) = response.into_parts();
    let body = Limited::new(body, max_body)
        .collect()
        .await
        .map_err(|error| error.to_string())?
        .to_bytes();
    Ok(Answer {
        status: head.status,
        headers: head.headers,
        body,
    })
}

/// Where a URL leads.
#[derive(Debug, PartialEq, Eq)]
struct Target {
    tls: bool,
    /// Without the brackets of an IPv6 address.
    host: String,
    port: u16,
    /// Host and port as written, for the `Host` header.
    authority: String,
    path: String,
}

impl Target {
    fn parse(url: &str) -> Result<Self, Error> {
        let uri: Uri = url.parse().map_err(|_| format!("not a URL: {url}"))?;
        let authority = uri.authority().ok_or_else(|| format!("not a URL: {url}"))?;
        if authority.as_str().contains('@') {
            return Err("a URL with a user name in it".to_owned());
        }
        let host = authority
            .host()
            .trim_start_matches('[')
            .trim_end_matches(']');
        let tls = match uri.scheme_str() {
            Some("https") => true,
            Some("http") if is_this_machine(host) => false,
            _ => return Err(format!("not an https:// URL: {url}")),
        };
        Ok(Self {
            tls,
            host: host.to_owned(),
            port: authority.port_u16().unwrap_or(if tls { 443 } else { 80 }),
            authority: authority.as_str().to_owned(),
            path: uri
                .path_and_query()
                .map_or_else(|| "/".to_owned(), |path| path.as_str().to_owned()),
        })
    }
}

pub(crate) fn is_this_machine(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

/// Whether [`Client`] calls this URL: HTTPS, or this machine itself.
pub fn check_url(url: &str) -> Result<(), Error> {
    Target::parse(url).map(|_| ())
}

/// `a=1&b=2`, escaped.
pub fn encode_form(pairs: &[(&str, &str)]) -> String {
    form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish()
}

#[cfg(test)]
mod tests {
    use tokio_rustls::rustls::NamedGroup;

    use super::*;

    #[test]
    fn a_url_leads_to_a_host_a_port_and_a_path() {
        let target = Target::parse("https://id.example.com/token?a=1").unwrap();
        assert!(target.tls);
        assert_eq!((target.host.as_str(), target.port), ("id.example.com", 443));
        assert_eq!(target.authority, "id.example.com");
        assert_eq!(target.path, "/token?a=1");

        let target = Target::parse("https://id.example.com:8443").unwrap();
        assert_eq!(target.port, 8443);
        assert_eq!(target.authority, "id.example.com:8443");
        assert_eq!(target.path, "/");

        let target = Target::parse("http://[::1]:9000/x").unwrap();
        assert_eq!((target.host.as_str(), target.port), ("::1", 9000));
    }

    #[test]
    fn plain_http_only_reaches_this_machine() {
        for url in ["http://127.0.0.1:8081", "http://localhost/x"] {
            assert!(check_url(url).is_ok(), "{url}");
        }
        for url in [
            "http://id.example.com",
            "http://127.0.0.1.example.com",
            "ftp://id.example.com",
            "https://user@id.example.com",
            "/token",
            "id.example.com",
            "",
        ] {
            assert!(check_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn forms_are_escaped() {
        assert_eq!(
            encode_form(&[("a", "x y&z"), ("b", "https://é")]),
            "a=x+y%26z&b=https%3A%2F%2F%C3%A9"
        );
    }

    #[test]
    fn the_hybrid_key_exchange_is_preferred() {
        let names: Vec<_> = crypto()
            .kx_groups
            .iter()
            .map(|group| group.name())
            .collect();
        assert_eq!(
            names[..2],
            [NamedGroup::X25519MLKEM768, NamedGroup::X25519],
            "{names:?}"
        );
    }

    /// Also builds the TLS configuration, which must not panic.
    #[tokio::test]
    async fn a_server_that_is_not_there_is_an_error() {
        let error = Client::default()
            .get("http://127.0.0.1:1/x", None)
            .await
            .unwrap_err();
        assert!(error.contains("cannot connect"), "{error}");
    }
}
