//! The few HTTPS calls Rahvo makes itself: JSON from a sign-in provider.
//!
//! One connection per call, no redirects, a time limit and a size limit.
//! Certificates are checked against Mozilla's list of authorities. Plain HTTP
//! is refused, except to this machine itself (tests and the preview).

use std::{sync::Arc, time::Duration};

use axum::{
    body::Bytes,
    http::{Method, Request, StatusCode, Uri, header},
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
    rustls::{ClientConfig, RootCertStore, crypto::ring, pki_types::ServerName},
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
        // Deprecated only for having no post-quantum key exchange. sqlx brings
        // ring already; aws-lc-rs, which has it, would add a C library to the build.
        #[allow(deprecated)]
        let provider = ring::default_provider();
        let config = ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .expect("ring supports the default TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        Self {
            tls: TlsConnector::from(Arc::new(config)),
        }
    }
}

impl Client {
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
        let target = Target::parse(url)?;
        let mut request = Request::builder()
            .method(method)
            .uri(target.path.as_str())
            .header(header::HOST, target.authority.as_str())
            .header(header::USER_AGENT, USER_AGENT)
            .header(header::ACCEPT, "application/json");
        if let Some(authorization) = authorization {
            request = request.header(header::AUTHORIZATION, authorization);
        }
        if form.is_some() {
            request = request.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        }
        let request = request
            .body(Full::new(Bytes::from(form.unwrap_or_default())))
            .map_err(|error| format!("{url}: {error}"))?;

        let (status, body) = tokio::time::timeout(TIMEOUT, self.exchange(&target, request))
            .await
            .map_err(|_| format!("{url}: no answer in {} s", TIMEOUT.as_secs()))?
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
    ) -> Result<(StatusCode, Bytes), Error> {
        let stream = TcpStream::connect((target.host.as_str(), target.port))
            .await
            .map_err(|error| format!("cannot connect: {error}"))?;
        if !target.tls {
            return over(stream, request).await;
        }
        let name = ServerName::try_from(target.host.clone())
            .map_err(|error| format!("not a server name: {error}"))?;
        let stream = self
            .tls
            .connect(name, stream)
            .await
            .map_err(|error| format!("no TLS connection: {error}"))?;
        over(stream, request).await
    }
}

/// Sends one request over an open connection and reads the whole answer.
async fn over<S>(stream: S, request: Request<Full<Bytes>>) -> Result<(StatusCode, Bytes), Error>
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
    let status = response.status();
    let body = Limited::new(response.into_body(), MAX_BODY)
        .collect()
        .await
        .map_err(|error| error.to_string())?
        .to_bytes();
    Ok((status, body))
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

fn is_this_machine(host: &str) -> bool {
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
