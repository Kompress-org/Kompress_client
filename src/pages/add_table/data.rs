use common::proto::komp_ac::table_definition::{
    ColumnTypeSpelling, list_column_types_response::ColumnType,
};
use ratatui::widgets::TableState;
use tui_pages::canvas::{
    DataProvider, FieldVisibility, FieldVisibilityContext, SuggestionItem, SuggestionTrigger,
};
const COLUMN_TYPE_DISPLAY_ORDER: &[&str] = &[
    "text",
    "boolean",
    "money",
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

fn column_type_suggestions_sync(
    query: &str,
    available_column_types: &[ColumnType],
    fixed_decimal_enabled: bool,
) -> Vec<SuggestionItem> {
    let query = query.to_lowercase();
    let mut seen = std::collections::HashSet::new();
    let mut suggestions = available_column_types
        .iter()
        .filter(|column_type| {
            column_type.declarable
                && (column_type.spelling() == ColumnTypeSpelling::Bare
                    || (fixed_decimal_enabled
                        && column_type.spelling() == ColumnTypeSpelling::Decimal))
        })
        .filter_map(|column_type| {
            let value = if column_type.spelling() == ColumnTypeSpelling::Decimal {
                "decimal(p,s)"
            } else if column_type.group.is_empty() {
                column_type.name.as_str()
            } else {
                column_type.group.as_str()
            };
            seen.insert(value.to_string()).then_some(value)
        })
        .filter(|value| {
            query.is_empty()
                || value.to_lowercase().starts_with(&query)
                || (*value == "numeric" && "decimal".starts_with(&query))
                || (*value == "decimal(p,s)" && "fixed-scale decimal".starts_with(&query))
        })
        .map(|value| SuggestionItem {
            display_text: match value {
                "numeric" => "decimal — exact (recommended)".to_string(),
                "decimal(p,s)" => "fixed-scale decimal(p,s) — advanced".to_string(),
                _ => value.to_string(),
            },
            value_to_store: value.to_string(),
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

fn currency_suggestions(query: &str) -> Vec<SuggestionItem> {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDefinition {
    pub name: String,
    pub data_type: String,
    pub indexed: bool,
    pub quantity_ledger: bool,
    pub money_mode: MoneyMode,
    pub currency: String,
    /// Transient UI flag: column is marked with `[*]` for deletion.
    pub selected: bool,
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
    pub rate_source_id: String,
    /// Comma-separated ISO codes enabled when a profile is created.
    pub initial_foreign_currencies: String,
    pub column_currency_input: String,
    pub column_name_input: String,
    pub column_type_input: String,
    pub temporal_type_input: String,
    pub gtin_type_input: String,
    pub column_indexing_input: String,
    pub column_quantity_ledger_input: String,
    pub column_rounding_input: String,
    /// The fixed-scale decimal syntax is deliberately hidden until this is
    /// enabled. Ordinary exact decimals use the bare `numeric` type.
    pub fixed_decimal_input: String,
    pub columns: Vec<ColumnDefinition>,
    /// Tables in the target profile, offered as `link(...)` targets when a
    /// column type is chosen.
    pub relation_tables: Vec<String>,
    pub step: AddTableStep,
    pub relations_loaded_for_profile: Option<String>,
    pub focused_column_index: Option<usize>,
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
            rate_source_id: String::new(),
            initial_foreign_currencies: String::new(),
            column_currency_input: String::new(),
            column_name_input: String::new(),
            column_type_input: String::new(),
            temporal_type_input: String::new(),
            gtin_type_input: String::new(),
            column_indexing_input: "no".to_string(),
            column_quantity_ledger_input: "no".to_string(),
            column_rounding_input: "none".to_string(),
            fixed_decimal_input: "no".to_string(),
            columns: Vec::new(),
            relation_tables: Vec::new(),
            step: AddTableStep::Columns,
            relations_loaded_for_profile: None,
            focused_column_index: None,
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
    const FIELD_COUNT: usize = 15;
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
    const FIXED_DECIMAL_FIELD_INDEX: usize = 12;
    const RATE_SOURCE_FIELD_INDEX: usize = 13;
    const INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX: usize = 14;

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
        self.column_type_input.trim().eq_ignore_ascii_case("money")
            || self
                .column_type_input
                .trim()
                .eq_ignore_ascii_case("accounting")
    }

    fn is_temporal_column_input(&self) -> bool {
        self.column_type_input
            .trim()
            .eq_ignore_ascii_case("temporal")
    }

    fn is_gtin_column_input(&self) -> bool {
        self.column_type_input.trim().eq_ignore_ascii_case("gtin")
    }

    pub fn fixed_decimal_enabled(&self) -> bool {
        self.fixed_decimal_input.trim().eq_ignore_ascii_case("yes")
    }

    fn canonical_column_type_input(&self) -> Option<String> {
        let column_type = self.column_type_input.trim().to_ascii_lowercase();
        match column_type.as_str() {
            "temporal" => {
                let temporal_type = self.temporal_type_input.trim().to_ascii_lowercase();
                self.available_column_types
                    .iter()
                    .any(|entry| {
                        entry.declarable && entry.group == "temporal" && entry.name == temporal_type
                    })
                    .then_some(temporal_type)
            }
            "gtin" => {
                let gtin_type = self.gtin_type_input.trim();
                let canonical = format!("gtin_{}", gtin_type);
                self.available_column_types
                    .iter()
                    .any(|entry| {
                        entry.declarable && entry.group == "gtin" && entry.name == canonical
                    })
                    .then_some(canonical)
            }
            "" => None,
            _ => Some(column_type),
        }
    }

    pub fn supports_column_type(&self, field_type: &str) -> bool {
        let normalized = field_type.trim().to_ascii_lowercase();
        if let Some(arguments) = normalized
            .strip_prefix("decimal(")
            .and_then(|value| value.strip_suffix(')'))
        {
            let valid_arguments = arguments.split_once(',').is_some_and(|(precision, scale)| {
                let precision = precision.trim();
                let scale = scale.trim();
                let canonical = |value: &str| {
                    !value.is_empty()
                        && value.bytes().all(|byte| byte.is_ascii_digit())
                        && (value == "0" || !value.starts_with('0'))
                };
                canonical(precision)
                    && canonical(scale)
                    && precision.parse::<u32>().is_ok_and(|precision| precision >= 1)
                    && scale
                        .parse::<u32>()
                        .is_ok_and(|scale| scale <= precision.parse::<u32>().unwrap_or(0))
            });
            return self.fixed_decimal_enabled()
                && valid_arguments
                && self.available_column_types.iter().any(|entry| {
                    entry.declarable
                        && entry.spelling() == ColumnTypeSpelling::Decimal
                        && entry.name.eq_ignore_ascii_case("decimal")
                });
        }
        if let Some(target) = normalized
            .strip_prefix("link(")
            .and_then(|value| value.strip_suffix(')'))
        {
            return self.relation_tables.iter().any(|table| table == target);
        }
        if let Some((link, source)) = parse_projection_type(&normalized) {
            return !source.is_empty()
                && self.columns.iter().any(|column| {
                    column.name == link
                        && column.data_type.to_ascii_lowercase().starts_with("link(")
                });
        }
        self.available_column_types.iter().any(|entry| {
            entry.declarable
                && entry.spelling() == ColumnTypeSpelling::Bare
                && entry.name.eq_ignore_ascii_case(field_type)
        })
    }

    fn column_type_is_compound(&self, field_type: &str) -> bool {
        self.available_column_types
            .iter()
            .any(|entry| entry.compound && entry.name.eq_ignore_ascii_case(field_type))
    }

    /// Whether the given canvas field is the editable Profile-name field.
    fn is_profile_name_field(&self, field_index: usize) -> bool {
        self.creating_new_profile && field_index == Self::PROFILE_NAME_FIELD_INDEX
    }

    pub fn add_column_from_inputs(&mut self) -> Option<String> {
        let Some(column_type) = self.canonical_column_type_input() else {
            return Some(crate::tr!("error-both-name-type-required"));
        };
        let compound = self.column_type_is_compound(&column_type);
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
        let normalized_type = column_type.to_ascii_lowercase();
        if quantity_ledger
            && !matches!(normalized_type.as_str(), "int" | "bigint" | "money")
            && !(normalized_type.starts_with("decimal(") && normalized_type.ends_with(')'))
        {
            return Some(
                "Quantity-ledger columns must use INT, BIGINT, DECIMAL, or MONEY".to_string(),
            );
        }

        let is_money = column_type.eq_ignore_ascii_case("money")
            || column_type.eq_ignore_ascii_case("accounting");
        let currency = if is_money {
            let currency = self.column_currency_input.trim().to_ascii_uppercase();
            if rusty_money::iso::find(&currency).is_none() {
                return Some("Currency must be a three-letter ISO-4217 code".to_string());
            }
            currency
        } else {
            String::new()
        };
        self.columns.push(ColumnDefinition {
            name: column_name.clone(),
            data_type: column_type.clone(),
            indexed: !compound
                && self
                    .column_indexing_input
                    .trim()
                    .eq_ignore_ascii_case("yes"),
            quantity_ledger,
            money_mode: if (column_type.eq_ignore_ascii_case("money")
                || column_type.eq_ignore_ascii_case("accounting"))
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
        });

        self.column_name_input.clear();
        self.column_type_input.clear();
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
        self.columns.retain(|column| !column.selected);
        self.row_display_columns
            .retain(|display| !deleted_names.contains(display));
        self.has_unsaved_changes = true;

        let next_selection = if self.columns.is_empty() {
            None
        } else {
            Some(
                self.focused_column_index
                    .unwrap_or(0)
                    .min(self.columns.len() - 1),
            )
        };
        self.column_table_state.select(next_selection);
        self.focused_column_index = next_selection;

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
            .any(|column| column.data_type.eq_ignore_ascii_case("accounting"))
    }

    pub fn money_column_mut(&mut self, money_index: usize) -> Option<&mut ColumnDefinition> {
        self.columns
            .iter_mut()
            .filter(|column| {
                column.data_type.eq_ignore_ascii_case("money")
                    || column.data_type.eq_ignore_ascii_case("accounting")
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

impl DataProvider for AddTableState {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            Self::SCOPE_FIELD_INDEX => "Scope",
            Self::PROFILE_NAME_FIELD_INDEX => "Profile name",
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => "Accounting currency",
            Self::TABLE_NAME_FIELD_INDEX => "Table name",
            Self::COLUMN_NAME_FIELD_INDEX => "Column name",
            Self::COLUMN_TYPE_FIELD_INDEX => "Column type",
            Self::TEMPORAL_TYPE_FIELD_INDEX => "Temporal type",
            Self::GTIN_TYPE_FIELD_INDEX => "GTIN type",
            Self::COLUMN_INDEXING_FIELD_INDEX => "Indexing",
            Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX => "Quantity ledger",
            Self::COLUMN_ROUNDING_FIELD_INDEX => "Rounding",
            Self::COLUMN_CURRENCY_FIELD_INDEX => "Currency",
            Self::FIXED_DECIMAL_FIELD_INDEX => "Advanced fixed scale",
            Self::RATE_SOURCE_FIELD_INDEX => "Rate source",
            Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => "Initial foreign currencies",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::SCOPE_FIELD_INDEX => &self.scope_input,
            Self::PROFILE_NAME_FIELD_INDEX => &self.profile_name_input,
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => &self.accounting_currency,
            Self::TABLE_NAME_FIELD_INDEX => &self.table_name,
            Self::COLUMN_NAME_FIELD_INDEX => &self.column_name_input,
            Self::COLUMN_TYPE_FIELD_INDEX => &self.column_type_input,
            Self::TEMPORAL_TYPE_FIELD_INDEX => &self.temporal_type_input,
            Self::GTIN_TYPE_FIELD_INDEX => &self.gtin_type_input,
            Self::COLUMN_INDEXING_FIELD_INDEX => &self.column_indexing_input,
            Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX => &self.column_quantity_ledger_input,
            Self::COLUMN_ROUNDING_FIELD_INDEX => &self.column_rounding_input,
            Self::COLUMN_CURRENCY_FIELD_INDEX => &self.column_currency_input,
            Self::FIXED_DECIMAL_FIELD_INDEX => &self.fixed_decimal_input,
            Self::RATE_SOURCE_FIELD_INDEX => &self.rate_source_id,
            Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => &self.initial_foreign_currencies,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            Self::SCOPE_FIELD_INDEX => self.scope_input = value,
            Self::PROFILE_NAME_FIELD_INDEX => self.profile_name_input = value,
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => self.accounting_currency = value,
            Self::TABLE_NAME_FIELD_INDEX => self.table_name = value,
            Self::COLUMN_NAME_FIELD_INDEX => self.column_name_input = value,
            Self::COLUMN_TYPE_FIELD_INDEX => {
                self.column_type_input = value;
                if !self.is_temporal_column_input() {
                    self.temporal_type_input.clear();
                }
                if !self.is_gtin_column_input() {
                    self.gtin_type_input.clear();
                }
            }
            Self::TEMPORAL_TYPE_FIELD_INDEX => self.temporal_type_input = value,
            Self::GTIN_TYPE_FIELD_INDEX => self.gtin_type_input = value,
            Self::COLUMN_INDEXING_FIELD_INDEX => self.column_indexing_input = value,
            Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX => self.column_quantity_ledger_input = value,
            Self::COLUMN_ROUNDING_FIELD_INDEX => self.column_rounding_input = value,
            Self::COLUMN_CURRENCY_FIELD_INDEX => self.column_currency_input = value,
            Self::FIXED_DECIMAL_FIELD_INDEX => {
                self.fixed_decimal_input = value;
                if !self.fixed_decimal_enabled()
                    && self.column_type_input.trim().to_ascii_lowercase().starts_with("decimal(")
                {
                    self.column_type_input.clear();
                }
            }
            Self::RATE_SOURCE_FIELD_INDEX => self.rate_source_id = value,
            Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => self.initial_foreign_currencies = value,
            _ => return,
        }

        self.has_unsaved_changes = true;
    }

    fn field_visibility(
        &self,
        field_index: usize,
        _context: FieldVisibilityContext,
    ) -> FieldVisibility {
        match field_index {
            Self::PROFILE_NAME_FIELD_INDEX => {
                FieldVisibility::when(self.creating_new_profile && !self.is_global())
            }
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX
            | Self::RATE_SOURCE_FIELD_INDEX
            | Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => {
                FieldVisibility::when(self.creating_new_profile && !self.is_global())
            }
            Self::TEMPORAL_TYPE_FIELD_INDEX => {
                FieldVisibility::when(self.is_temporal_column_input())
            }
            Self::GTIN_TYPE_FIELD_INDEX => FieldVisibility::when(self.is_gtin_column_input()),
            Self::COLUMN_ROUNDING_FIELD_INDEX | Self::COLUMN_CURRENCY_FIELD_INDEX => {
                FieldVisibility::when(self.is_money_column_input())
            }
            _ => FieldVisibility::Visible,
        }
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        field_index == Self::SCOPE_FIELD_INDEX
            || self.is_profile_name_field(field_index)
            || (self.creating_new_profile && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX)
            || (self.creating_new_profile && field_index == Self::RATE_SOURCE_FIELD_INDEX)
            || (self.is_money_column_input() && field_index == Self::COLUMN_CURRENCY_FIELD_INDEX)
            || field_index == Self::COLUMN_TYPE_FIELD_INDEX
            || (self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX)
            || (self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX)
            || field_index == Self::COLUMN_INDEXING_FIELD_INDEX
            || field_index == Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX
            || field_index == Self::FIXED_DECIMAL_FIELD_INDEX
            || (self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX)
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if field_index == Self::SCOPE_FIELD_INDEX
            || self.is_profile_name_field(field_index)
            || (self.creating_new_profile && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX)
            || (self.creating_new_profile && field_index == Self::RATE_SOURCE_FIELD_INDEX)
            || (self.is_money_column_input() && field_index == Self::COLUMN_CURRENCY_FIELD_INDEX)
            || field_index == Self::COLUMN_TYPE_FIELD_INDEX
            || (self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX)
            || (self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX)
            || field_index == Self::COLUMN_INDEXING_FIELD_INDEX
            || field_index == Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX
            || field_index == Self::FIXED_DECIMAL_FIELD_INDEX
            || (self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX)
        {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        if field_index == Self::SCOPE_FIELD_INDEX {
            fixed_suggestions(query, &["profile", "global"])
        } else if self.is_profile_name_field(field_index) {
            profile_name_suggestions(query, &self.available_profiles)
        } else if self.creating_new_profile && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX
        {
            currency_suggestions(query)
        } else if self.is_money_column_input() && field_index == Self::COLUMN_CURRENCY_FIELD_INDEX {
            currency_suggestions(query)
        } else if field_index == Self::COLUMN_TYPE_FIELD_INDEX {
            let mut suggestions = column_type_suggestions_sync(
                query,
                &self.available_column_types,
                self.fixed_decimal_enabled(),
            );
            let needle = query.to_ascii_lowercase();
            suggestions.extend(self.relation_tables.iter().filter_map(|table| {
                let value = format!("link({table})");
                (needle.is_empty() || value.starts_with(&needle)).then(|| SuggestionItem {
                    display_text: value.clone(),
                    value_to_store: value,
                })
            }));
            suggestions.extend(self.columns.iter().filter_map(|column| {
                column
                    .data_type
                    .to_ascii_lowercase()
                    .starts_with("link(")
                    .then(|| {
                        let value = format!("from({}.)", column.name);
                        SuggestionItem {
                            display_text: format!("from({}.<column>)", column.name),
                            value_to_store: value,
                        }
                    })
                    .filter(|suggestion| {
                        needle.is_empty() || suggestion.value_to_store.starts_with(&needle)
                    })
            }));
            suggestions
        } else if self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX
        {
            grouped_type_suggestions(query, "temporal", &self.available_column_types)
        } else if self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX {
            grouped_type_suggestions(query, "gtin", &self.available_column_types)
        } else if field_index == Self::COLUMN_INDEXING_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if field_index == Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if field_index == Self::FIXED_DECIMAL_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX {
            fixed_suggestions(query, ROUNDING_VALUES)
        } else {
            Vec::new()
        }
    }
}

fn fixed_suggestions(query: &str, values: &[&str]) -> Vec<SuggestionItem> {
    let query = query.to_ascii_lowercase();
    values
        .iter()
        .filter(|value| query.is_empty() || value.starts_with(&query))
        .map(|value| SuggestionItem {
            display_text: (*value).to_string(),
            value_to_store: (*value).to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column_type(name: &str, group: &str) -> ColumnType {
        ColumnType {
            name: name.to_string(),
            sql_type: String::new(),
            declarable: true,
            compound: name == "accounting",
            spelling: ColumnTypeSpelling::Bare.into(),
            requires_currency: matches!(name, "money" | "accounting"),
            creation_only: matches!(name, "account" | "accounting"),
            allows_quantity_ledger: matches!(name, "int" | "bigint" | "money"),
            group: group.to_string(),
            generated_columns: Vec::new(),
        }
    }

    fn server_column_types() -> Vec<ColumnType> {
        vec![
            column_type("account", ""),
            column_type("accounting", ""),
            column_type("bigint", ""),
            column_type("date", "temporal"),
            ColumnType {
                name: "decimal".to_string(),
                spelling: ColumnTypeSpelling::Decimal.into(),
                ..column_type("decimal", "")
            },
            column_type("duration", ""),
            column_type("gtin_8", "gtin"),
            column_type("gtin_12", "gtin"),
            column_type("gtin_13", "gtin"),
            column_type("gtin_14", "gtin"),
            column_type("instant", "temporal"),
            column_type("numeric", ""),
            column_type("raw_datetime", "temporal"),
            column_type("text", ""),
            column_type("time", "temporal"),
            ColumnType {
                name: "phone_extension".to_string(),
                declarable: false,
                ..column_type("phone_extension", "")
            },
        ]
    }

    #[test]
    fn profile_suggestions_require_more_than_two_chars() {
        let profiles = vec!["billing".to_string(), "bookkeeping".to_string()];
        assert!(profile_name_suggestions("bi", &profiles).is_empty());

        let hits = profile_name_suggestions("bil", &profiles);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].value_to_store, "billing");
    }

    #[test]
    fn money_column_input_adds_rounding_field() {
        let mut state = AddTableState::default();
        assert_eq!(state.field_count(), 12);
        assert_eq!(state.input_field_count(), 6);
        assert_eq!(state.field_name(10), "Indexing");
        assert_eq!(state.field_value(10), "no");
        assert_eq!(state.field_name(11), "Quantity ledger");
        assert_eq!(state.field_value(11), "no");
        assert_eq!(
            state.field_visibility(8, FieldVisibilityContext::new(None)),
            FieldVisibility::Hidden
        );

        state.column_type_input = "money".to_string();

        assert_eq!(state.field_count(), 12);
        assert_eq!(state.input_field_count(), 8);
        assert_eq!(state.field_name(8), "Rounding");
        assert_eq!(state.field_value(8), "none");
        assert_eq!(state.field_name(9), "Currency");
        assert_eq!(state.field_value(9), "EUR");
        assert_eq!(state.field_name(10), "Indexing");
        assert_eq!(state.field_name(11), "Quantity ledger");
    }

    #[test]
    fn temporal_input_adds_subtype_field_and_stores_canonical_type() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        state.column_name_input = "occurred_at".to_string();
        state.set_field_value(5, "temporal".to_string());

        assert_eq!(state.input_field_count(), 7);
        assert_eq!(state.field_name(6), "Temporal type");
        assert_eq!(
            state.field_visibility(6, FieldVisibilityContext::new(None)),
            FieldVisibility::Visible
        );

        for temporal_type in ["date", "time", "instant", "raw_datetime"] {
            state.set_field_value(6, temporal_type.to_string());
            assert_eq!(
                state.canonical_column_type_input().as_deref(),
                Some(temporal_type)
            );
        }

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].data_type, "raw_datetime");
        assert!(state.temporal_type_input.is_empty());
    }

    #[test]
    fn gtin_input_adds_subtype_field_and_stores_canonical_type() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        state.column_name_input = "barcode".to_string();
        state.set_field_value(5, "gtin".to_string());

        assert_eq!(state.input_field_count(), 7);
        assert_eq!(state.field_name(7), "GTIN type");

        for (gtin_type, canonical_type) in [
            ("8", "gtin_8"),
            ("12", "gtin_12"),
            ("13", "gtin_13"),
            ("14", "gtin_14"),
        ] {
            state.set_field_value(7, gtin_type.to_string());
            assert_eq!(
                state.canonical_column_type_input().as_deref(),
                Some(canonical_type)
            );
        }

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].data_type, "gtin_14");
        assert!(state.gtin_type_input.is_empty());
    }

    #[test]
    fn column_type_suggestions_only_offer_supported_ui_categories() {
        let available = server_column_types();
        let values = column_type_suggestions_sync("", &available, false)
            .into_iter()
            .map(|suggestion| suggestion.value_to_store)
            .collect::<Vec<_>>();

        assert!(values.contains(&"temporal".to_string()));
        assert!(values.contains(&"gtin".to_string()));
        assert!(!values.contains(&"timestamptz".to_string()));
        assert!(!values.iter().any(|value| value.starts_with("decimal")));
        assert!(!values.contains(&"phone_extension".to_string()));
        assert_eq!(
            values,
            [
                "text",
                "account",
                "accounting",
                "temporal",
                "gtin",
                "bigint",
                "duration",
                "numeric",
            ]
        );

        let exact = column_type_suggestions_sync("", &available, false)
            .into_iter()
            .find(|suggestion| suggestion.value_to_store == "numeric")
            .unwrap();
        assert_eq!(exact.display_text, "decimal — exact (recommended)");
    }

    #[test]
    fn fixed_decimal_requires_explicit_activation() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();

        assert!(!state.supports_column_type("decimal(12,3)"));
        assert!(
            !column_type_suggestions_sync("", &state.available_column_types, false)
                .iter()
                .any(|item| item.value_to_store.starts_with("decimal("))
        );

        state.fixed_decimal_input = "yes".to_string();
        assert!(state.supports_column_type("decimal(12,3)"));
        assert!(!state.supports_column_type("decimal(3,4)"));
        assert!(
            column_type_suggestions_sync("", &state.available_column_types, true)
                .iter()
                .any(|item| item.value_to_store == "decimal(p,s)")
        );
    }

    #[test]
    fn money_inputs_set_new_column_behavior() {
        let mut state = AddTableState::default();
        state.column_name_input = "amount".to_string();
        state.column_type_input = "money".to_string();
        state.column_rounding_input = "half-up".to_string();

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].money_mode, MoneyMode::Rounded);
        assert_eq!(state.columns[0].currency, "EUR");
        assert_eq!(state.column_rounding_input, "none");
        assert_eq!(state.column_currency_input, "EUR");
    }

    #[test]
    fn accounting_needs_no_manual_relation_configuration() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        state.column_type_input = "accounting".to_string();

        state.add_column_from_inputs();

        assert!(state.has_accounting());
        assert!(state.relation_tables.is_empty());
    }

    #[test]
    fn indexing_input_marks_new_column_as_indexed() {
        let mut state = AddTableState::default();
        state.column_name_input = "reference".to_string();
        state.column_type_input = "text".to_string();
        state.column_indexing_input = "yes".to_string();

        state.add_column_from_inputs();

        assert!(state.columns[0].indexed);
        assert_eq!(state.column_indexing_input, "no");
    }

    #[test]
    fn quantity_ledger_input_marks_new_column() {
        let mut state = AddTableState::default();
        state.column_name_input = "stock".to_string();
        state.column_type_input = "int".to_string();
        state.column_quantity_ledger_input = "yes".to_string();

        state.add_column_from_inputs();

        assert!(state.columns[0].quantity_ledger);
        assert_eq!(state.column_quantity_ledger_input, "no");
    }

    fn state_with_columns(names: &[&str]) -> AddTableState {
        let mut state = AddTableState::default();
        for name in names {
            state.column_name_input = (*name).to_string();
            state.column_type_input = "text".to_string();
            state.add_column_from_inputs();
        }
        state
    }

    #[test]
    fn row_display_columns_default_to_none_and_select_a_user_column() {
        let mut state = state_with_columns(&["name"]);

        assert!(state.row_display_columns.is_empty());
        assert_eq!(state.row_display_candidate_count(), 2);

        state.toggle_row_display_candidate(1);

        assert_eq!(state.row_display_columns, ["name"]);
    }

    #[test]
    fn selecting_a_second_display_column_keeps_both_in_selection_order() {
        let mut state = state_with_columns(&["name", "ico"]);

        // Two rows named "Acme" are only told apart by a second column.
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);

        assert_eq!(state.row_display_columns, ["name", "ico"]);
        assert_eq!(state.row_display_position("name"), Some(1));
        assert_eq!(state.row_display_position("ico"), Some(2));
    }

    #[test]
    fn toggling_a_chosen_display_column_removes_it_and_renumbers_the_rest() {
        let mut state = state_with_columns(&["name", "ico"]);
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);

        state.toggle_row_display_candidate(1);

        assert_eq!(state.row_display_columns, ["ico"]);
        assert_eq!(state.row_display_position("ico"), Some(1));
    }

    #[test]
    fn choosing_id_clears_the_display_columns() {
        let mut state = state_with_columns(&["name", "ico"]);
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);

        state.toggle_row_display_candidate(0);

        assert!(state.row_display_columns.is_empty());
    }

    #[test]
    fn deleting_a_display_column_drops_it_and_leaves_the_others() {
        let mut state = state_with_columns(&["name", "ico"]);
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);
        state.toggle_column_selected(0);

        state.delete_selected_columns().unwrap();

        assert_eq!(state.row_display_columns, ["ico"]);
    }

    #[test]
    fn deleting_every_display_column_leaves_rows_identified_by_id() {
        let mut state = state_with_columns(&["name"]);
        state.toggle_row_display_candidate(1);
        state.toggle_column_selected(0);

        state.delete_selected_columns().unwrap();

        assert!(state.row_display_columns.is_empty());
    }

    #[test]
    fn currency_suggestions_prioritize_eur_czk_and_usd() {
        let suggestions = currency_suggestions("");
        let codes = suggestions
            .iter()
            .take(3)
            .map(|suggestion| suggestion.value_to_store.as_str())
            .collect::<Vec<_>>();

        assert_eq!(codes, vec!["EUR", "CZK", "USD"]);
        assert!(suggestions.iter().any(|suggestion| {
            suggestion.value_to_store == "GBP" && suggestion.display_text.contains("Pound")
        }));
    }

    #[test]
    fn linked_projection_type_names_a_draft_link_and_source_column() {
        assert_eq!(
            parse_projection_type("from(customer.name)"),
            Some(("customer".to_string(), "name".to_string()))
        );
        assert_eq!(parse_projection_type("from(customer)"), None);

        let mut state = AddTableState::default();
        state.relation_tables.push("customers".to_string());
        assert!(state.supports_column_type("link(customers)"));
        state.columns.push(ColumnDefinition {
            name: "customer".to_string(),
            data_type: "link(customers)".to_string(),
            indexed: false,
            quantity_ledger: false,
            money_mode: MoneyMode::Exact,
            currency: String::new(),
            selected: false,
        });
        assert!(state.supports_column_type("from(customer.name)"));
        assert!(!state.supports_column_type("from(supplier.name)"));
    }
}
