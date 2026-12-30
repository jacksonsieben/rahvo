//! Edenred meal cards ([spec 10](../../../docs/spec/10-edenred.md)): what the
//! setup shows and keeps of an e-mail and a card. The API makes the calls to
//! Edenred and does the hashing around these.

/// How long a setup session lasts from step 1, in minutes.
pub const SETUP_MINUTES: i64 = 10;

/// Edenred's `productType` of a meal card, the only kind Rahvo supports.
pub const MEAL_PRODUCT: &str = "RESTAURANT";

/// What a masked part keeps hidden.
const HIDDEN: &str = "•••";

/// The e-mail as step 1 shows where the code went: the first character of
/// the name and of the domain, then the last part of the domain
/// (`alex.doe@example.pt` → `a•••@e•••.pt`). Something that isn't an e-mail
/// is hidden whole.
pub fn mask_email(email: &str) -> String {
    let email = email.trim();
    let Some((name, domain)) = email.rsplit_once('@') else {
        return HIDDEN.to_owned();
    };
    let first = |part: &str| part.chars().next().map(String::from).unwrap_or_default();
    match domain.rsplit_once('.') {
        Some((host, end)) if !name.is_empty() && !host.is_empty() && !end.is_empty() => {
            format!("{}{HIDDEN}@{}{HIDDEN}.{end}", first(name), first(host))
        }
        _ => HIDDEN.to_owned(),
    }
}

/// The last four digits of a card number, which may come masked
/// (`5xxx xxxx xxxx 4821` → `4821`). Fewer than four digits: none.
pub fn number_end(number: &str) -> Option<String> {
    let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
    let end = digits.len().checked_sub(4)?;
    Some(digits[end..].iter().collect())
}

/// The name a meal card's account gets: `Refeição •••• 4821`, or `Refeição`
/// when the number doesn't say.
pub fn account_name(number: &str) -> String {
    match number_end(number) {
        Some(end) => format!("Refeição •••• {end}"),
        None => "Refeição".to_owned(),
    }
}

/// Whether a card of this `productType` gets an account.
pub fn is_meal_card(product_type: &str) -> bool {
    product_type.trim().eq_ignore_ascii_case(MEAL_PRODUCT)
}

/// What is hashed into the id Rahvo finds a card by again, so that the card
/// id itself, which opens its movements, is kept only sealed.
pub fn card_identity(card_id: &str) -> String {
    format!("edenred card\0{}", card_id.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_email_shows_only_its_first_letters_and_its_ending() {
        assert_eq!(mask_email("alex.doe@example.pt"), "a•••@e•••.pt");
        assert_eq!(mask_email(" b@mail.example.com "), "b•••@m•••.com");
        for not_one in ["", "no-at", "@example.pt", "alex@", "alex@nodot", "a@.pt"] {
            assert_eq!(mask_email(not_one), "•••", "{not_one}");
        }
    }

    #[test]
    fn a_card_keeps_only_its_last_four_digits() {
        assert_eq!(number_end("5xxx xxxx xxxx 4821").as_deref(), Some("4821"));
        assert_eq!(number_end("1234567890123456").as_deref(), Some("3456"));
        assert_eq!(number_end("12"), None);
        assert_eq!(account_name("•••• •••• •••• 0042"), "Refeição •••• 0042");
        assert_eq!(account_name(""), "Refeição");
    }

    #[test]
    fn only_a_restaurant_card_is_a_meal_card() {
        assert!(is_meal_card("RESTAURANT"));
        assert!(is_meal_card(" restaurant "));
        for other in ["EDUCATION", "GIFT", "", "RESTAURANTS"] {
            assert!(!is_meal_card(other), "{other}");
        }
    }

    #[test]
    fn a_card_identity_has_its_id_and_a_prefix() {
        assert_eq!(card_identity(" 991 "), "edenred card\0991");
        assert_ne!(card_identity("1"), card_identity("2"));
    }
}
