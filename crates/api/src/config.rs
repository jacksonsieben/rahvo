//! Configuration, from the environment (see `.env.example`).
//!
//! A secret `NAME` can also come from a file named by `NAME_FILE`, as Docker and
//! compose secrets provide them (`/run/secrets/...`). Setting both is an error, so
//! it is never unclear which one is used.

use std::{net::SocketAddr, path::PathBuf};

/// Where the API listens when `RAHVO_LISTEN` is not set.
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";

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
        Ok(Self {
            database_url,
            listen,
            web_dir,
            sign_up,
        })
    }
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
}
