//! Configuration, from the environment (see `.env.example`).
//!
//! A secret `NAME` can also come from a file named by `NAME_FILE`, as Docker and
//! compose secrets provide them (`/run/secrets/...`). Setting both is an error, so
//! it is never unclear which one is used.

use std::{net::SocketAddr, path::PathBuf};

use crate::{
    auth::oauth::{Kind, ProviderConfig, Secret},
    enable_banking::Application,
    https,
    mail::{Security, SmtpConfig},
    vault::MasterKey,
};

/// Where the API listens when `RAHVO_LISTEN` is not set.
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";
/// What the OpenID Connect provider is called when `RAHVO_OIDC_NAME` is not set.
pub const DEFAULT_OIDC_NAME: &str = "OpenID Connect";
/// Whose banks the app lists first when `RAHVO_COUNTRY` is not set.
pub const DEFAULT_COUNTRY: &str = "PT";

/// `RAHVO_SIGN_UP`: whether people may create their own account
/// (`POST /api/sign-up`). Closed unless the server says otherwise: then only
/// the admin adds people.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SignUp {
    #[default]
    Closed,
    Open,
}

impl SignUp {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "closed" => Ok(Self::Closed),
            "open" => Ok(Self::Open),
            _ => Err(format!(
                "RAHVO_SIGN_UP is `open` or `closed`, not `{value}`"
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    /// `DATABASE_URL` or `DATABASE_URL_FILE`, required:
    /// `postgres://user:password@host:5432/database`.
    pub database_url: String,
    /// `RAHVO_LISTEN`: the address and port to listen on.
    pub listen: SocketAddr,
    /// `RAHVO_WEB_DIR`: the compiled app (`app/dist`) to serve, if any.
    pub web_dir: Option<PathBuf>,
    /// `RAHVO_SIGN_UP`: `closed` (the default) or `open`.
    pub sign_up: SignUp,
    /// The sign-in providers with a client id and secret: `RAHVO_GOOGLE_*`,
    /// `RAHVO_GITHUB_*` and `RAHVO_OIDC_*`, in this order.
    pub providers: Vec<ProviderConfig>,
    /// `RAHVO_PUBLIC_URL`: the address people open Rahvo at, for the providers.
    /// Without it, the address each request came to.
    pub public_url: Option<String>,
    /// `RAHVO_SECRET_KEY_FILE`: encrypts, through the data key, what opens each
    /// connection. On its own it is all that Trading 212 needs, whose keys come
    /// from each person; banks also need [`Self::open_banking`].
    pub master_key: Option<MasterKey>,
    /// `RAHVO_TRADING212_URL`: the address of a stand-in for Trading 212 (the
    /// preview's). Trading 212's own when not set.
    pub trading212_url: Option<String>,
    /// `RAHVO_EDENRED_ENABLED`: `true` lets people connect Edenred meal cards,
    /// through the Edenred app's unofficial API (spec 10). Off by default; it
    /// needs the master key too.
    pub edenred_enabled: bool,
    /// `RAHVO_EDENRED_URL`: the address of a stand-in for Edenred (the
    /// preview's). Edenred's own when not set.
    pub edenred_url: Option<String>,
    /// What connecting banks needs besides the master key:
    /// `RAHVO_ENABLEBANKING_APP_ID` and `RAHVO_ENABLEBANKING_KEY_FILE`. Without
    /// them no bank connects, and everything else works.
    pub open_banking: Option<OpenBankingConfig>,
    /// `RAHVO_COUNTRY`: the country whose banks the app lists first, two letters
    /// (`PT`). Each person can choose another.
    pub country: String,
    /// `RAHVO_SMTP_*`: the server that sends email, which confirming an
    /// account's email needs. Without it sign-up stays closed.
    pub smtp: Option<SmtpConfig>,
}

#[derive(Debug, Clone)]
pub struct OpenBankingConfig {
    /// This server's own application at Enable Banking.
    pub application: Application,
    /// `RAHVO_ENABLEBANKING_URL`: the API's address, for a stand-in of it (the
    /// preview's). Enable Banking's own when not set.
    pub url: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_sources(
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path).map_err(|error| error.to_string()),
        )
    }

