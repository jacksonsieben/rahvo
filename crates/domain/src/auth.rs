//! The rules of accounts and signing in: what a valid email, name and password
//! are, the shape of the one-time setup code, and how long a sign-in waits after
//! failures. The API does the hashing, the randomness and the clock around them.

/// The fewest characters a password may have. A sentence is easier to remember
/// than symbols, so length is the only rule.
pub const PASSWORD_MIN_CHARS: usize = 12;
/// The most characters a password may have, so hashing stays cheap to refuse.
pub const PASSWORD_MAX_CHARS: usize = 1024;
/// The most characters of a name or an email.
pub const TEXT_MAX_CHARS: usize = 254;

/// The characters of a setup code: capitals and digits, without the ones that
/// read alike (0 O, 1 I L, 5 S, 2 Z, 8 B).
pub const SETUP_ALPHABET: &[u8] = b"ACDEFGHJKMNPQRTUVWXY34679";
/// Characters on each side of the dash in a setup code (`K7QM-4TPA`).
pub const SETUP_HALF: usize = 4;

/// Failures in a row that sign in freely; after them each try waits longer.
pub const FREE_FAILURES: u32 = 5;
/// The longest wait between two tries, in seconds (15 minutes).
pub const MAX_WAIT_SECONDS: u64 = 15 * 60;

/// Why an input is refused. Each has a stable code the app translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    EmailInvalid,
    NameMissing,
    NameTooLong,
    PasswordTooShort,
    PasswordTooLong,
}

impl Invalid {
    /// The error code the API answers, stable snake_case.
    pub fn code(self) -> &'static str {
        match self {
            Self::EmailInvalid => "email_invalid",
            Self::NameMissing => "name_missing",
            Self::NameTooLong => "name_too_long",
            Self::PasswordTooShort => "password_too_short",
            Self::PasswordTooLong => "password_too_long",
        }
    }

    /// A message for people, in English (the app shows its own, translated).
    pub fn message(self) -> String {
        match self {
            Self::EmailInvalid => "This is not an email address".to_owned(),
            Self::NameMissing => "Your name is missing".to_owned(),
            Self::NameTooLong => format!("A name has at most {TEXT_MAX_CHARS} characters"),
            Self::PasswordTooShort => {
                format!("A password has at least {PASSWORD_MIN_CHARS} characters")
            }
            Self::PasswordTooLong => {
                format!("A password has at most {PASSWORD_MAX_CHARS} characters")
            }
        }
    }
}

/// The email as it is stored and compared: trimmed and in lower case. It must
/// have one `@` with text on both sides and a dot in the domain; nothing is ever
/// sent to it, so this only catches typos.
pub fn normalize_email(email: &str) -> Result<String, Invalid> {
    let email = email.trim().to_lowercase();
    let Some((local, domain)) = email.split_once('@') else {
        return Err(Invalid::EmailInvalid);
    };
    let valid = !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !email.chars().any(char::is_whitespace)
        && email.chars().count() <= TEXT_MAX_CHARS;
    if valid {
        Ok(email)
    } else {
        Err(Invalid::EmailInvalid)
    }
}

/// The name as it is stored: trimmed, not empty.
pub fn normalize_name(name: &str) -> Result<String, Invalid> {
    let name = name.trim();
    if name.is_empty() {
        Err(Invalid::NameMissing)
    } else if name.chars().count() > TEXT_MAX_CHARS {
        Err(Invalid::NameTooLong)
    } else {
        Ok(name.to_owned())
    }
}

/// A new password is long enough and not absurdly long. It is used as typed:
/// spaces count.
pub fn check_new_password(password: &str) -> Result<(), Invalid> {
    let chars = password.chars().count();
    if chars < PASSWORD_MIN_CHARS {
        Err(Invalid::PasswordTooShort)
    } else if chars > PASSWORD_MAX_CHARS {
        Err(Invalid::PasswordTooLong)
    } else {
        Ok(())
    }
}

/// A setup code from random bytes (at least `2 * SETUP_HALF` of them):
/// `K7QM-4TPA`. Each byte picks one character; the small bias of the modulo does
/// not matter for a code that lives until the first account exists.
pub fn setup_code(random: &[u8]) -> String {
    assert!(random.len() >= 2 * SETUP_HALF, "a setup code needs 8 bytes");
    let pick = |byte: &u8| SETUP_ALPHABET[usize::from(*byte) % SETUP_ALPHABET.len()] as char;
    let first: String = random[..SETUP_HALF].iter().map(pick).collect();
    let second: String = random[SETUP_HALF..2 * SETUP_HALF]
        .iter()
        .map(pick)
        .collect();
    format!("{first}-{second}")
}

