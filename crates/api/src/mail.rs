//! Sending email, over the SMTP server of whoever runs Rahvo (issue #98). Today
//! it brings the codes that confirm an account's email ([`crate::auth::confirm`]).
//!
//! Configured by `RAHVO_SMTP_*` ([`crate::config`]). Without it, Rahvo sends
//! nothing: sign-up stays closed and nobody is asked to confirm, besides those
//! who signed up before.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};
use rahvo_domain::email::Message;

use crate::auth::oauth::Secret;

/// How long one SMTP command may take before the send fails.
const TIMEOUT: Duration = Duration::from_secs(20);

/// How the connection to the SMTP server is protected
/// (`RAHVO_SMTP_SECURITY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    /// Plain first, then STARTTLS, which must succeed: port 587.
    StartTls,
    /// TLS from the start: port 465.
    Tls,
    /// None at all: only for a server on this machine (the preview's).
    None,
}

impl Security {
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "starttls" => Ok(Self::StartTls),
            "tls" => Ok(Self::Tls),
            "none" => Ok(Self::None),
            _ => Err(format!(
                "RAHVO_SMTP_SECURITY is `starttls`, `tls` or `none`, not `{value}`"
            )),
        }
    }

    /// The usual port for it.
    pub fn default_port(self) -> u16 {
        match self {
            Self::StartTls => 587,
            Self::Tls => 465,
            Self::None => 25,
        }
    }
}

/// The SMTP server and who the messages come from.
#[derive(Debug, Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub security: Security,
    /// The user name and password, when the server asks for them.
    pub login: Option<(String, Secret)>,
    /// `Rahvo <no-reply@<domain>>`: an address of a domain whose DNS lets this
    /// server send for it (SPF, DKIM, DMARC).
    pub from: Mailbox,
    /// Where answers go, if not to `from`.
    pub reply_to: Option<Mailbox>,
}

/// One message sent, as [`Mailer::memory`] keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub to: String,
    pub subject: String,
    pub text: String,
}

/// Sends email. Cheap to clone.
#[derive(Clone)]
pub struct Mailer(Arc<Inner>);

struct Inner {
    transport: Transport,
    from: Mailbox,
    reply_to: Option<Mailbox>,
}

enum Transport {
    Smtp {
        transport: AsyncSmtpTransport<Tokio1Executor>,
        server: String,
    },
    /// Keeps what it is given, for the tests.
    Memory(Mutex<Vec<Sent>>),
}

/// Why a message wasn't sent. Its text never has the password.
#[derive(Debug)]
pub struct SendError(String);

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Mailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0.transport {
            Transport::Smtp { server, .. } => write!(f, "Mailer(smtp {server})"),
            Transport::Memory(_) => f.write_str("Mailer(memory)"),
        }
    }
}

/// The email itself: from `from`, with a Reply-To only when one is set.
fn email(
    from: &Mailbox,
    reply_to: Option<&Mailbox>,
    to: &str,
    message: &Message,
) -> Result<lettre::Message, SendError> {
    let address: Mailbox = to
        .parse()
        .map_err(|error| SendError(format!("not an address: {error}")))?;
    let mut email = lettre::Message::builder()
        .from(from.clone())
        .to(address)
        .subject(&message.subject)
        .header(ContentType::TEXT_PLAIN);
    if let Some(reply_to) = reply_to {
        email = email.reply_to(reply_to.clone());
    }
    email
        .body(message.text.clone())
        .map_err(|error| SendError(error.to_string()))
}

