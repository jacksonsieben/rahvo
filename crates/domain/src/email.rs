//! Confirming that an account's email belongs to whoever holds the account
//! (issue #98): who must confirm, the code they type, and the message that
//! brings it. The API does the randomness, the hashing, the clock and the
//! sending around these.

use chrono::{DateTime, TimeDelta, Utc};

/// Digits of a confirmation code.
pub const CODE_DIGITS: usize = 6;
/// How long a code works, in minutes.
pub const CODE_MINUTES: i64 = 30;
/// The least time between two codes sent for one account, in seconds.
pub const RESEND_SECONDS: i64 = 60;
/// Wrong tries a code takes; then it is spent and a new one is needed.
pub const CODE_TRIES: i32 = 5;

/// Whether an account must confirm its email before it uses Rahvo.
///
/// One without an email has nothing to confirm. One whose email is confirmed
/// is done. Otherwise every account must, when the server can send the code;
/// when it can't, only the ones that somebody signed up for themselves must,
/// since nobody vouched for their email: they wait for the server to send.
/// The ones whoever runs the server gave the email to keep working then, as
/// before email existed.
pub fn must_confirm(has_email: bool, confirmed: bool, email_given: bool, can_send: bool) -> bool {
    has_email && !confirmed && (can_send || !email_given)
}

/// A confirmation code from a random number: six digits, zeros included
/// (`004217`). The modulo's bias over a `u32` is under one in four thousand.
pub fn confirmation_code(random: u32) -> String {
    format!(
        "{:0width$}",
        random % 10u32.pow(CODE_DIGITS as u32),
        width = CODE_DIGITS
    )
}

/// A typed code as it is compared: its digits, so `123 456` and ` 123456 `
/// match `123456`.
pub fn canonical_code(typed: &str) -> String {
    typed.chars().filter(char::is_ascii_digit).collect()
}

/// When a code sent at `sent_at` stops working.
pub fn code_expires(sent_at: DateTime<Utc>) -> DateTime<Utc> {
    sent_at + TimeDelta::minutes(CODE_MINUTES)
}

/// How many whole seconds, rounded up, before another code may be sent after
/// one sent at `sent_at`; 0 now.
pub fn resend_wait(sent_at: DateTime<Utc>, now: DateTime<Utc>) -> u32 {
    let left = sent_at + TimeDelta::seconds(RESEND_SECONDS) - now;
    if left <= TimeDelta::zero() {
        return 0;
    }
    let seconds = left.num_seconds() + i64::from(left.subsec_nanos() > 0);
    u32::try_from(seconds).unwrap_or(u32::MAX)
}

/// The code waiting to be typed for an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending {
    pub expires_at: DateTime<Utc>,
    /// Wrong tries so far.
    pub tries: i32,
}

/// What a typed code gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// The email is confirmed.
    Right,
    /// Not this code; it takes `tries_left` more.
    Wrong { tries_left: i32 },
    /// No code works now: none was sent, it is too old, or it took its tries.
    /// A new one is needed.
    NoCode,
}

/// Checks a typed code against the one waiting. `matches` says whether the
/// typed one is it, compared by the caller (it holds only a hash).
pub fn check_code(pending: Option<Pending>, matches: bool, now: DateTime<Utc>) -> Checked {
    let Some(pending) = pending else {
        return Checked::NoCode;
    };
    if now >= pending.expires_at || pending.tries >= CODE_TRIES {
        Checked::NoCode
    } else if matches {
        Checked::Right
    } else {
        Checked::Wrong {
            tries_left: CODE_TRIES - pending.tries - 1,
        }
    }
}

/// The languages Rahvo writes email in: the app's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    PortugueseBrazil,
}