    /// Reads the configuration through `var` (an environment variable) and `read`
    /// (a file's contents), so tests need not touch the process environment.
    pub fn from_sources(
        var: impl Fn(&str) -> Option<String>,
        read: impl Fn(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        let var = |name: &str| var(name).filter(|value| !value.is_empty());
        let database_url = secret(var, &read, "DATABASE_URL")?
            .ok_or("DATABASE_URL (or DATABASE_URL_FILE) is not set")?;
        let listen = var("RAHVO_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned());
        let listen: SocketAddr = listen
            .parse()
            .map_err(|_| format!("RAHVO_LISTEN is not an address and port: {listen}"))?;
        let web_dir = var("RAHVO_WEB_DIR").map(PathBuf::from);
        let sign_up = var("RAHVO_SIGN_UP")
            .map(|value| SignUp::parse(&value))
            .transpose()?
            .unwrap_or_default();
        let public_url = var("RAHVO_PUBLIC_URL");
        if let Some(url) = &public_url
            && !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return Err(format!(
                "RAHVO_PUBLIC_URL starts with https:// or http://: {url}"
            ));
        }
        let providers = providers(var, &read)?;
        let master_key = key_file(var, &read, "RAHVO_SECRET_KEY")?
            .map(|key| MasterKey::parse(&key))
            .transpose()
            .map_err(|error| format!("RAHVO_SECRET_KEY_FILE: {error}"))?;
        let trading212_url = var("RAHVO_TRADING212_URL");
        if let Some(url) = &trading212_url {
            https::check_url(url).map_err(|error| format!("RAHVO_TRADING212_URL: {error}"))?;
        }
        let edenred_enabled = var("RAHVO_EDENRED_ENABLED")
            .map(|value| flag("RAHVO_EDENRED_ENABLED", &value))
            .transpose()?
            .unwrap_or(false);
        let edenred_url = var("RAHVO_EDENRED_URL");
        if let Some(url) = &edenred_url {
            https::check_url(url).map_err(|error| format!("RAHVO_EDENRED_URL: {error}"))?;
        }
        let open_banking = open_banking(var, &read, master_key.is_some())?;
        let country = match var("RAHVO_COUNTRY") {
            Some(value) => rahvo_domain::bank::country(&value).ok_or_else(|| {
                format!("RAHVO_COUNTRY is a country's two letters, like PT: {value}")
            })?,
            None => DEFAULT_COUNTRY.to_owned(),
        };
        let smtp = smtp(var, &read)?;
        Ok(Self {
            database_url,
            listen,
            web_dir,
            sign_up,
            providers,
            public_url,
            master_key,
            trading212_url,
            edenred_enabled,
            edenred_url,
            open_banking,
            country,
            smtp,
        })
    }
}

/// A yes or no: `true` or `false`, `1` or `0`, `yes` or `no`.
fn flag(name: &str, value: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        _ => Err(format!("{name} is true or false: {value}")),
    }
}

