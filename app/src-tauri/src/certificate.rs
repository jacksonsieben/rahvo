//! Whether a server's certificate is what keeps the app from reaching it.
//!
//! The webview's `fetch` fails the same way for a bad certificate and for no
//! answer at all. So when it fails, the app asks here: this does only the TLS
//! handshake, sends nothing, and changes nothing about what the webview accepts.

use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, Error};
use tauri::Url;

/// For each address of the host, and each read or write.
const TIMEOUT: Duration = Duration::from_secs(5);

/// `true` only when the server answers over TLS with a certificate this device
/// refuses; `false` for anything else (no answer, no TLS, a good certificate).
#[tauri::command]
pub async fn certificate_invalid(server: Url) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        client_config().is_ok_and(|config| refused(&server, config))
    })
    .await
    .unwrap_or(false)
}

/// Deprecated for its lack of post-quantum key exchange, which doesn't matter
/// here: no data goes over this connection.
#[allow(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Trusts what the system trusts, like the webview.
#[cfg(not(target_os = "android"))]
fn client_config() -> Result<ClientConfig, Error> {
    let verifier = rustls_platform_verifier::Verifier::new(provider())?;
    Ok(ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth())
}

#[cfg(target_os = "android")]
fn client_config() -> Result<ClientConfig, Error> {
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    Ok(ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

fn refused(server: &Url, config: ClientConfig) -> bool {
    if server.scheme() != "https" {
        return false;
    }
    match handshake(server, config) {
        Ok(()) => false,
        Err(error) => matches!(
            error.get_ref().and_then(|e| e.downcast_ref::<Error>()),
            Some(Error::InvalidCertificate(_))
        ),
    }
}

fn handshake(server: &Url, config: ClientConfig) -> io::Result<()> {
    let host = server.host_str().ok_or(io::ErrorKind::InvalidInput)?;
    // A URL writes an IPv6 address in brackets; the resolver and TLS don't.
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port = server.port_or_known_default().unwrap_or(443);
    let name = ServerName::try_from(host.to_owned()).map_err(io::Error::other)?;

    let mut stream = connect(host, port)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut tls = ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
    while tls.is_handshaking() {
        tls.complete_io(&mut stream)?;
    }
    Ok(())
}

fn connect(host: &str, port: u16) -> io::Result<TcpStream> {
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for address in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => last = error,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use rustls::{RootCertStore, ServerConfig, ServerConnection};

    fn url(scheme: &str, host: &str, port: u16) -> Url {
        Url::parse(&format!("{scheme}://{host}:{port}/rahvo")).unwrap()
    }

    /// A TLS server for one connection, with a new self-signed certificate.
    fn tls_server(name: &str) -> (u16, CertificateDer<'static>) {
        let made = rcgen::generate_simple_self_signed([name.to_owned()]).unwrap();
        let cert = made.cert.der().clone();
        let key = PrivateKeyDer::Pkcs8(made.signing_key.serialize_der().into());
        let config = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.clone()], key)
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut tls = ServerConnection::new(Arc::new(config)).unwrap();
            while tls.is_handshaking() && tls.complete_io(&mut stream).is_ok() {}
        });
        (port, cert)
    }

    /// Trusts this one certificate, as if its authority were installed.
    fn trusting(cert: CertificateDer<'static>) -> ClientConfig {
        let mut roots = RootCertStore::empty();
        roots.add(cert).unwrap();
        ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth()
    }

    #[test]
    fn a_self_signed_certificate_is_refused() {
        let (port, _) = tls_server("127.0.0.1");
        assert!(refused(
            &url("https", "127.0.0.1", port),
            client_config().unwrap()
        ));
    }

    #[test]
    fn a_certificate_for_another_name_is_refused() {
        let (port, cert) = tls_server("rahvo.example.com");
        assert!(refused(&url("https", "127.0.0.1", port), trusting(cert)));
    }

    #[test]
    fn a_trusted_certificate_is_not() {
        let (port, cert) = tls_server("127.0.0.1");
        assert!(!refused(&url("https", "127.0.0.1", port), trusting(cert)));
    }

    #[test]
    fn no_answer_is_not_a_certificate_problem() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert!(!refused(
            &url("https", "127.0.0.1", port),
            client_config().unwrap()
        ));
    }

    #[test]
    fn a_server_without_tls_is_not_a_certificate_problem() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
        });
        assert!(!refused(
            &url("https", "127.0.0.1", port),
            client_config().unwrap()
        ));
        assert!(!refused(
            &url("http", "127.0.0.1", port),
            client_config().unwrap()
        ));
    }
}
