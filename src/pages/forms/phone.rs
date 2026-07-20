use super::state::FieldDefinition;
use phonenumber::{Mode, metadata::DATABASE};
use tui_pages::canvas::{
    FieldVisibility, FieldVisibilityContext, PhoneNumberCountry, PhoneNumberExtensionField,
    PhoneNumberField, PhoneNumberFieldGroup,
};

pub(super) fn field_from_logical_type(
    logical_type: &str,
    country: Option<PhoneNumberCountry>,
) -> Option<PhoneNumberField> {
    PhoneNumberField::from_logical_type(logical_type, country)
}

pub(super) fn is_extension_logical_type(logical_type: &str) -> bool {
    logical_type.trim().eq_ignore_ascii_case("phone_extension")
}

pub(super) fn parse_country(value: String) -> Option<PhoneNumberCountry> {
    let normalized = value.trim().to_ascii_uppercase();
    match normalized.parse::<PhoneNumberCountry>() {
        Ok(country) => Some(country),
        Err(_) => {
            tracing::warn!(
                "Ignoring invalid authenticated phone country '{}'",
                normalized
            );
            None
        }
    }
}

pub(super) fn configured_facts(semantic: PhoneNumberField) -> Vec<(String, String)> {
    vec![
        (
            "Display mode".to_string(),
            format!("{:?}", semantic.configured_display_mode()),
        ),
        (
            "Default country".to_string(),
            semantic
                .default_country()
                .map(|country| country.as_ref().to_string())
                .unwrap_or_else(|| "International input".to_string()),
        ),
    ]
}

pub(super) fn extension_configured_facts() -> Vec<(String, String)> {
    vec![(
        "Maximum digits".to_string(),
        PhoneNumberExtensionField::MAX_DIGITS.to_string(),
    )]
}

pub(super) fn data_facts(semantic: PhoneNumberField, raw: &str) -> Vec<(String, String)> {
    let dialable = raw
        .chars()
        .filter(|character| character.is_ascii_digit() || *character == '+')
        .collect::<String>();
    let mut rows = vec![("Dialable characters".to_string(), dialable)];
    let Ok(number) = phonenumber::parse(semantic.default_country(), raw) else {
        return rows;
    };

    rows.extend([
        (
            "Country".to_string(),
            number
                .country()
                .id()
                .map(|country| country.as_ref().to_string())
                .unwrap_or_else(|| "Unknown".to_string()),
        ),
        (
            "Calling code".to_string(),
            format!("+{}", number.country().code()),
        ),
        ("National number".to_string(), number.national().to_string()),
        (
            "Number type".to_string(),
            format!("{:?}", number.number_type(&DATABASE)),
        ),
        (
            "E.164".to_string(),
            number.format().mode(Mode::E164).to_string(),
        ),
        (
            "International".to_string(),
            number.format().mode(Mode::International).to_string(),
        ),
        (
            "National".to_string(),
            number.format().mode(Mode::National).to_string(),
        ),
        (
            "RFC 3966".to_string(),
            number.format().mode(Mode::Rfc3966).to_string(),
        ),
    ]);
    if let Some(extension) = number.extension() {
        rows.push(("Extension".to_string(), extension.to_string()));
    }
    rows
}

pub(super) fn extension_data_facts(raw: &str) -> Vec<(String, String)> {
    vec![(
        "Extension digits".to_string(),
        raw.trim().chars().count().to_string(),
    )]
}

pub(super) fn extension_visibility(
    fields: &[FieldDefinition],
    values: &[String],
    country: Option<PhoneNumberCountry>,
    field_index: usize,
    context: FieldVisibilityContext,
) -> Option<FieldVisibility> {
    let extension = fields.get(field_index)?;
    if !is_extension_logical_type(&extension.data_type) {
        return None;
    }
    let number_key = extension.data_key.strip_suffix("_ext")?;
    let number_index = fields.iter().position(|field| {
        field.data_key == number_key && field.data_type.trim().eq_ignore_ascii_case("phone")
    })?;
    let number = values.get(number_index)?;
    let extension = values.get(field_index)?;

    Some(group(country).extension_visibility(
        number,
        extension,
        context,
        number_index,
        field_index,
    ))
}

fn group(country: Option<PhoneNumberCountry>) -> PhoneNumberFieldGroup {
    let number = country
        .map(PhoneNumberField::with_default_country)
        .unwrap_or_else(PhoneNumberField::international);
    PhoneNumberFieldGroup::new(number)
}
