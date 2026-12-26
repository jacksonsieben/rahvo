//! Comparing what banks write: names, descriptions and IBANs.

/// How banks say "transfer", in the languages of the banks Rahvo reads.
const TRANSFER_WORDS: &[&str] = &[
    // Portuguese and Spanish
    "trf",
    "transf",
    "transferencia",
    "transferencias",
    // English
    "transfer",
    // French, Italian, German, Dutch, Finnish
    "virement",
    "bonifico",
    "uberweisung",
    "overschrijving",
    "tilisiirto",
];

/// The words of a text, whatever its case, accents and punctuation.
pub(crate) fn words(text: &str) -> Vec<String> {
    folded(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// [`words`] with a space before, between and after them, to look for some of
/// them in others.
pub(super) fn spaced(text: &str) -> String {
    let mut spaced = String::from(" ");
    for word in words(text) {
        spaced.push_str(&word);
        spaced.push(' ');
    }
    spaced
}

/// A text without its case and accents.
fn folded(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).fold(
        String::with_capacity(text.len()),
        |mut folded, letter| {
            match plain(letter) {
                Some(plain) => folded.push_str(plain),
                None => folded.push(letter),
            }
            folded
        },
    )
}

/// A lower-case Latin letter without its accent; nothing for a combining one.
fn plain(letter: char) -> Option<&'static str> {
    Some(match letter {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'č' => "c",
        'ď' | 'đ' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
        'ğ' | 'ģ' => "g",
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => "i",
        'ķ' => "k",
        'ł' | 'ļ' | 'ľ' => "l",
        'ñ' | 'ń' | 'ň' | 'ņ' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
        'ř' => "r",
        'ś' | 'š' | 'ş' | 'ș' => "s",
        'ť' | 'ţ' | 'ț' => "t",
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        'æ' => "ae",
        'œ' => "oe",
        'ß' => "ss",
        '\u{300}'..='\u{36f}' => "",
        _ => return None,
    })
}

/// Whether it is the same name, in any order of its words. An empty one is
/// nobody's.
pub(super) fn same_name(one: &str, other: &str) -> bool {
    let sorted = |name| {
        let mut words = words(name);
        words.sort_unstable();
        words
    };
    let one = sorted(one);
    !one.is_empty() && one == sorted(other)
}

pub(super) fn says_transfer(description: &str) -> bool {
    words(description)
        .iter()
        .any(|word| TRANSFER_WORDS.contains(&word.as_str()))
}

/// Whether it says that a credit card was paid ("PAG CARTAO GOLD", "Liquidação
/// cartão crédito"), and not that something was paid with one.
pub(super) fn says_card_payment(description: &str) -> bool {
    const CARD: &[&str] = &[
        "cartao",
        "cartoes",
        "card",
        "tarjeta",
        "visa",
        "mastercard",
        "amex",
    ];
    const PAID: &[&str] = &[
        "pagamento",
        "pagto",
        "pgto",
        "pag",
        "liquidacao",
        "liq",
        "fatura",
        "extrato",
        "payment",
        "pmt",
        "statement",
        "bill",
        "pago",
    ];
    const SPENT: &[&str] = &[
        "compra",
        "compras",
        "purchase",
        "levantamento",
        "withdrawal",
        "anuidade",
        "comissao",
        "fee",
        "juros",
        "interest",
        "debito",
        "debit",
    ];
    // "Card payment to a shop", unless it says it is the credit card's.
    const WITH: &[&str] = &["com", "with", "to", "at"];
    let said = words(description);
    let says = |any: &[&str]| said.iter().any(|word| any.contains(&word.as_str()));
    says(CARD) && says(PAID) && !says(SPENT) && (says(&["credito", "credit"]) || !says(WITH))
}

/// An IBAN as it is compared; `None` when there is nothing in it.
pub(crate) fn iban(text: Option<&str>) -> Option<String> {
    let iban: String = text?
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_uppercase();
    (!iban.is_empty()).then_some(iban)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_same_whatever_its_case_accents_and_order() {
        assert!(same_name("João Conceição", "CONCEICAO, JOAO"));
        assert!(same_name("Jo\u{61}\u{303}o", "João"));
        assert!(!same_name("Alex Doe", "Alex Marie Doe"));
        assert!(!same_name("", " - "));
    }

    #[test]
    fn the_wording_is_a_whole_word() {
        assert!(says_transfer("TRF. P/ Alex Doe"));
        assert!(says_transfer("Transferência SEPA"));
        assert!(!says_transfer("Transferwise card"));
        assert!(!says_transfer("Groceries"));
    }

    #[test]
    fn a_card_payment_is_not_a_payment_by_card() {
        for text in [
            "PAG CARTAO GOLD",
            "Liquidação cartão crédito",
            "PAGAMENTO FATURA CARTAO",
            "Payment to credit card",
            "VISA BILL PAYMENT",
        ] {
            assert!(says_card_payment(text), "{text}");
        }
        for text in [
            "COMPRA CARTAO 1234 PADARIA",
            "Card payment to a shop",
            "Pagamento com cartão",
            "Anuidade cartão de crédito",
            "Pag. cartão débito",
            "Pagamento de serviços",
            "Cartão",
        ] {
            assert!(!says_card_payment(text), "{text}");
        }
    }

    #[test]
    fn ibans_are_compared_without_spaces_and_case() {
        assert_eq!(iban(Some("pt50 0001-2")).as_deref(), Some("PT5000012"));
        assert_eq!(iban(Some(" ")), None);
        assert_eq!(iban(None), None);
    }
}
