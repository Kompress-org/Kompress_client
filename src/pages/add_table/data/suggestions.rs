fn column_type_suggestions_sync(
    query: &str,
    available_column_types: &[ColumnType],
) -> Vec<SuggestionItem> {
    let query = query.to_lowercase();
    let mut seen = std::collections::HashSet::new();
    let mut suggestions = available_column_types
        .iter()
        .filter(|column_type| {
            column_type.declarable && matches!(
                column_type.spelling(), ColumnTypeSpelling::Bare | ColumnTypeSpelling::Options
            )
        })
        .filter_map(|column_type| {
            let value = if column_type.group.is_empty() {
                column_type.name.as_str()
            } else {
                column_type.group.as_str()
            };
            seen.insert(value.to_string())
                .then_some((value, column_type.spelling()))
        })
        .filter(|(value, _)| query.is_empty() || value.to_lowercase().starts_with(&query))
        .map(|(value, spelling)| SuggestionItem {
            display_text: value.to_string(),
            value_to_store: if spelling == ColumnTypeSpelling::Options {
                format!("{}(", value)
            } else {
                value.to_string()
            },
        })
        .collect::<Vec<_>>();

    suggestions.sort_by(|left, right| {
        let left_position = COLUMN_TYPE_DISPLAY_ORDER
            .iter()
            .position(|name| *name == left.value_to_store);
        let right_position = COLUMN_TYPE_DISPLAY_ORDER
            .iter()
            .position(|name| *name == right.value_to_store);
        match (left_position, right_position) {
            (Some(left), Some(right)) => left.cmp(&right),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => left.value_to_store.cmp(&right.value_to_store),
        }
    });
    suggestions
}

fn grouped_type_suggestions(
    query: &str,
    group: &str,
    available_column_types: &[ColumnType],
) -> Vec<SuggestionItem> {
    let query = query.to_ascii_lowercase();
    available_column_types
        .iter()
        .filter(|column_type| column_type.declarable && column_type.group == group)
        .filter_map(|column_type| {
            let value = if group == "gtin" {
                column_type.name.strip_prefix("gtin_")?
            } else {
                column_type.name.as_str()
            };
            (query.is_empty() || value.starts_with(&query)).then_some(SuggestionItem {
                display_text: value.to_string(),
                value_to_store: value.to_string(),
            })
        })
        .collect()
}

pub(crate) fn currency_suggestions(query: &str) -> Vec<SuggestionItem> {
    use rusty_money::iso;

    const CURRENCIES: &[&iso::Currency] = &[
        iso::EUR,
        iso::CZK,
        iso::USD,
        iso::AED,
        iso::AFN,
        iso::ALL,
        iso::AMD,
        iso::AOA,
        iso::ARS,
        iso::AUD,
        iso::AWG,
        iso::AZN,
        iso::BAM,
        iso::BBD,
        iso::BDT,
        iso::BGN,
        iso::BHD,
        iso::BIF,
        iso::BMD,
        iso::BND,
        iso::BOB,
        iso::BRL,
        iso::BSD,
        iso::BTN,
        iso::BWP,
        iso::BYN,
        iso::BZD,
        iso::CAD,
        iso::CDF,
        iso::CHF,
        iso::CLF,
        iso::CLP,
        iso::CNY,
        iso::COP,
        iso::CRC,
        iso::CUP,
        iso::CVE,
        iso::DJF,
        iso::DKK,
        iso::DOP,
        iso::DZD,
        iso::EGP,
        iso::ERN,
        iso::ETB,
        iso::FJD,
        iso::FKP,
        iso::GBP,
        iso::GEL,
        iso::GHS,
        iso::GIP,
        iso::GMD,
        iso::GNF,
        iso::GTQ,
        iso::GYD,
        iso::HKD,
        iso::HNL,
        iso::HTG,
        iso::HUF,
        iso::IDR,
        iso::ILS,
        iso::INR,
        iso::IQD,
        iso::IRR,
        iso::ISK,
        iso::JMD,
        iso::JOD,
        iso::JPY,
        iso::KES,
        iso::KGS,
        iso::KHR,
        iso::KMF,
        iso::KPW,
        iso::KRW,
        iso::KWD,
        iso::KYD,
        iso::KZT,
        iso::LAK,
        iso::LBP,
        iso::LKR,
        iso::LRD,
        iso::LSL,
        iso::LYD,
        iso::MAD,
        iso::MDL,
        iso::MGA,
        iso::MKD,
        iso::MMK,
        iso::MNT,
        iso::MOP,
        iso::MRU,
        iso::MUR,
        iso::MVR,
        iso::MWK,
        iso::MXN,
        iso::MYR,
        iso::MZN,
        iso::NAD,
        iso::NGN,
        iso::NIO,
        iso::NOK,
        iso::NPR,
        iso::NZD,
        iso::OMR,
        iso::PAB,
        iso::PEN,
        iso::PGK,
        iso::PHP,
        iso::PKR,
        iso::PLN,
        iso::PYG,
        iso::QAR,
        iso::RON,
        iso::RSD,
        iso::RUB,
        iso::RWF,
        iso::SAR,
        iso::SBD,
        iso::SCR,
        iso::SDG,
        iso::SEK,
        iso::SGD,
        iso::SHP,
        iso::SLE,
        iso::SOS,
        iso::SRD,
        iso::SSP,
        iso::STN,
        iso::SVC,
        iso::SYP,
        iso::SZL,
        iso::THB,
        iso::TJS,
        iso::TMT,
        iso::TND,
        iso::TOP,
        iso::TRY,
        iso::TTD,
        iso::TWD,
        iso::TZS,
        iso::UAH,
        iso::UGX,
        iso::UYU,
        iso::UYW,
        iso::UZS,
        iso::VES,
        iso::VED,
        iso::VND,
        iso::VUV,
        iso::WST,
        iso::XAF,
        iso::XAG,
        iso::XAU,
        iso::XBA,
        iso::XBB,
        iso::XBC,
        iso::XBD,
        iso::XCD,
        iso::XCG,
        iso::XDR,
        iso::XOF,
        iso::XPD,
        iso::XPF,
        iso::XPT,
        iso::XTS,
        iso::YER,
        iso::ZAR,
        iso::ZMW,
        iso::ZWG,
        iso::ANG,
        iso::BYR,
        iso::CUC,
        iso::HRK,
        iso::ROL,
        iso::SKK,
        iso::SLL,
        iso::STD,
        iso::ZMK,
        iso::ZWL,
    ];

    let query = query.trim().to_ascii_lowercase();
    CURRENCIES
        .iter()
        .filter(|currency| {
            query.is_empty()
                || currency
                    .iso_alpha_code
                    .to_ascii_lowercase()
                    .starts_with(&query)
                || currency.name.to_ascii_lowercase().contains(&query)
        })
        .map(|currency| SuggestionItem {
            display_text: format!("{} — {}", currency.iso_alpha_code, currency.name),
            value_to_store: currency.iso_alpha_code.to_string(),
        })
        .collect()
}

/// Existing profile names matching `query`, shown as Profile-name suggestions.
///
/// Suggestions deliberately stay hidden until more than two characters have
/// been typed, so a blank or barely-started field is not noisy.
fn profile_name_suggestions(query: &str, available: &[String]) -> Vec<SuggestionItem> {
    if query.chars().count() <= 2 {
        return Vec::new();
    }
    let needle = query.to_lowercase();
    available
        .iter()
        .filter(|name| name.to_lowercase().starts_with(&needle))
        .map(|name| SuggestionItem {
            display_text: name.clone(),
            value_to_store: name.clone(),
        })
        .collect()
}