/// The SMTP server, when `RAHVO_SMTP_HOST` names one: then `RAHVO_SMTP_FROM`
/// is needed too, and the user name and password come together.
fn smtp(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<Option<SmtpConfig>, String> {
    let login = match (
        var("RAHVO_SMTP_USERNAME"),
        secret(&var, &read, "RAHVO_SMTP_PASSWORD")?,
    ) {
        (Some(user), Some(password)) => Some((user, Secret(password))),
        (None, None) => None,
        _ => {
            return Err(
                "RAHVO_SMTP_USERNAME and RAHVO_SMTP_PASSWORD go together; set both".to_owned(),
            );
        }
    };
    let Some(host) = var("RAHVO_SMTP_HOST") else {
        let others = [
            "RAHVO_SMTP_PORT",
            "RAHVO_SMTP_SECURITY",
            "RAHVO_SMTP_FROM",
            "RAHVO_SMTP_REPLY_TO",
        ];
        if login.is_some() || others.iter().any(|name| var(name).is_some()) {
            return Err("the RAHVO_SMTP_* variables need RAHVO_SMTP_HOST".to_owned());
        }
        return Ok(None);
    };
    let port = var("RAHVO_SMTP_PORT")
        .map(|port| {
            port.parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or_else(|| format!("RAHVO_SMTP_PORT is a port number, not `{port}`"))
        })
        .transpose()?;
    let security = match var("RAHVO_SMTP_SECURITY") {
        Some(value) => Security::parse(&value)?,
        None if port == Some(465) => Security::Tls,
        None => Security::StartTls,
    };
    if security == Security::None && !https::is_this_machine(&host) {
        return Err(format!(
            "RAHVO_SMTP_SECURITY=none only goes to this machine, not to {host}: \
             the password and the codes would cross the network in the clear"
        ));
    }
    let mailbox = |name: &str| {
        var(name)
            .map(|value| {
                value
                    .parse()
                    .map_err(|_| format!("{name} is an address, like `Rahvo <no-reply@<domain>>`"))
            })
            .transpose()
    };
    let from = mailbox("RAHVO_SMTP_FROM")?.ok_or(
        "RAHVO_SMTP_FROM is needed with RAHVO_SMTP_HOST: who the email comes from, \
         like `Rahvo <no-reply@<domain>>`",
    )?;
    Ok(Some(SmtpConfig {
        port: port.unwrap_or(security.default_port()),
        host,
        security,
        login,
        from,
        reply_to: mailbox("RAHVO_SMTP_REPLY_TO")?,
    }))
}

/// A key that only comes from a file: an environment variable shows up in
/// `docker inspect`.
fn key_file(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Result<String, String>,
    name: &str,
) -> Result<Option<String>, String> {
    if var(name).is_some() {
        return Err(format!("{name} is only read from a file: use {name}_FILE"));
    }
    secret(var, read, name)
}

/// The credentials for connecting banks: all of them, or none. The master key
/// may also come alone.
fn open_banking(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Result<String, String>,
    master_key: bool,
) -> Result<Option<OpenBankingConfig>, String> {
    let url = var("RAHVO_ENABLEBANKING_URL");
    if let Some(url) = &url {
        https::check_url(url).map_err(|error| format!("RAHVO_ENABLEBANKING_URL: {error}"))?;
    }
    match (
        var("RAHVO_ENABLEBANKING_APP_ID"),
        key_file(&var, &read, "RAHVO_ENABLEBANKING_KEY")?,
    ) {
        (Some(id), Some(pem)) if master_key => Ok(Some(OpenBankingConfig {
            application: Application::new(id, &pem)
                .map_err(|error| format!("RAHVO_ENABLEBANKING_KEY_FILE: {error}"))?,
            url,
        })),
        (None, None) => Ok(None),
        _ => Err(
            "RAHVO_ENABLEBANKING_APP_ID, RAHVO_ENABLEBANKING_KEY_FILE and \
             RAHVO_SECRET_KEY_FILE go together; set all three"
                .to_owned(),
        ),
    }
}

/// The providers people may sign in with: each one that has a client id and
/// secret. One without the other is a mistake, not a provider turned off.
fn providers(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Result<String, String>,
) -> Result<Vec<ProviderConfig>, String> {
    let client = |prefix: &str| -> Result<Option<(String, Secret)>, String> {
        let (id, secret_name) = (
            format!("{prefix}_CLIENT_ID"),
            format!("{prefix}_CLIENT_SECRET"),
        );
        match (var(&id), secret(&var, &read, &secret_name)?) {
            (Some(id), Some(secret)) => Ok(Some((id, Secret(secret)))),
            (None, None) => Ok(None),
            _ => Err(format!("{id} and {secret_name} go together; set both")),
        }
    };
    let provider = |id, name: &str, kind, (client_id, client_secret)| ProviderConfig {
        id,
        name: name.to_owned(),
        client_id,
        client_secret,
        kind,
    };

    let mut providers = Vec::new();
    if let Some(client) = client("RAHVO_GOOGLE")? {
        providers.push(provider("google", "Google", Kind::google(), client));
    }
    if let Some(client) = client("RAHVO_GITHUB")? {
        providers.push(provider("github", "GitHub", Kind::github(), client));
    }
    match (var("RAHVO_OIDC_ISSUER"), client("RAHVO_OIDC")?) {
        (Some(issuer), Some(client)) => {
            https::check_url(&issuer).map_err(|error| format!("RAHVO_OIDC_ISSUER: {error}"))?;
            let name = var("RAHVO_OIDC_NAME").unwrap_or_else(|| DEFAULT_OIDC_NAME.to_owned());
            providers.push(provider("oidc", &name, Kind::Oidc { issuer }, client));
        }
        (None, None) => {}
        _ => {
            return Err(
                "RAHVO_OIDC_ISSUER, RAHVO_OIDC_CLIENT_ID and RAHVO_OIDC_CLIENT_SECRET \
                 go together; set all three"
                    .to_owned(),
            );
        }
    }
    Ok(providers)
}

/// The secret `name`, from the file named by `{name}_FILE` or else from `name`
/// itself. A trailing line break in the file is dropped. Errors never contain the
/// secret.
fn secret(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Result<String, String>,
    name: &str,
) -> Result<Option<String>, String> {
    let file_var = format!("{name}_FILE");
    match (var(&file_var), var(name)) {
        (Some(_), Some(_)) => Err(format!("{name} and {file_var} are both set; use one")),
        (Some(path), None) => {
            let value =
                read(&path).map_err(|error| format!("cannot read {file_var} ({path}): {error}"))?;
            let value = value.trim_end_matches(['\n', '\r']);
            if value.is_empty() {
                return Err(format!("{file_var} names an empty file: {path}"));
            }
            Ok(Some(value.to_owned()))
        }
        (None, value) => Ok(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    /// A file system with one file, `/run/secrets/db`.
    fn files(contents: &str) -> impl Fn(&str) -> Result<String, String> + '_ {
        move |path| match path {
            "/run/secrets/db" => Ok(contents.to_owned()),
            _ => Err("No such file or directory".to_owned()),
        }
    }

    fn config(pairs: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_sources(vars(pairs), files("postgres://from-file\n"))
    }

    #[test]
    fn database_url_is_required() {
        assert!(config(&[]).is_err());
        assert!(config(&[("DATABASE_URL", "")]).is_err());
        assert!(config(&[("DATABASE_URL_FILE", "")]).is_err());
    }

    #[test]
    fn database_url_from_the_environment() {
        let config = config(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(config.database_url, "postgres://x");
    }

    #[test]
    fn database_url_from_a_file_without_its_line_break() {
        let config = config(&[("DATABASE_URL_FILE", "/run/secrets/db")]).unwrap();
        assert_eq!(config.database_url, "postgres://from-file");
    }

    #[test]
    fn database_url_file_must_exist_and_not_be_empty() {
        let error = config(&[("DATABASE_URL_FILE", "/run/secrets/nope")]).unwrap_err();
        assert!(error.contains("DATABASE_URL_FILE"), "{error}");

        let error = Config::from_sources(
            vars(&[("DATABASE_URL_FILE", "/run/secrets/db")]),
            files("\n"),
        )
        .unwrap_err();
        assert!(error.contains("empty"), "{error}");
    }

    #[test]
    fn database_url_and_its_file_are_exclusive() {
        let error = config(&[
            ("DATABASE_URL", "postgres://secret"),
            ("DATABASE_URL_FILE", "/run/secrets/db"),
        ])
        .unwrap_err();
        assert!(error.contains("both"), "{error}");
        assert!(!error.contains("secret"), "{error}");
    }

    #[test]
    fn database_url_file_from_disk() {
        let path = std::env::temp_dir().join(format!("rahvo-config-{}", std::process::id()));
        std::fs::write(&path, "postgres://on-disk\r\n").unwrap();
        let path_str = path.to_str().unwrap().to_owned();
        let result = Config::from_sources(
            |name| (name == "DATABASE_URL_FILE").then(|| path_str.clone()),
            |path| std::fs::read_to_string(path).map_err(|error| error.to_string()),
        );
        std::fs::remove_file(&path).unwrap();
        assert_eq!(result.unwrap().database_url, "postgres://on-disk");
    }

    #[test]
    fn listen_defaults_and_parses() {
        let parsed = config(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(parsed.listen.to_string(), DEFAULT_LISTEN);

        let parsed = config(&[
            ("DATABASE_URL", "postgres://x"),
            ("RAHVO_LISTEN", "127.0.0.1:9000"),
        ])
        .unwrap();
        assert_eq!(parsed.listen.to_string(), "127.0.0.1:9000");

        let error =
            config(&[("DATABASE_URL", "postgres://x"), ("RAHVO_LISTEN", "nope")]).unwrap_err();
        assert!(error.contains("RAHVO_LISTEN"), "{error}");
    }

    #[test]
    fn web_dir_is_optional() {
        let parsed = config(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(parsed.web_dir, None);

        let parsed = config(&[
            ("DATABASE_URL", "postgres://x"),
            ("RAHVO_WEB_DIR", "/usr/share/rahvo/web"),
        ])
        .unwrap();
        assert_eq!(parsed.web_dir, Some(PathBuf::from("/usr/share/rahvo/web")));
    }

    #[test]
    fn sign_up_is_closed_unless_opened() {
        let parsed = config(&[("DATABASE_URL", "postgres://x")]).unwrap();
        assert_eq!(parsed.sign_up, SignUp::Closed);

        for (value, expected) in [("open", SignUp::Open), ("closed", SignUp::Closed)] {
            let parsed = config(&[("DATABASE_URL", "postgres://x"), ("RAHVO_SIGN_UP", value)]);
            assert_eq!(parsed.unwrap().sign_up, expected);
        }

        let error =
            config(&[("DATABASE_URL", "postgres://x"), ("RAHVO_SIGN_UP", "yes")]).unwrap_err();
        assert!(error.contains("RAHVO_SIGN_UP"), "{error}");
    }

    /// `config` with a database and these variables.
    fn with(pairs: &[(&str, &str)]) -> Result<Config, String> {
        config(&[&[("DATABASE_URL", "postgres://x")][..], pairs].concat())
    }

    #[test]
    fn smtp_is_off_without_a_host() {
        assert!(with(&[]).unwrap().smtp.is_none());
        for name in ["RAHVO_SMTP_FROM", "RAHVO_SMTP_PORT", "RAHVO_SMTP_SECURITY"] {
            let error = with(&[(name, "x")]).unwrap_err();
            assert!(error.contains("RAHVO_SMTP_HOST"), "{error}");
        }
    }

    #[test]
    fn smtp_needs_a_sender_and_defaults_to_starttls_on_587() {
        let error = with(&[("RAHVO_SMTP_HOST", "smtp.example.com")]).unwrap_err();
        assert!(error.contains("RAHVO_SMTP_FROM"), "{error}");

        let smtp = with(&[
            ("RAHVO_SMTP_HOST", "smtp.example.com"),
            ("RAHVO_SMTP_FROM", "Rahvo <no-reply@rahvo.app>"),
        ])
        .unwrap()
        .smtp
        .unwrap();
        assert_eq!(smtp.host, "smtp.example.com");
        assert_eq!((smtp.port, smtp.security), (587, Security::StartTls));
        assert_eq!(smtp.from.to_string(), "Rahvo <no-reply@rahvo.app>");
        assert!(smtp.login.is_none() && smtp.reply_to.is_none());

        let error = with(&[
            ("RAHVO_SMTP_HOST", "smtp.example.com"),
            ("RAHVO_SMTP_FROM", "not an address"),
        ])
        .unwrap_err();
        assert!(error.contains("RAHVO_SMTP_FROM"), "{error}");
    }

    #[test]
    fn smtp_port_465_means_tls() {
        let base = [
            ("RAHVO_SMTP_HOST", "smtp.example.com"),
            ("RAHVO_SMTP_FROM", "no-reply@rahvo.app"),
        ];
        let smtp = |extra: &[(&str, &str)]| with(&[&base[..], extra].concat());
        let tls = smtp(&[("RAHVO_SMTP_PORT", "465")]).unwrap().smtp.unwrap();
        assert_eq!((tls.port, tls.security), (465, Security::Tls));
        let tls = smtp(&[("RAHVO_SMTP_SECURITY", "tls")])
            .unwrap()
            .smtp
            .unwrap();
        assert_eq!((tls.port, tls.security), (465, Security::Tls));
        let other = smtp(&[("RAHVO_SMTP_PORT", "2587")]).unwrap().smtp.unwrap();
        assert_eq!((other.port, other.security), (2587, Security::StartTls));
        for bad in [
            ("RAHVO_SMTP_PORT", "0"),
            ("RAHVO_SMTP_PORT", "smtp"),
            ("RAHVO_SMTP_SECURITY", "ssl"),
        ] {
            assert!(smtp(&[bad]).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn smtp_in_the_clear_only_to_this_machine() {
        let error = with(&[
            ("RAHVO_SMTP_HOST", "smtp.example.com"),
            ("RAHVO_SMTP_FROM", "no-reply@rahvo.app"),
            ("RAHVO_SMTP_SECURITY", "none"),
        ])
        .unwrap_err();
        assert!(error.contains("none"), "{error}");

        let smtp = with(&[
            ("RAHVO_SMTP_HOST", "127.0.0.1"),
            ("RAHVO_SMTP_PORT", "2525"),
            ("RAHVO_SMTP_FROM", "no-reply@rahvo.app"),
            ("RAHVO_SMTP_SECURITY", "none"),
        ])
        .unwrap()
        .smtp
        .unwrap();
        assert_eq!((smtp.port, smtp.security), (2525, Security::None));
    }

    #[test]
    fn smtp_login_comes_whole_and_the_password_from_a_file() {
        let base = [
            ("DATABASE_URL", "postgres://x"),
            ("RAHVO_SMTP_HOST", "smtp.example.com"),
            ("RAHVO_SMTP_FROM", "no-reply@rahvo.app"),
            ("RAHVO_SMTP_REPLY_TO", "Help <help@rahvo.app>"),
        ];
        let read = |extra: &[(&str, &str)]| {
            Config::from_sources(vars(&[&base[..], extra].concat()), files("hunter2\n"))
        };
        let error = read(&[("RAHVO_SMTP_USERNAME", "rahvo")]).unwrap_err();
        assert!(error.contains("go together"), "{error}");

        let smtp = read(&[
            ("RAHVO_SMTP_USERNAME", "rahvo"),
            ("RAHVO_SMTP_PASSWORD_FILE", "/run/secrets/db"),
        ])
        .unwrap()
        .smtp
        .unwrap();
        let (user, password) = smtp.login.as_ref().unwrap();
        assert_eq!((user.as_str(), password.0.as_str()), ("rahvo", "hunter2"));
        assert_eq!(smtp.reply_to.unwrap().to_string(), "Help <help@rahvo.app>");
        assert!(!format!("{:?}", smtp.login).contains("hunter2"));

        let error = read(&[
            ("RAHVO_SMTP_USERNAME", "rahvo"),
            ("RAHVO_SMTP_PASSWORD", "hunter2"),
            ("RAHVO_SMTP_PASSWORD_FILE", "/run/secrets/db"),
        ])
        .unwrap_err();
        assert!(!error.contains("hunter2"), "{error}");
    }

    #[test]
    fn the_country_is_two_letters_portugal_by_default() {
        assert_eq!(with(&[]).unwrap().country, "PT");
        assert_eq!(with(&[("RAHVO_COUNTRY", "fi")]).unwrap().country, "FI");
        let error = with(&[("RAHVO_COUNTRY", "Finland")]).unwrap_err();
        assert!(error.contains("RAHVO_COUNTRY"), "{error}");
    }

    #[test]
    fn there_is_no_provider_unless_configured() {
        let parsed = with(&[]).unwrap();
        assert!(parsed.providers.is_empty());
        assert_eq!(parsed.public_url, None);
    }

    #[test]
    fn providers_come_with_their_client_id_and_secret() {
        let parsed = with(&[
            ("RAHVO_OIDC_ISSUER", "https://id.example.com"),
            ("RAHVO_OIDC_CLIENT_ID", "rahvo"),
            ("RAHVO_OIDC_CLIENT_SECRET", "hush-1"),
            ("RAHVO_OIDC_NAME", "Home"),
            ("RAHVO_GITHUB_CLIENT_ID", "gh"),
            ("RAHVO_GITHUB_CLIENT_SECRET_FILE", "/run/secrets/db"),
            ("RAHVO_GOOGLE_CLIENT_ID", "goo"),
            ("RAHVO_GOOGLE_CLIENT_SECRET", "hush-2"),
        ])
        .unwrap();
        let found: Vec<_> = parsed
            .providers
            .iter()
            .map(|provider| (provider.id, provider.name.as_str()))
            .collect();
        assert_eq!(
            found,
            [("google", "Google"), ("github", "GitHub"), ("oidc", "Home")]
        );
        assert_eq!(parsed.providers[1].client_secret.0, "postgres://from-file");
        assert!(!format!("{parsed:?}").contains("hush"));
    }

    #[test]
    fn half_a_provider_is_an_error() {
        for pairs in [
            &[("RAHVO_GOOGLE_CLIENT_ID", "goo")][..],
            &[("RAHVO_GITHUB_CLIENT_SECRET", "hush")],
            &[("RAHVO_OIDC_ISSUER", "https://id.example.com")],
            &[
                ("RAHVO_OIDC_CLIENT_ID", "rahvo"),
                ("RAHVO_OIDC_CLIENT_SECRET", "hush"),
            ],
        ] {
            let error = with(pairs).unwrap_err();
            assert!(error.contains("go together"), "{error}");
            assert!(!error.contains("hush"), "{error}");
        }
    }

    #[test]
    fn addresses_must_be_urls() {
        let error = with(&[
            ("RAHVO_OIDC_ISSUER", "http://id.example.com"),
            ("RAHVO_OIDC_CLIENT_ID", "rahvo"),
            ("RAHVO_OIDC_CLIENT_SECRET", "hush"),
        ])
        .unwrap_err();
        assert!(error.contains("RAHVO_OIDC_ISSUER"), "{error}");

        assert!(with(&[("RAHVO_PUBLIC_URL", "https://rahvo.example.com")]).is_ok());
        let error = with(&[("RAHVO_PUBLIC_URL", "rahvo.example.com")]).unwrap_err();
        assert!(error.contains("RAHVO_PUBLIC_URL"), "{error}");
    }

    /// `config` with a database, these variables and these files.
    fn with_files(pairs: &[(&str, &str)], files: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_sources(
            vars(&[&[("DATABASE_URL", "postgres://x")][..], pairs].concat()),
            |path| vars(files)(path).ok_or_else(|| "No such file or directory".to_owned()),
        )
    }

    const OPEN_BANKING: [(&str, &str); 3] = [
        ("RAHVO_ENABLEBANKING_APP_ID", "app-1"),
        ("RAHVO_ENABLEBANKING_KEY_FILE", "/run/secrets/app.pem"),
        ("RAHVO_SECRET_KEY_FILE", "/run/secrets/master"),
    ];

    /// A private key, made now: none is ever written down here.
    fn pem() -> String {
        use aws_lc_rs::{
            encoding::{AsDer, Pkcs8V1Der},
            rsa::{KeyPair, KeySize},
        };
        use base64::{Engine, engine::general_purpose::STANDARD};
        let key = KeyPair::generate(KeySize::Rsa2048).unwrap();
        let der: Pkcs8V1Der<'_> = key.as_der().unwrap();
        let text = STANDARD.encode(der.as_ref());
        format!("-----BEGIN PRIVATE KEY-----\n{text}\n-----END PRIVATE KEY-----\n")
    }

    fn master() -> String {
        use base64::{Engine, engine::general_purpose::STANDARD};
        format!("{}\n", STANDARD.encode([7; 32]))
    }

    #[test]
    fn there_is_no_open_banking_unless_configured() {
        assert!(with(&[]).unwrap().open_banking.is_none());
        let empty = OPEN_BANKING.map(|(name, _)| (name, ""));
        assert!(with(&empty).unwrap().open_banking.is_none());
    }

    #[test]
    fn open_banking_comes_with_its_keys_from_files() {
        let (pem, master) = (pem(), master());
        let files = [
            ("/run/secrets/app.pem", pem.as_str()),
            ("/run/secrets/master", &master),
        ];
        let config = with_files(&OPEN_BANKING, &files).unwrap();
        assert!(config.open_banking.is_some() && config.master_key.is_some());
        let shown = format!("{config:?}");
        assert!(shown.contains("app-1"), "{shown}");
        assert!(!shown.contains(master.trim()), "{shown}");
        assert!(!shown.contains(&pem[40..80]), "{shown}");

        // Each key in the other's place.
        let swapped = [
            ("/run/secrets/app.pem", master.as_str()),
            ("/run/secrets/master", &master),
        ];
        let error = with_files(&OPEN_BANKING, &swapped).unwrap_err();
        assert!(error.contains("RAHVO_ENABLEBANKING_KEY_FILE"), "{error}");
        assert!(!error.contains(master.trim()), "{error}");
        let swapped = [
            ("/run/secrets/app.pem", pem.as_str()),
            ("/run/secrets/master", &pem),
        ];
        let error = with_files(&OPEN_BANKING, &swapped).unwrap_err();
        assert!(error.contains("RAHVO_SECRET_KEY_FILE"), "{error}");
        assert!(!error.contains(&pem[40..80]), "{error}");
    }

    #[test]
    fn half_of_open_banking_is_an_error() {
        let (pem, master) = (pem(), master());
        let files = [
            ("/run/secrets/app.pem", pem.as_str()),
            ("/run/secrets/master", &master),
        ];
        let [id, key, master] = OPEN_BANKING;
        for pairs in [&[key, master][..], &[id, master], &[id, key], &[id], &[key]] {
            let error = with_files(pairs, &files).unwrap_err();
            assert!(error.contains("go together"), "{error}");
        }
    }

    #[test]
    fn the_master_key_alone_is_enough_for_trading_212() {
        let master = master();
        let files = [("/run/secrets/master", master.as_str())];
        let config = with_files(&OPEN_BANKING[2..], &files).unwrap();
        assert!(config.master_key.is_some() && config.open_banking.is_none());
        assert!(!format!("{config:?}").contains(master.trim()));

        assert!(with(&[("RAHVO_TRADING212_URL", "http://127.0.0.1:8083")]).is_ok());
        let error = with(&[("RAHVO_TRADING212_URL", "http://t212.example.com")]).unwrap_err();
        assert!(error.contains("RAHVO_TRADING212_URL"), "{error}");
    }

    #[test]
    fn edenred_is_off_unless_turned_on() {
        let config = with(&[]).unwrap();
        assert!(!config.edenred_enabled && config.edenred_url.is_none());
        for (value, on) in [("true", true), ("1", true), ("false", false), ("no", false)] {
            let config = with(&[("RAHVO_EDENRED_ENABLED", value)]).unwrap();
            assert_eq!(config.edenred_enabled, on, "{value}");
        }
        let error = with(&[("RAHVO_EDENRED_ENABLED", "maybe")]).unwrap_err();
        assert!(error.contains("RAHVO_EDENRED_ENABLED"), "{error}");

        assert!(with(&[("RAHVO_EDENRED_URL", "http://127.0.0.1:8084")]).is_ok());
        let error = with(&[("RAHVO_EDENRED_URL", "http://edenred.example.com")]).unwrap_err();
        assert!(error.contains("RAHVO_EDENRED_URL"), "{error}");
    }

    #[test]
    fn keys_do_not_come_from_the_environment() {
        for name in ["RAHVO_ENABLEBANKING_KEY", "RAHVO_SECRET_KEY"] {
            let error = with(&[(name, "hush")]).unwrap_err();
            assert!(error.contains(&format!("{name}_FILE")), "{error}");
            assert!(!error.contains("hush"), "{error}");
        }
    }
}
