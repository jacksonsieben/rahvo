//! Configuration, from the environment only (see `.env.example`).

use std::net::SocketAddr;

/// Where the API listens when `RAHVO_LISTEN` is not set.
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";

#[derive(Debug, Clone)]
pub struct Config {
    /// `DATABASE_URL`, required: `postgres://user:password@host:5432/database`.
    pub database_url: String,
    /// `RAHVO_LISTEN`: the address and port to listen on.
    pub listen: SocketAddr,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// Reads the configuration through `var`, so tests need not touch the process
    /// environment.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let database_url = var("DATABASE_URL")
            .filter(|url| !url.is_empty())
            .ok_or("DATABASE_URL is not set")?;
        let listen = var("RAHVO_LISTEN")
            .filter(|listen| !listen.is_empty())
            .unwrap_or_else(|| DEFAULT_LISTEN.to_owned());
        let listen: SocketAddr = listen
            .parse()
            .map_err(|_| format!("RAHVO_LISTEN is not an address and port: {listen}"))?;
        Ok(Self {
            database_url,
            listen,
        })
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

    #[test]
    fn database_url_is_required() {
        assert!(Config::from_vars(vars(&[])).is_err());
        assert!(Config::from_vars(vars(&[("DATABASE_URL", "")])).is_err());
    }

    #[test]
    fn listen_defaults_and_parses() {
        let config = Config::from_vars(vars(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(config.listen.to_string(), DEFAULT_LISTEN);

        let config = Config::from_vars(vars(&[
            ("DATABASE_URL", "postgres://x"),
            ("RAHVO_LISTEN", "127.0.0.1:9000"),
        ]))
        .unwrap();
        assert_eq!(config.listen.to_string(), "127.0.0.1:9000");

        let error = Config::from_vars(vars(&[
            ("DATABASE_URL", "postgres://x"),
            ("RAHVO_LISTEN", "nope"),
        ]))
        .unwrap_err();
        assert!(error.contains("RAHVO_LISTEN"), "{error}");
    }
}
