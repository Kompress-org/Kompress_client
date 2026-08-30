#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientFieldSemantic {
    Jiff(JiffField),
    Phone(PhoneNumberField),
    Iban(IbanField),
    EmailAddress(EmailAddressField),
    CreditCard(CreditCardField),
    Gtin(GtinField),
    PhoneExtension(PhoneNumberExtensionField),
    Decimal(DecimalField),
}

impl ClientFieldSemantic {
    fn from_logical_type(
        logical_type: &str,
        phone_country: Option<PhoneNumberCountry>,
        jiff_date_order: JiffDateOrder,
    ) -> Option<Self> {
        if let Some(semantic) =
            JiffFieldType::from_logical_type_with_authenticated_user_timezone(logical_type)
        {
            return Some(Self::Jiff(semantic.with_date_order(jiff_date_order)));
        }
        if phone::is_extension_logical_type(logical_type) {
            return Some(Self::PhoneExtension(PhoneNumberExtensionField));
        }
        if let Some(semantic) = phone::field_from_logical_type(logical_type, phone_country) {
            return Some(Self::Phone(semantic));
        }
        if let Some(semantic) = IbanField::from_logical_type(logical_type) {
            return Some(Self::Iban(semantic));
        }
        if let Some(semantic) = EmailAddressField::from_logical_type(logical_type) {
            return Some(Self::EmailAddress(semantic));
        }
        if let Some(semantic) = CreditCardField::from_logical_type(logical_type) {
            return Some(Self::CreditCard(semantic));
        }
        if let Some(semantic) = DecimalField::from_data_type(logical_type) {
            return Some(Self::Decimal(semantic));
        }
        GtinField::from_logical_type(logical_type).map(Self::Gtin)
    }

    fn data_facts(self, raw: &str) -> Vec<(String, String)> {
        match self {
            Self::Jiff(semantic) => jiff_data_facts(semantic, raw),
            Self::Phone(semantic) => phone::data_facts(semantic, raw),
            Self::Iban(_) => iban_data_facts(raw),
            Self::EmailAddress(_) => email_data_facts(raw),
            Self::CreditCard(_) => credit_card_data_facts(raw),
            Self::Gtin(semantic) => gtin_data_facts(semantic, raw),
            Self::PhoneExtension(_) => Vec::new(),
            Self::Decimal(semantic) => decimal::data_facts(semantic, raw),
        }
    }

    fn semantic(&self) -> &dyn FieldSemantic {
        match self {
            Self::Jiff(semantic) => semantic,
            Self::Phone(semantic) => semantic,
            Self::Iban(semantic) => semantic,
            Self::EmailAddress(semantic) => semantic,
            Self::CreditCard(semantic) => semantic,
            Self::Gtin(semantic) => semantic,
            Self::PhoneExtension(semantic) => semantic,
            Self::Decimal(semantic) => semantic,
        }
    }

    fn canonical_value(self, raw: &str) -> Result<String, String> {
        match self {
            Self::Jiff(semantic) => semantic
                .canonical_value(raw)
                .map_err(|error| error.to_string()),
            Self::Decimal(semantic) => semantic.canonical_value(raw),
            _ => Ok(raw.to_string()),
        }
    }

    /// Decimals are shown exactly as the server stored them: the scale it wrote
    /// is information about the value, and any rounding was already applied
    /// server-side against the column's policy.
    fn presentation_value(self, canonical: &str) -> String {
        match self {
            Self::Jiff(semantic) => semantic
                .presentation_value(canonical)
                .unwrap_or_else(|_| canonical.to_string()),
            _ => canonical.to_string(),
        }
    }
}

fn jiff_data_facts(semantic: JiffField, raw: &str) -> Vec<(String, String)> {
    let candidate = semantic
        .canonical_value(raw)
        .unwrap_or_else(|_| raw.to_string())
        .replace(' ', "T");
    match semantic.field_type() {
        JiffFieldType::Date => candidate
            .parse::<civil::Date>()
            .map(date_data_facts)
            .unwrap_or_default(),
        JiffFieldType::Time { .. } => candidate
            .parse::<civil::Time>()
            .map(time_data_facts)
            .unwrap_or_default(),
        JiffFieldType::RawDateTime { .. }
        | JiffFieldType::UserDateTime { .. }
        | JiffFieldType::Instant { .. } => candidate
            .parse::<civil::DateTime>()
            .map(datetime_data_facts)
            .unwrap_or_default(),
    }
}

