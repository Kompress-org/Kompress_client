use common::field_type::{AccountingField, ExchangeRatesField, FieldType};
use common::proto::kompress::table_definition::{
    ColumnTypeSpelling, ConversionDefinition, ExchangeRateDefinition, LinkMode, list_column_types_response::ColumnType as ProtoColumnType,
};
use ratatui::widgets::TableState;
use tui_pages::canvas::{
    DataProvider, FieldVisibility, FieldVisibilityContext, SuggestionItem, SuggestionTrigger,
};
#[derive(Debug, Clone)]
pub struct ColumnType {
    metadata: ProtoColumnType,
    field_type: Option<FieldType>,
}

impl std::ops::Deref for ColumnType {
    type Target = ProtoColumnType;

    fn deref(&self) -> &Self::Target {
        &self.metadata
    }
}

impl TryFrom<ProtoColumnType> for ColumnType {
    type Error = common::field_type::ParseFieldTypeError;

    fn try_from(metadata: ProtoColumnType) -> Result<Self, Self::Error> {
        let field_type = if matches!(metadata.spelling(), ColumnTypeSpelling::Link | ColumnTypeSpelling::Options) {
            None
        } else {
            Some(FieldType::parse(&metadata.name)?)
        };
        Ok(Self { metadata, field_type })
    }
}

const COLUMN_TYPE_DISPLAY_ORDER: &[&str] = &[
    "text",
    "boolean",
    "money",
    "exchange_rate",
    "account",
    "accounting",
    "int",
    "temporal",
    "phone",
    "iban",
    "email_address",
    "credit_card",
    "gtin",
    "bigint",
];
const ROUNDING_VALUES: &[&str] = &["none", "half-up"];
const INDEXING_VALUES: &[&str] = &["no", "yes"];

include!("data/suggestions.rs");
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnDefinition {
    pub name: String,
    pub data_type: String,
    pub link_mode: LinkMode,
    pub indexed: bool,
    pub quantity_ledger: bool,
    pub money_mode: MoneyMode,
    pub currency: String,
    /// Transient UI flag: column is marked with `[*]` for deletion.
    pub selected: bool,
    pub required: bool,
    /// A COPIED linked value the user may override per row.
    pub overridable: bool,
    pub conversion: Option<ConversionDefinition>,
    pub exchange_rate: Option<ExchangeRateDefinition>,
    pub ledger_postings: Vec<common::proto::kompress::table_definition::LedgerPostingDefinition>,
}

const RATE_EVIDENCE: &str = "rate_evidence";