impl Language {
    /// The first language of an `Accept-Language` header that Rahvo writes in,
    /// any Portuguese as Brazil's; English when there is none.
    pub fn from_accept_language(header: &str) -> Self {
        let mut tags: Vec<(f32, &str)> = header
            .split(',')
            .filter_map(|part| {
                let mut pieces = part.split(';');
                let tag = pieces.next()?.trim();
                let weight = pieces
                    .find_map(|piece| piece.trim().strip_prefix("q="))
                    .map_or(Some(1.0), |q| q.trim().parse::<f32>().ok())?;
                (!tag.is_empty() && weight > 0.0).then_some((weight, tag))
            })
            .collect();
        // Stable: equal weights keep their order.
        tags.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, tag) in tags {
            let base = tag.split('-').next().unwrap_or_default();
            if base.eq_ignore_ascii_case("pt") {
                return Self::PortugueseBrazil;
            }
            if base.eq_ignore_ascii_case("en") {
                return Self::English;
            }
        }
        Self::English
    }
}

/// An email's subject and plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub subject: String,
    pub text: String,
}

/// The email that brings a confirmation code to `name`, saying where to write
/// when there is a `contact`.
pub fn confirmation_message(
    language: Language,
    name: &str,
    code: &str,
    contact: Option<&str>,
) -> Message {
    let name = name.split_whitespace().next().unwrap_or_default();
    let comma = if name.is_empty() { "" } else { " " };
    let help = |text: &str| {
        contact.map_or_else(String::new, |contact| {
            format!("{}\n\n", text.replace("{contact}", contact))
        })
    };
    match language {
        Language::English => Message {
            subject: format!("Your Rahvo code: {code}"),
            text: format!(
                "Hello{comma}{name},\n\
                 \n\
                 To confirm this email in Rahvo, type this code:\n\
                 \n\
                 {code}\n\
                 \n\
                 It works for {CODE_MINUTES} minutes. If you didn't ask for it, \
                 ignore this message: without the code, nobody uses this email in Rahvo.\n\
                 \n\
                 {help}\
                 Rahvo\n",
                help = help("Questions? Reply to this email, or write to {contact}."),
            ),
        },
        Language::PortugueseBrazil => Message {
            subject: format!("Seu código do Rahvo: {code}"),
            text: format!(
                "Olá{comma}{name},\n\
                 \n\
                 Para confirmar este e-mail no Rahvo, digite este código:\n\
                 \n\
                 {code}\n\
                 \n\
                 Ele vale por {CODE_MINUTES} minutos. Se não foi você que pediu, \
                 ignore esta mensagem: sem o código, ninguém usa este e-mail no Rahvo.\n\
                 \n\
                 {help}\
                 Rahvo\n",
                help = help("Dúvidas? Responda a este e-mail ou escreva para {contact}."),
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + seconds, 0).unwrap()
    }

    #[test]
    fn who_must_confirm() {
        // has_email, confirmed, email_given, can_send
        assert!(must_confirm(true, false, false, true));
        assert!(must_confirm(true, false, true, true));
        // Without sending, only those who signed up themselves wait.
        assert!(must_confirm(true, false, false, false));
        assert!(!must_confirm(true, false, true, false));
        // Confirmed, or nothing to confirm.
        for (given, send) in [(true, true), (false, false), (true, false), (false, true)] {
            assert!(!must_confirm(true, true, given, send));
            assert!(!must_confirm(false, false, given, send));
        }
    }

    #[test]
    fn a_code_has_six_digits_zeros_included() {
        assert_eq!(confirmation_code(4217), "004217");
        assert_eq!(confirmation_code(123_456), "123456");
        assert_eq!(confirmation_code(1_123_456), "123456");
        assert_eq!(confirmation_code(u32::MAX), "967295");
        assert_eq!(confirmation_code(0), "000000");
    }

    #[test]
    fn a_typed_code_keeps_its_digits() {
        assert_eq!(canonical_code(" 123 456\n"), "123456");
        assert_eq!(canonical_code("12-34-56"), "123456");
        assert_eq!(canonical_code("abc"), "");
    }

    #[test]
    fn another_code_waits_a_minute() {
        let sent = at(0);
        assert_eq!(resend_wait(sent, at(0)), 60);
        assert_eq!(resend_wait(sent, at(59)), 1);
        assert_eq!(resend_wait(sent, at(60)), 0);
        assert_eq!(resend_wait(sent, at(3600)), 0);
        let half = sent + TimeDelta::milliseconds(500);
        assert_eq!(resend_wait(sent, half), 60);
        assert_eq!(code_expires(sent), at(30 * 60));
    }

    #[test]
    fn a_code_works_until_it_is_old_or_out_of_tries() {
        let pending = Pending {
            expires_at: at(1800),
            tries: 0,
        };
        assert_eq!(check_code(Some(pending), true, at(10)), Checked::Right);
        assert_eq!(
            check_code(Some(pending), false, at(10)),
            Checked::Wrong { tries_left: 4 }
        );
        let last = Pending {
            tries: 4,
            ..pending
        };
        assert_eq!(
            check_code(Some(last), false, at(10)),
            Checked::Wrong { tries_left: 0 }
        );
        assert_eq!(check_code(Some(last), true, at(10)), Checked::Right);
        let spent = Pending {
            tries: 5,
            ..pending
        };
        assert_eq!(check_code(Some(spent), true, at(10)), Checked::NoCode);
        assert_eq!(check_code(Some(pending), true, at(1800)), Checked::NoCode);
        assert_eq!(check_code(None, true, at(10)), Checked::NoCode);
    }

    #[test]
    fn the_language_comes_from_the_header() {
        use Language::*;
        assert_eq!(Language::from_accept_language("pt-BR"), PortugueseBrazil);
        assert_eq!(
            Language::from_accept_language("pt-PT,en;q=0.5"),
            PortugueseBrazil
        );
        assert_eq!(Language::from_accept_language("en-GB,pt;q=0.8"), English);
        assert_eq!(
            Language::from_accept_language("fi,pt;q=0.4,en;q=0.3"),
            PortugueseBrazil
        );
        assert_eq!(
            Language::from_accept_language("en;q=0.2, pt-BR;q=0.9"),
            PortugueseBrazil
        );
        assert_eq!(Language::from_accept_language("pt;q=0, en"), English);
        assert_eq!(Language::from_accept_language("fi"), English);
        assert_eq!(Language::from_accept_language(""), English);
    }

    #[test]
    fn the_message_has_the_code_in_both_languages() {
        let message = confirmation_message(Language::English, "  Mia  Lund ", "004217", None);
        assert_eq!(message.subject, "Your Rahvo code: 004217");
        assert!(message.text.starts_with("Hello Mia,\n"), "{}", message.text);
        assert!(message.text.contains("\n004217\n"));
        assert!(message.text.contains("30 minutes"));
        assert!(!message.text.contains("Questions?"));
        assert!(
            message.text.ends_with("in Rahvo.\n\nRahvo\n"),
            "{}",
            message.text
        );

        let message = confirmation_message(Language::PortugueseBrazil, "Mia", "004217", None);
        assert_eq!(message.subject, "Seu código do Rahvo: 004217");
        assert!(message.text.starts_with("Olá Mia,\n"));
        assert!(message.text.contains("\n004217\n"));
        assert!(message.text.contains("30 minutos"));

        let message = confirmation_message(Language::English, "", "1", None);
        assert!(message.text.starts_with("Hello,\n"));
    }

    #[test]
    fn the_message_says_where_to_write_when_there_is_a_contact() {
        let contact = Some("support@rahvo.app");
        let message = confirmation_message(Language::English, "Mia", "004217", contact);
        assert!(
            message.text.ends_with(
                "in Rahvo.\n\nQuestions? Reply to this email, or write to \
                 support@rahvo.app.\n\nRahvo\n"
            ),
            "{}",
            message.text
        );
        let message = confirmation_message(Language::PortugueseBrazil, "Mia", "004217", contact);
        assert!(
            message
                .text
                .contains("Dúvidas? Responda a este e-mail ou escreva para support@rahvo.app.\n"),
            "{}",
            message.text
        );
    }
}