fn date_data_facts(date: civil::Date) -> Vec<(String, String)> {
    vec![
        ("Weekday".to_string(), format!("{:?}", date.weekday())),
        ("Day of year".to_string(), date.day_of_year().to_string()),
    ]
}

fn time_data_facts(_time: civil::Time) -> Vec<(String, String)> {
    Vec::new()
}

fn datetime_data_facts(datetime: civil::DateTime) -> Vec<(String, String)> {
    date_data_facts(datetime.date())
}

fn iban_data_facts(raw: &str) -> Vec<(String, String)> {
    let compact = raw
        .chars()
        .filter(|character| !character.is_whitespace())
        .map(|character| character.to_ascii_uppercase())
        .collect::<String>();
    let Ok(iban) = compact.parse::<Iban>() else {
        return Vec::new();
    };

    let mut rows = vec![("Country".to_string(), iban.country_code().to_string())];
    if let Some(bank) = iban.bank_identifier() {
        rows.push(("Bank".to_string(), bank.to_string()));
    }
    if let Some(branch) = iban.branch_identifier() {
        rows.push(("Branch".to_string(), branch.to_string()));
    }
    rows
}

fn email_data_facts(raw: &str) -> Vec<(String, String)> {
    let Ok(address) = raw.parse::<EmailAddress>() else {
        return Vec::new();
    };

    vec![("Domain".to_string(), address.domain().to_string())]
}

fn credit_card_data_facts(raw: &str) -> Vec<(String, String)> {
    if let Ok(card_type) = card_validate::Validate::evaluate_type(raw) {
        vec![("Card type".to_string(), card_type.to_string())]
    } else {
        Vec::new()
    }
}

fn gtin_data_facts(semantic: GtinField, raw: &str) -> Vec<(String, String)> {
    let check_digit = raw.chars().last().map(String::from).unwrap_or_default();
    vec![
        ("Format".to_string(), semantic.format().name().to_string()),
        ("Check digit".to_string(), check_digit),
    ]
}

fn gtin_repair_fact(semantic: GtinField, raw: &str) -> Option<(String, String)> {
    let repaired = match semantic.format().digits() {
        8 => gtin_validate::gtin8::fix(raw).ok(),
        12 => gtin_validate::gtin12::fix(raw).ok(),
        13 => gtin_validate::gtin13::fix(raw).ok(),
        14 => gtin_validate::gtin14::fix(raw).ok(),
        _ => None,
    };

    repaired
        .filter(|repaired| repaired != raw)
        .map(|repaired| ("Corrected value".to_string(), repaired))
}

impl FieldSemantic for ClientFieldSemantic {
    fn normalize_value(&self, raw: &str, raw_position: usize) -> Option<(String, usize)> {
        self.semantic().normalize_value(raw, raw_position)
    }

    fn display_value(&self, raw: &str) -> String {
        self.semantic().display_value(raw)
    }

    fn display_position(&self, raw: &str, raw_position: usize) -> usize {
        self.semantic().display_position(raw, raw_position)
    }

    fn preferred_width(&self) -> Option<u16> {
        self.semantic().preferred_width()
    }

    fn input_capacity(&self, value: &str) -> Option<FieldSemanticInputCapacity> {
        if let Self::Jiff(field) = self
            && let JiffFieldType::Instant { precision } = field.field_type()
        {
            let has_separators = value
                .chars()
                .any(|character| matches!(character, '-' | ':' | '.' | ' ' | 'T'));
            let maximum = if has_separators {
                19 + usize::from(precision) + usize::from(precision > 0)
            } else {
                14 + usize::from(precision)
            };
            return Some(FieldSemanticInputCapacity::new(
                value.chars().count(),
                maximum,
            ));
        }

        self.semantic().input_capacity(value)
    }

    fn diagnostics(&self, raw: &str) -> Vec<FieldSemanticDiagnostic> {
        self.semantic().diagnostics(raw)
    }

    #[cfg(feature = "validation")]
    fn display_mask(&self) -> Option<tui_pages::canvas::DisplayMask> {
        self.semantic().display_mask()
    }
}