impl Mailer {
    /// Sends through the SMTP server of `config`. Connects only to send.
    pub fn smtp(config: &SmtpConfig) -> Result<Self, String> {
        let tls = || {
            TlsParameters::new(config.host.clone())
                .map_err(|error| format!("RAHVO_SMTP_HOST: {error}"))
        };
        let tls = match config.security {
            Security::StartTls => Tls::Required(tls()?),
            Security::Tls => Tls::Wrapper(tls()?),
            Security::None => Tls::None,
        };
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host)
            .port(config.port)
            .tls(tls)
            .timeout(Some(TIMEOUT));
        if let Some((user, Secret(password))) = &config.login {
            builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
        }
        Ok(Self(Arc::new(Inner {
            transport: Transport::Smtp {
                transport: builder.build(),
                server: format!("{}:{}", config.host, config.port),
            },
            from: config.from.clone(),
            reply_to: config.reply_to.clone(),
        })))
    }

    /// Sends nothing and keeps every message, for [`Self::sent`]: the tests'.
    pub fn memory() -> Self {
        Self(Arc::new(Inner {
            transport: Transport::Memory(Mutex::default()),
            from: "Rahvo <no-reply@rahvo.test>"
                .parse()
                .expect("a valid address"),
            reply_to: None,
        }))
    }

    /// Like [`Self::memory`], with a Reply-To: the tests'.
    pub fn memory_with_contact(contact: &str) -> Self {
        let mut mailer = Self::memory();
        Arc::get_mut(&mut mailer.0)
            .expect("not shared yet")
            .reply_to = Some(contact.parse().expect("a valid address"));
        mailer
    }

    /// Where to write for help: the address replies go to, if there is one.
    pub fn contact(&self) -> Option<String> {
        self.0
            .reply_to
            .as_ref()
            .map(|mailbox| mailbox.email.to_string())
    }

    /// What [`Self::memory`] was given, oldest first; nothing for SMTP.
    pub fn sent(&self) -> Vec<Sent> {
        match &self.0.transport {
            Transport::Memory(sent) => sent.lock().unwrap_or_else(PoisonError::into_inner).clone(),
            Transport::Smtp { .. } => Vec::new(),
        }
    }

    /// Sends `message` as plain text to `to`.
    pub async fn send(&self, to: &str, message: &Message) -> Result<(), SendError> {
        let inner = &self.0;
        let email = email(&inner.from, inner.reply_to.as_ref(), to, message)?;
        match &inner.transport {
            Transport::Smtp { transport, .. } => transport
                .send(email)
                .await
                .map(|_| ())
                .map_err(|error| SendError(error.to_string())),
            Transport::Memory(sent) => {
                sent.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(Sent {
                        to: to.to_owned(),
                        subject: message.subject.clone(),
                        text: message.text.clone(),
                    });
                Ok(())
            }
        }
    }

    /// Whether the SMTP server answers and takes the login, for the log at
    /// start.
    pub async fn check(&self) -> Result<(), SendError> {
        match &self.0.transport {
            Transport::Smtp { transport, .. } => match transport.test_connection().await {
                Ok(true) => Ok(()),
                Ok(false) => Err(SendError("the server did not answer".to_owned())),
                Err(error) => Err(SendError(error.to_string())),
            },
            Transport::Memory(_) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(reply_to: Option<&str>) -> String {
        let from: Mailbox = "Rahvo <no-reply@rahvo.app>".parse().unwrap();
        let reply_to: Option<Mailbox> = reply_to.map(|address| address.parse().unwrap());
        let message = Message {
            subject: "Your Rahvo code: 123456".to_owned(),
            text: "123456".to_owned(),
        };
        let email = email(&from, reply_to.as_ref(), "mia@example.com", &message).unwrap();
        String::from_utf8(email.formatted()).unwrap()
    }

    #[test]
    fn the_email_comes_from_the_sender_and_has_a_reply_to_only_when_set() {
        let without = headers(None);
        assert!(
            without.contains("From: Rahvo <no-reply@rahvo.app>"),
            "{without}"
        );
        assert!(without.contains("To: mia@example.com"), "{without}");
        assert!(!without.contains("Reply-To"), "{without}");

        let with = headers(Some("Help <help@rahvo.app>"));
        assert!(with.contains("Reply-To: Help <help@rahvo.app>"), "{with}");
    }

    #[test]
    fn a_bad_address_is_an_error_not_a_panic() {
        let from: Mailbox = "Rahvo <no-reply@rahvo.app>".parse().unwrap();
        let message = Message {
            subject: String::new(),
            text: String::new(),
        };
        assert!(email(&from, None, "not an address", &message).is_err());
    }
}