impl ColumnDefinition {
    fn rate(name: String, rate: ExchangeRateDefinition) -> Self {
        Self {
            name,
            data_type: FieldType::ExchangeRates(ExchangeRatesField::Rate).to_string(),
            link_mode: LinkMode::Lookup,
            indexed: false,
            quantity_ledger: false,
            money_mode: MoneyMode::Exact,
            currency: String::new(),
            selected: false,
            required: false,
            overridable: false,
            conversion: None,
            exchange_rate: Some(rate),
            ledger_postings: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyMode {
    Exact,
    Rounded,
}

impl MoneyMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Rounded => "half-up",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Exact => Self::Rounded,
            Self::Rounded => Self::Exact,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTableStep {
    Columns,
    Options,
}

#[derive(Debug, Clone)]
pub struct AddTableState {
    pub scope_input: String,
    pub profile_name: String,
    pub profile_name_input: String,
    pub creating_new_profile: bool,
    pub table_name: String,
    /// Columns identifying a row to users, in the order they are shown.
    /// Empty means rows are identified by their id alone.
    pub row_display_columns: Vec<String>,
    pub accounting_currency: String,
    /// The accounting currency an existing profile already has, as loaded from the server.
    pub profile_accounting_currency: String,
    pub rate_source_id: String,
    /// Comma-separated ISO codes enabled when a profile is created.
    pub initial_foreign_currencies: String,
    pub column_currency_input: String,
    pub column_required_input: String,
    pub column_convert_input: String,
    pub conversion_target_input: String,
    pub conversion_name_input: String,
    pub conversion_date_input: String,
    pub rate_column_input: String,
    pub owner_link_input: String,
    pub owner_rate_input: String,
    pub owner_rates: std::collections::HashMap<String, Vec<(String, ExchangeRateDefinition)>>,
    pub converted_posting_link: String,
    pub converted_posting_target: String,
    pub(super) rate_labels: [String; 4],
    pub(super) conversion_labels: [String; 6],
    pub posting_link_input: String,
    pub posting_target_input: String,
    pub posting_date_input: String,
    pub(super) posting_labels: [String; 3],
    pub column_name_input: String,
    pub column_type_input: String,
    pub column_link_mode_input: String,
    pub column_overridable_input: String,
    pub temporal_type_input: String,
    pub gtin_type_input: String,
    pub column_indexing_input: String,
    pub column_quantity_ledger_input: String,
    pub column_rounding_input: String,
    pub columns: Vec<ColumnDefinition>,
    /// Tables in the target profile, offered as `link(...)` targets when a
    /// column type is chosen.
    pub relation_tables: Vec<String>,
    pub step: AddTableStep,
    pub relations_loaded_for_profile: Option<String>,
    pub column_table_state: TableState,
    pub preview_table_state: TableState,
    pub link_table_state: TableState,
    pub has_unsaved_changes: bool,
    /// Existing profile names, used to power Profile-name suggestions.
    pub available_profiles: Vec<String>,
    /// Whether `available_profiles` has been loaded from the server yet.
    pub profiles_loaded: bool,
    /// Server-provided column types used by the type and subtype pickers.
    pub available_column_types: Vec<ColumnType>,
    pub column_types_loaded: bool,
    /// Table names already defined in the target profile — a new table may
    /// not reuse one of these names.
    pub existing_profile_tables: Vec<String>,
}

impl Default for AddTableState {
    fn default() -> Self {
        Self {
            scope_input: "profile".to_string(),
            profile_name: "default".to_string(),
            profile_name_input: String::new(),
            creating_new_profile: false,
            table_name: String::new(),
            row_display_columns: Vec::new(),
            accounting_currency: String::new(),
            profile_accounting_currency: String::new(),
            rate_source_id: String::new(),
            initial_foreign_currencies: String::new(),
            column_currency_input: String::new(),
            column_required_input: "no".to_string(),
            column_convert_input: "no".to_string(),
            conversion_target_input: String::new(),
            conversion_name_input: String::new(),
            conversion_date_input: String::new(),
            rate_column_input: String::new(),
            owner_link_input: String::new(),
            owner_rate_input: String::new(),
            owner_rates: Default::default(),
            converted_posting_link: String::new(),
            converted_posting_target: String::new(),
            rate_labels: ["conversion-owner-link", "conversion-group-inherited",
                "conversion-posting-link", "conversion-posting-target"].map(crate::i18n::lookup),
            conversion_labels: ["conversion-required", "conversion-convert", "conversion-target", "conversion-name", "conversion-date", "conversion-group"].map(crate::i18n::lookup),
            posting_link_input: String::new(),
            posting_target_input: String::new(),
            posting_date_input: String::new(),
            posting_labels: ["posting-link", "posting-target", "posting-date"].map(crate::i18n::lookup),
            column_name_input: String::new(),
            column_type_input: String::new(),
            column_link_mode_input: LinkMode::Lookup.label().to_string(),
            column_overridable_input: "no".to_string(),
            temporal_type_input: String::new(),
            gtin_type_input: String::new(),
            column_indexing_input: "no".to_string(),
            column_quantity_ledger_input: "no".to_string(),
            column_rounding_input: "none".to_string(),
            columns: Vec::new(),
            relation_tables: Vec::new(),
            step: AddTableStep::Columns,
            relations_loaded_for_profile: None,
            column_table_state: TableState::default(),
            preview_table_state: TableState::default(),
            link_table_state: TableState::default(),
            has_unsaved_changes: false,
            available_profiles: Vec::new(),
            profiles_loaded: false,
            available_column_types: Vec::new(),
            column_types_loaded: false,
            existing_profile_tables: Vec::new(),
        }
    }
}

impl AddTableState {
    const FIELD_COUNT: usize = 29;
    const SCOPE_FIELD_INDEX: usize = 0;
    const PROFILE_NAME_FIELD_INDEX: usize = 1;
    const ACCOUNTING_CURRENCY_FIELD_INDEX: usize = 2;
    const TABLE_NAME_FIELD_INDEX: usize = 3;
    const COLUMN_NAME_FIELD_INDEX: usize = 4;
    const COLUMN_TYPE_FIELD_INDEX: usize = 5;
    const TEMPORAL_TYPE_FIELD_INDEX: usize = 6;
    const GTIN_TYPE_FIELD_INDEX: usize = 7;
    const COLUMN_ROUNDING_FIELD_INDEX: usize = 8;
    const COLUMN_CURRENCY_FIELD_INDEX: usize = 9;
    const COLUMN_INDEXING_FIELD_INDEX: usize = 10;
    const COLUMN_QUANTITY_LEDGER_FIELD_INDEX: usize = 11;
    const RATE_SOURCE_FIELD_INDEX: usize = 12;
    const INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX: usize = 13;

    const REQUIRED_FIELD_INDEX: usize = 14;
    const CONVERT_FIELD_INDEX: usize = 15;
    const CONVERSION_TARGET_FIELD_INDEX: usize = 16;
    const CONVERSION_NAME_FIELD_INDEX: usize = 17;
    const CONVERSION_DATE_FIELD_INDEX: usize = 18;
    const POSTING_LINK_FIELD_INDEX: usize = 19;
    const POSTING_TARGET_FIELD_INDEX: usize = 20;
    const POSTING_DATE_FIELD_INDEX: usize = 21;
    const LINK_MODE_FIELD_INDEX: usize = 22;
    const OVERRIDABLE_FIELD_INDEX: usize = 23;
    const RATE_COLUMN_FIELD_INDEX: usize = 24;
    const OWNER_LINK_FIELD_INDEX: usize = 25;
    const OWNER_RATE_FIELD_INDEX: usize = 26;
    const CONVERTED_POSTING_LINK: usize = 27;
    const CONVERTED_POSTING_TARGET: usize = 28;

    pub(super) fn rate_input(&self) -> bool {
        FieldType::parse(&self.column_type_input).is_ok_and(|kind| kind.is_exchange_rate())
    }

    pub(super) fn rate(&self, name: &str) -> Option<&ExchangeRateDefinition> {
        self.columns.iter().find(|column| column.name == name)?.exchange_rate.as_ref()
    }

    pub(super) fn conversion_available(&self) -> bool {
        self.required_dates().next().is_some() || self.columns.iter().any(|column| column.exchange_rate.is_some())
    }

    fn owner_rate_choices(&self) -> &[(String, ExchangeRateDefinition)] {
        self.link_columns().find(|column| column.name == self.owner_link_input.trim())
            .and_then(|column| FieldType::parse(&column.data_type).ok())
            .and_then(|kind| self.owner_rates.get(kind.link_target()?))
            .map(Vec::as_slice).unwrap_or_default()
    }

    fn conversion_enabled(&self) -> bool {
        FieldType::parse(&self.column_type_input).is_ok_and(|kind| kind.is_money())
            && self.column_convert_input == "yes"
    }

    pub(super) fn conversion_target(&self) -> String {
        if !self.conversion_target_input.is_empty() {
            self.conversion_target_input.trim().to_ascii_uppercase()
        } else if self.creating_new_profile {
            self.accounting_currency.to_ascii_uppercase()
        } else {
            self.profile_accounting_currency.clone()
        }
    }

    /// Whether the column being added can post into a ledger: a number,
    /// money, yes/no or text column that is no ledger itself, in a table
    /// with a link to post through.
    fn posting_available(&self) -> bool {
        !self.is_global()
            && self.column_quantity_ledger_input != "yes"
            && self.canonical_column_type_input().is_some_and(|kind| {
                FieldType::parse(&kind).is_ok_and(|kind| {
                    kind.is_numeric() || matches!(kind, FieldType::Boolean | FieldType::Text)
                })
            })
            && self.link_columns().next().is_some()
    }

    /// Whether the column being added is a COPIED linked value, the only kind
    /// a row may override.
    fn overridable_available(&self) -> bool {
        parse_projection_type(&self.column_type_input).is_some()
            && LinkMode::from_label(&self.column_link_mode_input) == Some(LinkMode::Copied)
    }

    fn posting_enabled(&self) -> bool {
        self.posting_available() && !self.posting_link_input.trim().is_empty()
    }

    fn posting_needs_date(&self) -> bool {
        self.posting_enabled()
            && FieldType::parse(&self.column_type_input).is_ok_and(|kind| kind == FieldType::Text)
    }

    /// The staged link a `from(<link>.<source>)` type reads through and its
    /// source column. Link names may contain dots, so the longest staged link
    /// name that prefixes the path wins.
    pub(crate) fn projection_source(&self, field_type: &str) -> Option<(String, String)> {
        let field_type = field_type.trim();
        let path = field_type
            .get(..5)
            .filter(|prefix| prefix.eq_ignore_ascii_case("from("))
            .and_then(|_| field_type[5..].strip_suffix(')'))?;
        self.link_columns()
            .filter_map(|column| {
                let source = path
                    .get(..column.name.len())
                    .filter(|link| link.eq_ignore_ascii_case(&column.name))
                    .and_then(|_| path[column.name.len()..].strip_prefix('.'))?;
                (!source.is_empty()).then(|| (column.name.clone(), source.to_string()))
            })
            .max_by_key(|(link, _)| link.len())
    }

    fn link_columns(&self) -> impl Iterator<Item = &ColumnDefinition> {
        self.columns.iter().filter(|column| {
            column.exchange_rate.is_none()
                && FieldType::parse(&column.data_type).is_ok_and(|kind| kind.link_target().is_some())
        })
    }

    fn required_dates(&self) -> impl Iterator<Item = &ColumnDefinition> {
        self.columns.iter().filter(|column| column.required
            && FieldType::parse(&column.data_type).is_ok_and(|kind| kind == FieldType::Date))
    }

    pub fn preview_column_row(&self, index: usize) -> usize {
        self.preview_user_column_offset() + index
            + self.columns.iter().take(index).filter(|column| column.conversion.is_some()).count() * 2
    }

    pub fn is_global(&self) -> bool {
        self.scope_input.eq_ignore_ascii_case("global")
    }

    pub fn input_field_count(&self) -> usize {
        (0..Self::FIELD_COUNT)
            .filter(|index| {
                self.field_visibility(*index, FieldVisibilityContext::new(None))
                    .is_visible()
            })
            .count()
    }

    fn is_money_column_input(&self) -> bool {
        FieldType::parse(&self.column_type_input).is_ok_and(|kind| {
            kind.is_money() || kind == FieldType::Accounting(AccountingField::Accounting)
        })
    }

    fn is_temporal_column_input(&self) -> bool {
        self.column_type_input
            .trim()
            .eq_ignore_ascii_case("temporal")
    }

    fn is_gtin_column_input(&self) -> bool {
        self.column_type_input.trim().eq_ignore_ascii_case("gtin")
    }

    fn canonical_column_type_input(&self) -> Option<String> {
        let column_type = self.column_type_input.trim().to_ascii_lowercase();
        match column_type.as_str() {
            "temporal" => {
                let temporal_type = self.temporal_type_input.trim().to_ascii_lowercase();
                self.available_column_types
                    .iter()
                    .any(|entry| {
                        entry.declarable && entry.group == "temporal"
                            && entry.field_type == FieldType::parse(&temporal_type).ok()
                    })
                    .then_some(temporal_type)
            }
            "gtin" => {
                let gtin_type = self.gtin_type_input.trim();
                let canonical = format!("gtin_{}", gtin_type);
                self.available_column_types
                    .iter()
                    .any(|entry| {
                        entry.declarable && entry.group == "gtin"
                            && entry.field_type == FieldType::parse(&canonical).ok()
                    })
                    .then_some(canonical)
            }
            "" => None,
            _ => Some(FieldType::parse(self.column_type_input.trim())
                .map(|kind| kind.to_string())
                .unwrap_or_else(|_| self.column_type_input.trim().to_string())),
        }
    }

    pub fn supports_column_type(&self, field_type: &str) -> bool {
        let normalized = field_type.trim();
        if let Ok(FieldType::Link(target)) = FieldType::parse(normalized) {
            return target != RATE_EVIDENCE && self.relation_tables.iter().any(|table| table == &target);
        }
        if parse_projection_type(normalized).is_some() {
            return self.projection_source(normalized).is_some();
        }
        let Ok(kind) = FieldType::parse(field_type) else {
            return false;
        };
        if kind.is_exchange_rate() && self.is_global() { return false; }
        self.available_column_types.iter().any(|entry| {
            entry.declarable
                && match entry.spelling() {
                    ColumnTypeSpelling::Options => matches!(kind, FieldType::EnumLedger(_)),
                    ColumnTypeSpelling::Bare => entry.field_type.as_ref() == Some(&kind),
                    _ => false,
                }
        })
    }

    fn column_type_is_compound(&self, field_type: &str) -> bool {
        let Ok(kind) = FieldType::parse(field_type) else {
            return false;
        };
        self.available_column_types.iter()
            .any(|entry| entry.compound && entry.field_type.as_ref() == Some(&kind))
    }

    /// Whether the given canvas field is the editable Profile-name field.
    fn is_profile_name_field(&self, field_index: usize) -> bool {
        self.creating_new_profile && field_index == Self::PROFILE_NAME_FIELD_INDEX
    }

    pub fn add_column_from_inputs(&mut self) -> Option<String> {
        let Some(column_type) = self.canonical_column_type_input() else {
            return Some(crate::tr!("error-both-name-type-required"));
        };
        let parsed_type = if parse_projection_type(&column_type).is_some() {
            None
        } else {
            match FieldType::parse(&column_type) {
                Ok(kind) => Some(kind),
                Err(_) => {
                    return Some(crate::tr!("error-invalid-field-type", "type" => column_type));
                }
            }
        };
        if parsed_type.as_ref().and_then(FieldType::link_target) == Some(RATE_EVIDENCE)
            || (self.rate_input() && self.is_global())
        {
            return Some(crate::tr!("error-invalid-field-type", "type" => column_type));
        }
        let compound = !self.rate_input() && self.column_type_is_compound(&column_type);
        let column_name = if compound {
            column_type.clone()
        } else {
            self.column_name_input.trim().to_string()
        };

        if column_name.is_empty() {
            return Some(crate::tr!("error-both-name-type-required"));
        }

        if self.columns.iter().any(|column| column.name == column_name) {
            return Some(crate::tr!("error-column-name-exists"));
        }

        let quantity_ledger = self
            .column_quantity_ledger_input
            .trim()
            .eq_ignore_ascii_case("yes");
        if quantity_ledger && !parsed_type.as_ref().is_some_and(FieldType::is_numeric) {
            return Some(
                "Quantity-ledger columns must use INT, BIGINT, NUMERIC, or MONEY".to_string(),
            );
        }

        let is_money = parsed_type.as_ref().is_some_and(|kind| {
            kind.is_money() || *kind == FieldType::Accounting(AccountingField::Accounting)
        });
        let standalone = self.rate_input();
        let currency = if is_money || standalone {
            let currency = self.column_currency_input.trim().to_ascii_uppercase();
            if rusty_money::iso::find(&currency).is_none() {
                return Some("Currency must be a three-letter ISO-4217 code".to_string());
            }
            currency
        } else {
            String::new()
        };
        let mut new_rate = None;
        let mut conversion = None;
        if standalone || self.conversion_enabled() {
            let name = match (standalone, self.rate_column_input.trim()) {
                (true, _) => column_name.clone(),
                (false, "") => format!("{column_name}_rate"),
                (false, chosen) => chosen.to_string(),
            };
            if let Some(existing) = self.rate(&name) {
                if existing.source_currency != currency {
                    return Some(crate::tr!("conversion-group-mismatch"));
                }
            } else {
                let owner_rate = if standalone { self.owner_rate_input.trim() } else { "" };
                if owner_rate.is_empty() {
                    if !self.required_dates().any(|column| column.name == self.conversion_date_input) {
                        return Some(crate::tr!("conversion-date-required"));
                    }
                } else if !self.link_columns().any(|column| column.name == self.owner_link_input.trim()) {
                    return Some(crate::tr!("conversion-owner-required"));
                }
                let rate = ExchangeRateDefinition {
                    source_currency: currency.clone(),
                    target_currency: self.conversion_target(),
                    date_column: if owner_rate.is_empty() { self.conversion_date_input.clone() } else { String::new() },
                    owner_rate_column: owner_rate.to_string(),
                    ..Default::default()
                };
                if rusty_money::iso::find(&rate.target_currency).is_none() {
                    return Some(crate::tr!("conversion-group-mismatch"));
                }
                if (!standalone && name == column_name) || self.columns.iter().any(|column| column.name == name) {
                    return Some(crate::tr!("error-column-name-exists"));
                }
                new_rate = Some(ColumnDefinition::rate(name.clone(), rate));
            }
            if !standalone {
                conversion = Some(ConversionDefinition {
                    column: self.conversion_name_input.trim().to_string(),
                    rate_column: name,
                    ledger_postings: Vec::new(),
                });
            }
        }
        if let Some(conversion) = &mut conversion
            && self.posting_available() && !self.converted_posting_link.trim().is_empty()
        {
            let link = self.converted_posting_link.trim();
            if !self.link_columns().any(|column| column.name == link) {
                return Some(crate::tr!("posting-link-missing"));
            }
            if self.converted_posting_target.trim().is_empty() {
                return Some(crate::tr!("posting-target-missing"));
            }
            conversion.ledger_postings.push(common::proto::kompress::table_definition::LedgerPostingDefinition {
                link_column: link.into(),
                target_column: self.converted_posting_target.trim().into(),
                direction: common::proto::kompress::table_definition::LedgerPostingDirection::Add.into(),
                ..Default::default()
            });
        }
        let ledger_postings = if self.posting_enabled() {
            let link = self.posting_link_input.trim();
            if !self.link_columns().any(|column| column.name == link) {
                return Some(crate::tr!("posting-link-missing"));
            }
            if self.posting_target_input.trim().is_empty() {
                return Some(crate::tr!("posting-target-missing"));
            }
            let date_column = if self.posting_needs_date() {
                if !self.required_dates().any(|column| column.name == self.posting_date_input) {
                    return Some(crate::tr!("posting-date-required"));
                }
                self.posting_date_input.clone()
            } else {
                String::new()
            };
            vec![common::proto::kompress::table_definition::LedgerPostingDefinition {
                link_column: link.to_string(),
                target_column: self.posting_target_input.trim().to_string(),
                date_column,
                direction: 0,
            }]
        } else {
            Vec::new()
        };
        let reads_through_link = parsed_type.as_ref().is_some_and(|kind| kind.link_target().is_some())
            || parse_projection_type(&column_type).is_some();
        let link_mode = if reads_through_link {
            match LinkMode::from_label(&self.column_link_mode_input) {
                Some(mode) => mode,
                None => return Some(crate::tr!("link-mode-invalid")),
            }
        } else {
            LinkMode::Lookup
        };
        if let Some((link, _)) = self.projection_source(&column_type)
            && !self.columns.iter().any(|column| column.name == link && column.link_mode.carries(link_mode))
        {
            return Some(crate::tr!("linked-value-mode-needs-copied", "link" => link));
        }
        if let Some(rate) = new_rate {
            self.columns.push(rate);
        }
        if !standalone {
            self.columns.push(ColumnDefinition {
                link_mode,
                name: column_name.clone(),
                data_type: column_type.clone(),
                indexed: !compound
                    && self
                        .column_indexing_input
                        .trim()
                        .eq_ignore_ascii_case("yes"),
                quantity_ledger,
                money_mode: if is_money
                    && self
                        .column_rounding_input
                        .trim()
                        .eq_ignore_ascii_case("half-up")
                {
                    MoneyMode::Rounded
                } else {
                    MoneyMode::Exact
                },
                currency,
                selected: false,
                required: parsed_type == Some(FieldType::Date) && self.column_required_input == "yes",
                overridable: self.overridable_available() && self.column_overridable_input == "yes",
                conversion,
                exchange_rate: None,
                ledger_postings,
            });
        }

        self.column_required_input = "no".to_string();
        self.posting_link_input.clear();
        self.posting_target_input.clear();
        self.posting_date_input.clear();
        self.column_convert_input = "no".to_string();
        self.conversion_target_input.clear();
        self.conversion_name_input.clear();
        self.conversion_date_input.clear();
        self.rate_column_input.clear();
        self.owner_rate_input.clear();
        self.converted_posting_link.clear();
        self.converted_posting_target.clear();
        self.column_name_input.clear();
        self.column_type_input.clear();
        self.column_link_mode_input = LinkMode::Lookup.label().to_string();
        self.column_overridable_input = "no".to_string();
        self.temporal_type_input.clear();
        self.gtin_type_input.clear();
        self.column_indexing_input = "no".to_string();
        self.column_quantity_ledger_input = "no".to_string();
        self.column_rounding_input = "none".to_string();
        self.column_currency_input = if self.creating_new_profile {
            self.accounting_currency.clone()
        } else {
            String::new()
        };
        self.has_unsaved_changes = true;

        Some(crate::tr!("status-column-added", "column" => column_name.clone()))
    }

    /// Toggles the `[*]` deletion mark on the column at `index`.
    pub fn toggle_column_selected(&mut self, index: usize) {
        if let Some(column) = self.columns.get_mut(index) {
            column.selected = !column.selected;
        }
    }

    /// Removes every column marked with `[*]`.
    ///
    /// Returns `Ok` with a summary message, or `Err` with a hint when no
    /// column is currently marked.
    pub fn delete_selected_columns(&mut self) -> Result<String, String> {
        let selected_count = self.columns.iter().filter(|column| column.selected).count();
        if selected_count == 0 {
            return Err(crate::tr!("error-no-columns-marked"));
        }

        let deleted_names = self
            .columns
            .iter()
            .filter(|column| column.selected)
            .map(|column| column.name.clone())
            .collect::<Vec<_>>();
        if self.columns.iter().any(|column| !column.selected && column.conversion.as_ref()
            .is_some_and(|conversion| deleted_names.contains(&conversion.rate_column))) {
            return Err(crate::tr!("conversion-rate-in-use"));
        }
        if self.columns.iter().any(|column| !column.selected && column.exchange_rate.as_ref()
            .is_some_and(|rate| deleted_names.contains(&rate.date_column))) {
            return Err(crate::tr!("conversion-date-in-use"));
        }
        if deleted_names.iter().any(|name| name == self.owner_link_input.trim()) {
            return Err(crate::tr!("conversion-owner-required"));
        }
        if self.columns.iter().any(|column| !column.selected && column.ledger_postings.iter()
            .chain(column.conversion.iter().flat_map(|conversion| &conversion.ledger_postings))
            .any(|posting| deleted_names.contains(&posting.link_column)
                || deleted_names.contains(&posting.date_column))) {
            return Err(crate::tr!("posting-column-in-use"));
        }
        self.columns.retain(|column| !column.selected);
        self.row_display_columns
            .retain(|display| !deleted_names.contains(display));
        self.has_unsaved_changes = true;

        Ok(crate::tr!("status-columns-deleted", "count" => selected_count as i64))
    }

    /// Records the tables the target profile offers as link targets. A table
    /// cannot link to itself, so its own name is never among them.
    pub fn set_available_relation_tables(&mut self, table_names: Vec<String>) {
        self.relation_tables = table_names
            .into_iter()
            .filter(|table_name| table_name != &self.table_name)
            .collect();
    }

    /// Profile name to validate and persist: the typed input while creating a
    /// new profile, otherwise the existing profile this table belongs to.
    ///
    /// `profile_name` itself is intentionally never overwritten while the page
    /// is open — it is the stable identity the buffer/router uses to keep this
    /// page alive instead of rebuilding it from scratch.
    pub fn effective_profile_name(&self) -> String {
        if self.creating_new_profile {
            self.profile_name_input.trim().to_string()
        } else {
            self.profile_name.clone()
        }
    }

    /// Whether the chosen table name collides with a table that already
    /// exists in the target profile. Always false for a brand-new profile,
    /// which has no tables yet.
    pub fn table_name_conflicts(&self) -> bool {
        !self.table_name.is_empty()
            && self
                .existing_profile_tables
                .iter()
                .any(|name| name == &self.table_name)
    }

    pub fn selected_index_names(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|column| column.indexed)
            .map(|column| column.name.clone())
            .collect()
    }

    pub fn has_accounting(&self) -> bool {
        self.columns
            .iter()
            .any(|column| FieldType::parse(&column.data_type).is_ok_and(|kind| {
                kind == FieldType::Accounting(AccountingField::Accounting)
            }))
    }

    pub fn money_column_mut(&mut self, money_index: usize) -> Option<&mut ColumnDefinition> {
        self.columns
            .iter_mut()
            .filter(|column| {
                FieldType::parse(&column.data_type).is_ok_and(|kind| {
                    kind.is_money() || kind == FieldType::Accounting(AccountingField::Accounting)
                })
            })
            .nth(money_index)
    }

    /// System columns shown ahead of the user's own in the preview: `id` and
    /// `deleted`. Links are ordinary columns and sit among the rest.
    pub fn preview_user_column_offset(&self) -> usize {
        2
    }

    pub fn row_display_candidate_count(&self) -> usize {
        1 + self.columns.len()
    }

    /// Position of `column` among the display columns, counting from 1.
    pub fn row_display_position(&self, column: &str) -> Option<usize> {
        self.row_display_columns
            .iter()
            .position(|display| display == column)
            .map(|index| index + 1)
    }

    /// Adds or removes one display-column candidate.
    ///
    /// Index 0 is `id`, which is not a display column of its own: choosing it
    /// clears the list, since an empty list already means "identified by id".
    /// Any other index toggles that column, appending so the order columns were
    /// chosen in is the order they are shown in.
    pub fn toggle_row_display_candidate(&mut self, index: usize) {
        if index == 0 {
            self.row_display_columns.clear();
            self.has_unsaved_changes = true;
            return;
        }

        let Some(column) = self
            .columns
            .get(index - 1)
            .map(|column| column.name.clone())
        else {
            return;
        };
        match self
            .row_display_columns
            .iter()
            .position(|display| *display == column)
        {
            Some(position) => {
                self.row_display_columns.remove(position);
            }
            None => self.row_display_columns.push(column),
        }
        self.has_unsaved_changes = true;
    }
}

pub fn parse_projection_type(field_type: &str) -> Option<(String, String)> {
    let value = field_type.trim().to_ascii_lowercase();
    let inner = value.strip_prefix("from(")?.strip_suffix(')')?;
    let (link, source) = inner.split_once('.')?;
    (!link.is_empty() && !source.is_empty()).then(|| (link.to_string(), source.to_string()))
}

include!("data/provider.rs");
#[cfg(test)]
include!("data_tests.rs");
