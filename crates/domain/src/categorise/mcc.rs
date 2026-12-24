//! What a merchant sells, by the code banks report (ISO 18245), as a built-in
//! category. Codes that say too little are left out.

/// The first and the last code of each range, and the category's key. A code is
/// in one range at most.
#[rustfmt::skip]
const CODES: &[(u16, u16, &str)] = &[
    (3000, 3999, "travel"),             // airlines, car rental and hotels, by brand
    (4111, 4112, "public_transport"),   // local transport, trains
    (4119, 4119, "health"),             // ambulances
    (4121, 4121, "transport"),          // taxis
    (4131, 4131, "public_transport"),   // buses
    (4411, 4411, "travel"),             // cruises
    (4511, 4511, "travel"),             // airlines
    (4722, 4722, "travel"),             // travel agencies
    (4784, 4784, "car"),                // tolls
    (4812, 4816, "phone_internet"),
    (4899, 4899, "subscriptions"),      // cable and streaming
    (4900, 4900, "utilities"),
    (5200, 5261, "home"),               // materials, hardware, garden
    (5309, 5399, "shopping"),           // department and general stores
    (5411, 5499, "groceries"),          // supermarkets, butchers, bakeries
    (5511, 5533, "car"),                // cars, tyres, parts
    (5541, 5542, "fuel"),
    (5552, 5552, "fuel"),               // electric charging
    (5611, 5699, "clothes"),
    (5712, 5722, "home"),               // furniture, appliances
    (5732, 5734, "electronics"),
    (5811, 5814, "eating_out"),
    (5815, 5818, "subscriptions"),      // digital goods
    (5912, 5912, "health"),             // pharmacies
    (5940, 5946, "shopping"),           // sports, books, toys
    (5947, 5947, "gifts"),
    (5948, 5949, "shopping"),
    (5960, 5960, "insurance"),
    (5968, 5968, "subscriptions"),
    (5975, 5976, "health"),             // hearing aids, orthopaedics
    (5977, 5977, "shopping"),           // cosmetics
    (5999, 5999, "shopping"),
    (6300, 6300, "insurance"),
    (6513, 6513, "rent"),
    (7011, 7033, "travel"),             // hotels, camping
    (7512, 7519, "travel"),             // car and caravan rental
    (7523, 7549, "car"),                // parking, repairs, washing
    (7832, 7841, "leisure"),            // cinemas
    (7911, 7999, "leisure"),            // events, sports, museums
    (8011, 8099, "health"),
    (8211, 8299, "education"),
    (8398, 8398, "gifts"),              // charities
    (9311, 9311, "taxes"),
];

pub(super) fn category(code: &str) -> Option<&'static str> {
    let code: u16 = code.trim().parse().ok()?;
    CODES
        .iter()
        .find(|(first, last, _)| (*first..=*last).contains(&code))
        .map(|(_, _, key)| *key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::category::{BuiltIn, CategoryKind};

    #[test]
    fn every_range_leads_to_a_built_in_expense() {
        let mut end = 0;
        for (first, last, key) in CODES {
            assert!(end < *first && first <= last, "{first}");
            end = *last;
            let category = BuiltIn::find(key).unwrap_or_else(|| panic!("{key}"));
            assert_eq!(category.kind, CategoryKind::Expense, "{key}");
        }
    }

    #[test]
    fn a_code_is_read_as_the_bank_writes_it() {
        assert_eq!(category("5814"), Some("eating_out"));
        assert_eq!(category(" 5912 "), Some("health"));
        // Cash from a machine says nothing about where it goes.
        for unknown in ["6011", "", "food"] {
            assert_eq!(category(unknown), None, "{unknown}");
        }
    }
}
