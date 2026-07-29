use ratatui::widgets::TableState;
use tui_pages::canvas::{
    DataProvider, FieldVisibility, FieldVisibilityContext, SuggestionItem, SuggestionTrigger,
};

const COLUMN_TYPES: &[(&str, &str)] = &[
    ("text", "text"),
    ("boolean", "boolean"),
    ("money", "money"),
    ("accounting", "accounting"),
    ("int", "int"),
    ("temporal", "temporal"),
    ("phone", "phone"),
    ("iban", "iban"),
    ("email_address", "email_address"),
    ("credit_card", "credit_card"),
    ("gtin", "gtin"),
    ("bigint", "bigint"),
];

const TEMPORAL_TYPES: &[(&str, &str)] = &[
    ("date", "date"),
    ("time", "time"),
    ("instant", "instant"),
    ("raw_datetime", "raw_datetime"),
];
const GTIN_TYPES: &[&str] = &["8", "12", "13", "14"];
const ROUNDING_VALUES: &[&str] = &["none", "half-up"];
const INDEXING_VALUES: &[&str] = &["no", "yes"];

fn column_type_suggestions_sync(query: &str) -> Vec<SuggestionItem> {
    let query = query.to_lowercase();
    COLUMN_TYPES
        .iter()
        .filter(|(display, value)| {
            query.is_empty()
                || display.to_lowercase().starts_with(&query)
                || value.starts_with(&query)
        })
        .map(|(display, value)| SuggestionItem {
            display_text: (*display).to_string(),
            value_to_store: (*value).to_string(),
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
    pub recompute_on_dependency_change: bool,
    pub money_mode: MoneyMode,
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
pub enum LinkMode {
    None,
    Optional,
    Required,
}

impl LinkMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Optional => "optional",
            Self::Required => "required",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Optional,
            Self::Optional => Self::Required,
            Self::Required => Self::None,
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn is_required(self) -> bool {
        matches!(self, Self::Required)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTableStep {
    Columns,
    Options,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDefinition {
    pub linked_table_name: String,
    pub mode: LinkMode,
}

#[derive(Debug, Clone)]
pub struct AddTableState {
    pub profile_name: String,
    pub profile_name_input: String,
    pub creating_new_profile: bool,
    pub table_name: String,
    /// Columns identifying a row to users, in the order they are shown.
    /// Empty means rows are identified by their id alone.
    pub row_display_columns: Vec<String>,
    pub accounting_currency: String,
    pub account_table_input: String,
    pub account_value_column_input: String,
    pub base_currency: String,
    pub column_name_input: String,
    pub column_type_input: String,
    pub temporal_type_input: String,
    pub gtin_type_input: String,
    pub column_indexing_input: String,
    pub column_recompute_input: String,
    pub column_rounding_input: String,
    pub columns: Vec<ColumnDefinition>,
    pub links: Vec<LinkDefinition>,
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
    /// Table names already defined in the target profile — a new table may
    /// not reuse one of these names.
    pub existing_profile_tables: Vec<String>,
    pub relation_columns: std::collections::HashMap<String, Vec<String>>,
}

impl Default for AddTableState {
    fn default() -> Self {
        Self {
            profile_name: "default".to_string(),
            profile_name_input: String::new(),
            creating_new_profile: false,
            table_name: String::new(),
            row_display_columns: Vec::new(),
            accounting_currency: "EUR".to_string(),
            account_table_input: String::new(),
            account_value_column_input: String::new(),
            base_currency: "EUR".to_string(),
            column_name_input: String::new(),
            column_type_input: String::new(),
            temporal_type_input: String::new(),
            gtin_type_input: String::new(),
            column_indexing_input: "no".to_string(),
            column_recompute_input: "no".to_string(),
            column_rounding_input: "none".to_string(),
            columns: Vec::new(),
            links: Vec::new(),
            step: AddTableStep::Columns,
            relations_loaded_for_profile: None,
            focused_column_index: None,
            column_table_state: TableState::default(),
            preview_table_state: TableState::default(),
            link_table_state: TableState::default(),
            has_unsaved_changes: false,
            available_profiles: Vec::new(),
            profiles_loaded: false,
            existing_profile_tables: Vec::new(),
            relation_columns: std::collections::HashMap::new(),
        }
    }
}

impl AddTableState {
    const FIELD_COUNT: usize = 13;
    const PROFILE_NAME_FIELD_INDEX: usize = 0;
    const ACCOUNTING_CURRENCY_FIELD_INDEX: usize = 1;
    const TABLE_NAME_FIELD_INDEX: usize = 2;
    const COLUMN_NAME_FIELD_INDEX: usize = 3;
    const COLUMN_TYPE_FIELD_INDEX: usize = 4;
    const TEMPORAL_TYPE_FIELD_INDEX: usize = 5;
    const GTIN_TYPE_FIELD_INDEX: usize = 6;
    const COLUMN_ROUNDING_FIELD_INDEX: usize = 7;
    const BASE_CURRENCY_FIELD_INDEX: usize = 8;
    const COLUMN_INDEXING_FIELD_INDEX: usize = 9;
    const COLUMN_RECOMPUTE_FIELD_INDEX: usize = 10;
    const ACCOUNT_TABLE_FIELD_INDEX: usize = 11;
    const ACCOUNT_VALUE_COLUMN_FIELD_INDEX: usize = 12;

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

    fn is_accounting_column_input(&self) -> bool {
        self.column_type_input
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

    fn canonical_column_type_input(&self) -> Option<String> {
        let column_type = self.column_type_input.trim().to_ascii_lowercase();
        match column_type.as_str() {
            "temporal" => {
                let temporal_type = self.temporal_type_input.trim().to_ascii_lowercase();
                TEMPORAL_TYPES
                    .iter()
                    .any(|(_, value)| *value == temporal_type)
                    .then_some(temporal_type)
            }
            "gtin" => {
                let gtin_type = self.gtin_type_input.trim();
                GTIN_TYPES
                    .contains(&gtin_type)
                    .then(|| format!("gtin_{}", gtin_type))
            }
            "" => None,
            _ => Some(column_type),
        }
    }

    /// Whether the given canvas field is the editable Profile-name field.
    fn is_profile_name_field(&self, field_index: usize) -> bool {
        self.creating_new_profile && field_index == Self::PROFILE_NAME_FIELD_INDEX
    }

    pub fn add_column_from_inputs(&mut self) -> Option<String> {
        let Some(column_type) = self.canonical_column_type_input() else {
            return Some(crate::tr!("error-both-name-type-required"));
        };
        let column_name = if column_type.eq_ignore_ascii_case("accounting") {
            "accounting".to_string()
        } else {
            self.column_name_input.trim().to_string()
        };

        if column_name.is_empty() {
            return Some(crate::tr!("error-both-name-type-required"));
        }

        if self.columns.iter().any(|column| column.name == column_name) {
            return Some(crate::tr!("error-column-name-exists"));
        }

        if column_type.eq_ignore_ascii_case("accounting") {
            let account_table = self.account_table_input.trim().to_string();
            let account_value_column = self.account_value_column_input.trim().to_string();
            if account_table.is_empty() || account_value_column.is_empty() {
                return Some(
                    "ACCOUNTING requires an account table and account value column".to_string(),
                );
            }
            if !self
                .relation_columns
                .get(&account_table)
                .is_some_and(|columns| columns.iter().any(|column| column == &account_value_column))
            {
                return Some(format!(
                    "Column '{}' does not exist in account table '{}'",
                    account_value_column, account_table
                ));
            }
            let Some(link) = self
                .links
                .iter_mut()
                .find(|link| link.linked_table_name == account_table)
            else {
                return Some(format!("Account table '{}' is not available", account_table));
            };
            link.mode = LinkMode::Required;
            self.account_table_input = account_table;
            self.account_value_column_input = account_value_column;
        }

        self.columns.push(ColumnDefinition {
            name: column_name.clone(),
            data_type: column_type.clone(),
            indexed: self
                .column_indexing_input
                .trim()
                .eq_ignore_ascii_case("yes"),
            recompute_on_dependency_change: self
                .column_recompute_input
                .trim()
                .eq_ignore_ascii_case("yes"),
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
            selected: false,
        });

        self.column_name_input.clear();
        self.column_type_input.clear();
        self.temporal_type_input.clear();
        self.gtin_type_input.clear();
        self.column_indexing_input = "no".to_string();
        self.column_recompute_input = "no".to_string();
        self.column_rounding_input = "none".to_string();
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
        if deleted_names.iter().any(|name| name == "accounting") {
            self.account_table_input.clear();
            self.account_value_column_input.clear();
        }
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

    pub fn set_available_relation_tables(&mut self, table_names: Vec<String>) {
        let previous_modes = self
            .links
            .iter()
            .map(|link| (link.linked_table_name.clone(), link.mode))
            .collect::<std::collections::HashMap<_, _>>();

        self.links = table_names
            .into_iter()
            .filter(|table_name| table_name != &self.table_name)
            .map(|linked_table_name| LinkDefinition {
                mode: previous_modes
                    .get(&linked_table_name)
                    .copied()
                    .unwrap_or(LinkMode::None),
                linked_table_name,
            })
            .collect();
        if !self
            .links
            .iter()
            .any(|link| link.linked_table_name == self.account_table_input)
        {
            self.account_table_input.clear();
            self.account_value_column_input.clear();
        }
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

    pub fn money_column_count(&self) -> usize {
        self.columns
            .iter()
            .filter(|column| {
                column.data_type.eq_ignore_ascii_case("money")
                    || column.data_type.eq_ignore_ascii_case("accounting")
            })
            .count()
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

    pub fn preview_user_column_offset(&self) -> usize {
        2 + self
            .links
            .iter()
            .filter(|link| link.mode.is_active())
            .count()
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

        let Some(column) = self.columns.get(index - 1).map(|column| column.name.clone()) else {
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

impl DataProvider for AddTableState {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            Self::PROFILE_NAME_FIELD_INDEX => "Profile name",
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => "Accounting currency",
            Self::TABLE_NAME_FIELD_INDEX => "Table name",
            Self::COLUMN_NAME_FIELD_INDEX => "Column name",
            Self::COLUMN_TYPE_FIELD_INDEX => "Column type",
            Self::TEMPORAL_TYPE_FIELD_INDEX => "Temporal type",
            Self::GTIN_TYPE_FIELD_INDEX => "GTIN type",
            Self::COLUMN_INDEXING_FIELD_INDEX => "Indexing",
            Self::COLUMN_RECOMPUTE_FIELD_INDEX => "Auto-update",
            Self::COLUMN_ROUNDING_FIELD_INDEX => "Rounding",
            Self::BASE_CURRENCY_FIELD_INDEX => "Base currency",
            Self::ACCOUNT_TABLE_FIELD_INDEX => "Account table",
            Self::ACCOUNT_VALUE_COLUMN_FIELD_INDEX => "Account value column",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::PROFILE_NAME_FIELD_INDEX => &self.profile_name_input,
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => &self.accounting_currency,
            Self::TABLE_NAME_FIELD_INDEX => &self.table_name,
            Self::COLUMN_NAME_FIELD_INDEX => &self.column_name_input,
            Self::COLUMN_TYPE_FIELD_INDEX => &self.column_type_input,
            Self::TEMPORAL_TYPE_FIELD_INDEX => &self.temporal_type_input,
            Self::GTIN_TYPE_FIELD_INDEX => &self.gtin_type_input,
            Self::COLUMN_INDEXING_FIELD_INDEX => &self.column_indexing_input,
            Self::COLUMN_RECOMPUTE_FIELD_INDEX => &self.column_recompute_input,
            Self::COLUMN_ROUNDING_FIELD_INDEX => &self.column_rounding_input,
            Self::BASE_CURRENCY_FIELD_INDEX => &self.base_currency,
            Self::ACCOUNT_TABLE_FIELD_INDEX => &self.account_table_input,
            Self::ACCOUNT_VALUE_COLUMN_FIELD_INDEX => &self.account_value_column_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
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
            Self::COLUMN_RECOMPUTE_FIELD_INDEX => self.column_recompute_input = value,
            Self::COLUMN_ROUNDING_FIELD_INDEX => self.column_rounding_input = value,
            Self::BASE_CURRENCY_FIELD_INDEX => self.base_currency = value,
            Self::ACCOUNT_TABLE_FIELD_INDEX => {
                if self.account_table_input != value {
                    self.account_value_column_input.clear();
                }
                self.account_table_input = value;
            }
            Self::ACCOUNT_VALUE_COLUMN_FIELD_INDEX => self.account_value_column_input = value,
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
            Self::PROFILE_NAME_FIELD_INDEX => FieldVisibility::when(self.creating_new_profile),
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => {
                FieldVisibility::when(self.creating_new_profile)
            }
            Self::TEMPORAL_TYPE_FIELD_INDEX => {
                FieldVisibility::when(self.is_temporal_column_input())
            }
            Self::GTIN_TYPE_FIELD_INDEX => FieldVisibility::when(self.is_gtin_column_input()),
            Self::COLUMN_ROUNDING_FIELD_INDEX | Self::BASE_CURRENCY_FIELD_INDEX => {
                FieldVisibility::when(self.is_money_column_input())
            }
            Self::ACCOUNT_TABLE_FIELD_INDEX | Self::ACCOUNT_VALUE_COLUMN_FIELD_INDEX => {
                FieldVisibility::when(self.is_accounting_column_input())
            }
            _ => FieldVisibility::Visible,
        }
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        self.is_profile_name_field(field_index)
            || (self.creating_new_profile
                && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX)
            || (self.is_money_column_input() && field_index == Self::BASE_CURRENCY_FIELD_INDEX)
            || field_index == Self::COLUMN_TYPE_FIELD_INDEX
            || (self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX)
            || (self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX)
            || field_index == Self::COLUMN_INDEXING_FIELD_INDEX
            || field_index == Self::COLUMN_RECOMPUTE_FIELD_INDEX
            || (self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX)
            || (self.is_accounting_column_input()
                && matches!(
                    field_index,
                    Self::ACCOUNT_TABLE_FIELD_INDEX | Self::ACCOUNT_VALUE_COLUMN_FIELD_INDEX
                ))
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if self.is_profile_name_field(field_index)
            || (self.creating_new_profile
                && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX)
            || (self.is_money_column_input() && field_index == Self::BASE_CURRENCY_FIELD_INDEX)
            || field_index == Self::COLUMN_TYPE_FIELD_INDEX
            || (self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX)
            || (self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX)
            || field_index == Self::COLUMN_INDEXING_FIELD_INDEX
            || field_index == Self::COLUMN_RECOMPUTE_FIELD_INDEX
            || (self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX)
            || (self.is_accounting_column_input()
                && matches!(
                    field_index,
                    Self::ACCOUNT_TABLE_FIELD_INDEX | Self::ACCOUNT_VALUE_COLUMN_FIELD_INDEX
                ))
        {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        if self.is_profile_name_field(field_index) {
            profile_name_suggestions(query, &self.available_profiles)
        } else if self.creating_new_profile
            && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX
        {
            currency_suggestions(query)
        } else if self.is_money_column_input() && field_index == Self::BASE_CURRENCY_FIELD_INDEX {
            currency_suggestions(query)
        } else if field_index == Self::COLUMN_TYPE_FIELD_INDEX {
            column_type_suggestions_sync(query)
        } else if self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX
        {
            named_suggestions(query, TEMPORAL_TYPES)
        } else if self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX {
            fixed_suggestions(query, GTIN_TYPES)
        } else if field_index == Self::COLUMN_INDEXING_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if field_index == Self::COLUMN_RECOMPUTE_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX {
            fixed_suggestions(query, ROUNDING_VALUES)
        } else if self.is_accounting_column_input()
            && field_index == Self::ACCOUNT_TABLE_FIELD_INDEX
        {
            let values = self
                .links
                .iter()
                .map(|link| link.linked_table_name.as_str())
                .collect::<Vec<_>>();
            fixed_suggestions(query, &values)
        } else if self.is_accounting_column_input()
            && field_index == Self::ACCOUNT_VALUE_COLUMN_FIELD_INDEX
        {
            let values = self
                .relation_columns
                .get(self.account_table_input.trim())
                .map(|columns| columns.iter().map(String::as_str).collect::<Vec<_>>())
                .unwrap_or_default();
            fixed_suggestions(query, &values)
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

fn named_suggestions(query: &str, values: &[(&str, &str)]) -> Vec<SuggestionItem> {
    let query = query.to_ascii_lowercase();
    values
        .iter()
        .filter(|(display, value)| {
            query.is_empty()
                || display.to_ascii_lowercase().starts_with(&query)
                || value.starts_with(&query)
        })
        .map(|(display, value)| SuggestionItem {
            display_text: (*display).to_string(),
            value_to_store: (*value).to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(state.field_count(), 13);
        assert_eq!(state.input_field_count(), 5);
        assert_eq!(state.field_name(9), "Indexing");
        assert_eq!(state.field_value(9), "no");
        assert_eq!(state.field_name(10), "Auto-update");
        assert_eq!(state.field_value(10), "no");
        assert_eq!(
            state.field_visibility(7, FieldVisibilityContext::new(None)),
            FieldVisibility::Hidden
        );

        state.column_type_input = "money".to_string();

        assert_eq!(state.field_count(), 13);
        assert_eq!(state.input_field_count(), 7);
        assert_eq!(state.field_name(7), "Rounding");
        assert_eq!(state.field_value(7), "none");
        assert_eq!(state.field_name(8), "Base currency");
        assert_eq!(state.field_value(8), "EUR");
        assert_eq!(state.field_name(9), "Indexing");
        assert_eq!(state.field_name(10), "Auto-update");
    }

    #[test]
    fn temporal_input_adds_subtype_field_and_stores_canonical_type() {
        let mut state = AddTableState::default();
        state.column_name_input = "occurred_at".to_string();
        state.set_field_value(4, "temporal".to_string());

        assert_eq!(state.input_field_count(), 6);
        assert_eq!(state.field_name(5), "Temporal type");
        assert_eq!(
            state.field_visibility(5, FieldVisibilityContext::new(None)),
            FieldVisibility::Visible
        );

        for temporal_type in ["date", "time", "instant", "raw_datetime"] {
            state.set_field_value(5, temporal_type.to_string());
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
        state.column_name_input = "barcode".to_string();
        state.set_field_value(4, "gtin".to_string());

        assert_eq!(state.input_field_count(), 6);
        assert_eq!(state.field_name(6), "GTIN type");

        for (gtin_type, canonical_type) in [
            ("8", "gtin_8"),
            ("12", "gtin_12"),
            ("13", "gtin_13"),
            ("14", "gtin_14"),
        ] {
            state.set_field_value(6, gtin_type.to_string());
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
        let values = column_type_suggestions_sync("")
            .into_iter()
            .map(|suggestion| suggestion.value_to_store)
            .collect::<Vec<_>>();

        assert!(values.contains(&"temporal".to_string()));
        assert!(values.contains(&"gtin".to_string()));
        assert!(!values.contains(&"timestamptz".to_string()));
        assert!(!values.iter().any(|value| value.starts_with("decimal")));
        assert_eq!(values.last().map(String::as_str), Some("bigint"));

        for suggestion in column_type_suggestions_sync("") {
            assert_eq!(suggestion.display_text, suggestion.value_to_store);
        }
    }

    #[test]
    fn money_inputs_set_new_column_behavior() {
        let mut state = AddTableState::default();
        state.column_name_input = "amount".to_string();
        state.column_type_input = "money".to_string();
        state.column_rounding_input = "half-up".to_string();

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].money_mode, MoneyMode::Rounded);
        assert_eq!(state.column_rounding_input, "none");
    }

    #[test]
    fn accounting_requires_and_locks_its_selected_relation() {
        let mut state = AddTableState::default();
        state.set_available_relation_tables(vec!["chart_of_accounts".to_string()]);
        state.relation_columns.insert(
            "chart_of_accounts".to_string(),
            vec!["code".to_string(), "name".to_string()],
        );
        state.column_type_input = "accounting".to_string();
        state.account_table_input = "chart_of_accounts".to_string();
        state.account_value_column_input = "code".to_string();

        state.add_column_from_inputs();

        assert!(state.has_accounting());
        assert_eq!(
            state
                .links
                .iter()
                .find(|link| link.linked_table_name == "chart_of_accounts")
                .map(|link| link.mode),
            Some(LinkMode::Required)
        );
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
    fn recompute_input_marks_new_column_for_dependency_recomputation() {
        let mut state = AddTableState::default();
        state.column_name_input = "total".to_string();
        state.column_type_input = "int".to_string();
        state.column_recompute_input = "yes".to_string();

        state.add_column_from_inputs();

        assert!(state.columns[0].recompute_on_dependency_change);
        assert_eq!(state.column_recompute_input, "no");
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
}
