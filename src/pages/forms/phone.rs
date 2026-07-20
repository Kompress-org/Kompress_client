use super::state::FieldDefinition;
use phonenumber::metadata::DATABASE;
use tui_pages::canvas::{
    FieldVisibility, FieldVisibilityContext, PhoneNumberCountry, PhoneNumberField,
    PhoneNumberFieldGroup,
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

pub(super) fn data_facts(semantic: PhoneNumberField, raw: &str) -> Vec<(String, String)> {
    let Ok(number) = phonenumber::parse(semantic.default_country(), raw) else {
        return Vec::new();
    };

    vec![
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
        (
            "Number type".to_string(),
            format!("{:?}", number.number_type(&DATABASE)),
        ),
    ]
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