/// A typed setup code as it is compared: capitals, without spaces or dashes, so
/// `k7qm 4tpa` matches `K7QM-4TPA`.
pub fn canonical_setup_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// How long the next sign-in for an email must wait after `failures` wrong tries
/// in a row, in seconds: nothing for the first few, then doubling up to the most.
pub fn wait_after_failures(failures: u32) -> u64 {
    if failures < FREE_FAILURES {
        return 0;
    }
    let doublings = failures - FREE_FAILURES;
    1u64.checked_shl(doublings)
        .unwrap_or(u64::MAX)
        .min(MAX_WAIT_SECONDS)
}

/// Initials for an avatar: the first letter of the first and the last word of
/// the name, in capitals; one letter for a one-word name.
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().and_then(|word| word.chars().next());
    let last = words.last().and_then(|word| word.chars().next());
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_are_trimmed_and_lower_case() {
        assert_eq!(
            normalize_email("  Ana@Example.COM ").unwrap(),
            "ana@example.com"
        );
    }

    #[test]
    fn emails_need_an_at_and_a_domain_with_a_dot() {
        for bad in [
            "",
            "ana",
            "@example.com",
            "ana@",
            "ana@example",
            "ana@.com",
            "ana@example.",
            "a@b@example.com",
            "an a@example.com",
        ] {
            assert_eq!(normalize_email(bad), Err(Invalid::EmailInvalid), "{bad:?}");
        }
        let long = format!("{}@example.com", "a".repeat(TEXT_MAX_CHARS));
        assert_eq!(normalize_email(&long), Err(Invalid::EmailInvalid));
    }

    #[test]
    fn names_are_trimmed_and_required() {
        assert_eq!(normalize_name("  Ana Lima ").unwrap(), "Ana Lima");
        assert_eq!(normalize_name("   "), Err(Invalid::NameMissing));
        assert_eq!(
            normalize_name(&"x".repeat(TEXT_MAX_CHARS + 1)),
            Err(Invalid::NameTooLong)
        );
    }

    #[test]
    fn passwords_need_twelve_characters() {
        assert_eq!(
            check_new_password("short pass!"),
            Err(Invalid::PasswordTooShort)
        );
        assert_eq!(check_new_password("a long passphrase"), Ok(()));
        // Characters, not bytes: twelve accented letters are enough.
        assert_eq!(check_new_password(&"é".repeat(12)), Ok(()));
        assert_eq!(
            check_new_password(&"é".repeat(11)),
            Err(Invalid::PasswordTooShort)
        );
        assert_eq!(
            check_new_password(&"x".repeat(PASSWORD_MAX_CHARS + 1)),
            Err(Invalid::PasswordTooLong)
        );
    }

    #[test]
    fn every_invalid_input_has_a_code_and_a_message() {
        for invalid in [
            Invalid::EmailInvalid,
            Invalid::NameMissing,
            Invalid::NameTooLong,
            Invalid::PasswordTooShort,
            Invalid::PasswordTooLong,
        ] {
            assert!(
                invalid
                    .code()
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_')
            );
            assert!(!invalid.message().is_empty());
        }
    }

    #[test]
    fn setup_codes_are_two_groups_of_four_from_the_alphabet() {
        let code = setup_code(&[0, 1, 2, 3, 24, 25, 26, 255]);
        assert_eq!(code, "ACDE-9ACG");
        let code = setup_code(&[7; 8]);
        let (first, second) = code.split_once('-').unwrap();
        assert_eq!((first.len(), second.len()), (4, 4));
        assert!(
            code.bytes()
                .filter(|b| *b != b'-')
                .all(|b| SETUP_ALPHABET.contains(&b))
        );
    }

    #[test]
    fn the_alphabet_has_no_lookalikes() {
        for lookalike in b"0O1IL5S2Z8B" {
            assert!(
                !SETUP_ALPHABET.contains(lookalike),
                "{}",
                *lookalike as char
            );
        }
    }

    #[test]
    #[should_panic(expected = "8 bytes")]
    fn a_setup_code_needs_eight_bytes() {
        setup_code(&[1, 2, 3]);
    }

    #[test]
    fn typed_setup_codes_ignore_case_spaces_and_dashes() {
        assert_eq!(canonical_setup_code(" k7qm-4tpa "), "K7QM4TPA");
        assert_eq!(canonical_setup_code("K7QM 4TPA"), "K7QM4TPA");
    }

    #[test]
    fn the_wait_grows_after_five_failures_and_stops_at_fifteen_minutes() {
        assert_eq!(wait_after_failures(0), 0);
        assert_eq!(wait_after_failures(4), 0);
        assert_eq!(wait_after_failures(5), 1);
        assert_eq!(wait_after_failures(6), 2);
        assert_eq!(wait_after_failures(10), 32);
        assert_eq!(wait_after_failures(15), MAX_WAIT_SECONDS);
        assert_eq!(wait_after_failures(u32::MAX), MAX_WAIT_SECONDS);
    }

    #[test]
    fn initials_take_the_first_and_last_word() {
        assert_eq!(initials("Ana"), "A");
        assert_eq!(initials("ana maria lima"), "AL");
        assert_eq!(initials("  Élio  Sá "), "ÉS");
        assert_eq!(initials(""), "");
    }
}
