// src/pages/forms/state.rs

use crate::config::form_navigation::{FieldBehaviour, UnfilteredNavigationMode};
use crate::focus_manager::{FocusTarget, Focusable};
use crate::pages::forms::behaviour::{NewRowField, NewRowSources, resolve_new_row_values};
use crate::pages::forms::decimal::{self, DecimalField};
use crate::pages::forms::phone;
use crate::pages::forms::scripts::{FormTableScript, ScriptDependencyCache};
use crate::services::grpc_client::{GrpcClient, PostOperation};
use common::proto::komp_ac::search::search_response::Hit;
use common::proto::komp_ac::search::{ColumnConstraint, SearchOrder};
#[cfg(feature = "validation")]
use common::proto::komp_ac::table_validation::FieldValidation;
use common::proto::komp_ac::tables_data::{ResolvedTableLink, ResolvedTableLinkStatus};
use email_address::EmailAddress;
use iban::{Iban, IbanLike};
use jiff::civil;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
#[cfg(feature = "validation")]
use tui_pages::canvas::ValidationConfig;
use tui_pages::canvas::{
    AppMode, CreditCardField, DataProvider, EmailAddressField, FieldSemantic,
    FieldSemanticDiagnostic, FieldSemanticInputCapacity, FieldVisibility, FieldVisibilityContext,
    GtinField, IbanField, JiffDateOrder, JiffField, JiffFieldType, PhoneNumberCountry,
    PhoneNumberExtensionField, PhoneNumberField, SuggestionItem, SuggestionTrigger,
};
#[cfg(feature = "validation")]
use unicode_width::UnicodeWidthChar;

#[derive(Debug, Clone)]
pub struct FieldDefinition {
    pub original_display_name: String,
    pub display_name: String,
    pub data_key: String,
    pub data_type: String,
    pub is_link: bool,
    pub is_computed: bool,
    pub link_target_table: Option<String>,
}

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

#[derive(Debug, Clone)]
pub struct FormState {
    pub id: i64,
    pub row_revision: i64,
    pub journal_id: Option<i64>,
    pub profile_name: String,
    /// The profile the server stores this table in, as the server reported it.
    /// Equal to `profile_name` except for a global table, which is visible from
    /// every profile but belongs to only one.
    pub owner_profile: String,
    pub table_name: String,
    pub is_global: bool,
    pub confirm_versioned_update: bool,
    pub confirmed_affected_profiles: Vec<String>,
    /// Highest visible row id in ID mode; exact visible-row count in position
    /// mode or when `active_filter` is set.
    pub total_count: u64,
    /// Current/requested row id in ID mode; ordinal position in position mode
    /// or when `active_filter` is set. A value above `total_count` is the
    /// new-row slot.
    pub current_position: u64,
    /// Navigation value of the row currently loaded in `values`. This remains
    /// stable while the UI changes `current_position` to request another row.
    pub loaded_position: u64,
    pub active_filter: Option<FormFilter>,
    /// Navigation/numbering model used when `active_filter` is absent.
    pub unfiltered_navigation: UnfilteredNavigationMode,
    pub fields: Vec<FieldDefinition>,
    pub field_semantics: Vec<Option<ClientFieldSemantic>>,
    pub user_timezone: Option<String>,
    pub phone_country: Option<PhoneNumberCountry>,
    pub jiff_date_order: JiffDateOrder,
    pub values: Vec<String>,
    /// Snapshot of `values` as of the last load/save. The unsaved marker is
    /// derived by comparing `values` against this, so reverting an edit back
    /// to its original value correctly clears the marker.
    pub baseline_values: Vec<String>,
    pub has_unsaved_changes: bool,
    pub pending_post_operation: Option<PostOperation>,
    pub autocomplete_active: bool,
    pub autocomplete_suggestions: Vec<Hit>,
    pub selected_suggestion_index: Option<usize>,
    pub autocomplete_loading: bool,
    pub link_display_map: HashMap<usize, String>,
    pub resolved_links: HashMap<String, ResolvedTableLink>,
    pub reference_displays: HashMap<usize, ReferenceDisplayFields>,
    pub child_references: HashMap<usize, ChildReferenceField>,
    pub quantity_ledger_fields: HashSet<usize>,
    pub server_owned_fields: HashSet<usize>,
    pub link_projection_fields: HashMap<usize, Vec<(usize, String)>>,
    pub app_mode: AppMode,
    pub table_scripts: Vec<FormTableScript>,
    pub related_row_cache: HashMap<String, HashMap<String, String>>,
    pub script_dependency_cache: ScriptDependencyCache,
    pub table_column_types: HashMap<String, HashMap<String, String>>,
    pub table_column_currencies: HashMap<String, HashMap<String, String>>,
    pub computed_recompute_version: u64,
    pub edit_version: u64,
    /// What each field is filled with on a new row, keyed by data key. Copied
    /// from the form navigation configuration when the form is loaded and kept
    /// in step by the `:carry` commands.
    pub carry_rules: BTreeMap<String, FieldBehaviour>,
    /// The last value the user entered into each field, keyed by data key. It
    /// outlives the row it was typed on, which is what separates `sticky` from
    /// `copy`.
    pub sticky_values: HashMap<String, String>,
    /// The last saved row this form stood on, keyed by data key. It is what
    /// `copy` and `+1` read, and it deliberately survives a new row, so
    /// clearing a new entry and starting it again lands on the same values.
    pub last_row_values: HashMap<String, String>,
    // Server-owned validation documents translated into canvas runtime config
    // plus the original field rules for pre-save validation parity.
    #[cfg(feature = "validation")]
    pub field_validations: Vec<Option<ValidationConfig>>,
    #[cfg(feature = "validation")]
    pub server_validations: Vec<Option<FieldValidation>>,
}

#[derive(Debug, Clone)]
pub struct ReferenceSuggestionResult {
    pub path: String,
    pub field_index: usize,
    pub query: String,
    pub result: Result<Vec<Hit>, String>,
}

#[derive(Debug, Clone)]
pub struct LoadedFormRecord {
    data: HashMap<String, String>,
    resolved_links: HashMap<String, ResolvedTableLink>,
    position: u64,
    journal_id: Option<i64>,
}

impl LoadedFormRecord {
    pub fn from_position_response(data: HashMap<String, String>, position: u64) -> Self {
        Self {
            data,
            resolved_links: HashMap::new(),
            position,
            journal_id: None,
        }
    }

    pub fn from_table_response(
        response: common::proto::komp_ac::tables_data::GetTableDataResponse,
        position: u64,
    ) -> Self {
        Self {
            data: response.data,
            resolved_links: response.resolved_links,
            position,
            journal_id: response.journal_id,
        }
    }
}

/// A link field whose referenced row still needs looking up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingLinkHydration {
    pub field_index: usize,
    pub table_name: String,
    pub id: i64,
    pub version: i64,
}

/// Immutable form fields backed by the configured display columns of a linked row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceDisplayFields {
    pub reference_field: usize,
    pub read_only_fields: Vec<usize>,
}

/// A read-only reverse FK row showing how many child rows refer to this row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildReferenceField {
    pub field_index: usize,
    pub child_table: String,
    pub foreign_key: String,
}

/// Normalized current-table search arguments retained after the picker closes.
#[derive(Debug, Clone, PartialEq)]
pub struct FormFilter {
    pub free_query: String,
    pub constraints: Vec<ColumnConstraint>,
    pub order: Option<SearchOrder>,
    /// Values a relationship filter must apply to every new row in its scope.
    pub locked_values: HashMap<String, String>,
}

impl FormFilter {
    pub fn restricts_rows(&self) -> bool {
        !self.free_query.trim().is_empty() || !self.constraints.is_empty()
    }
}

/// Hash a map by its sorted entries, so an unchanged map hashes the same way
/// twice regardless of how it happens to be laid out.
fn hash_sorted(values: &HashMap<String, String>, hasher: &mut DefaultHasher) {
    let mut entries = values.iter().collect::<Vec<_>>();
    entries.sort_unstable();
    entries.hash(hasher);
}

impl FormState {
    // Add this method
    pub fn deactivate_autocomplete(&mut self) {
        self.autocomplete_active = false;
        self.autocomplete_suggestions.clear();
        self.selected_suggestion_index = None;
        self.autocomplete_loading = false;
    }

    /// The key this table's persisted form-navigation rules are filed under.
    /// It uses the profile the server stores the table in, so a global table
    /// opened through any profile shares one rule set.
    pub fn navigation_path(&self) -> String {
        format!("{}/{}", self.owner_profile, self.table_name)
    }

    /// Build automatic data-menu rows for the active field. Specialized fields
    /// include parsed semantic data; every other column still reports its type.
    pub fn semantic_data_menu(
        &self,
        field_index: usize,
    ) -> Option<(String, Vec<(String, String)>)> {
        let field = self.fields.get(field_index)?;
        if field.is_link {
            let mut rows = vec![("Type".to_string(), field.data_type.clone())];
            if let Some(link) = self.resolved_links.get(&field.data_key) {
                let saved = link.saved.as_ref()?;
                rows.push(("Saved version".to_string(), saved.version.to_string()));
                let status = ResolvedTableLinkStatus::try_from(link.status)
                    .unwrap_or(ResolvedTableLinkStatus::Unavailable);
                rows.push((
                    "Status".to_string(),
                    match status {
                        ResolvedTableLinkStatus::Current => "Current".to_string(),
                        ResolvedTableLinkStatus::Superseded => {
                            "Newer version available".to_string()
                        }
                        ResolvedTableLinkStatus::Unavailable => {
                            "Current row unavailable".to_string()
                        }
                        ResolvedTableLinkStatus::Deleted => "Current row deleted".to_string(),
                        ResolvedTableLinkStatus::Restricted => {
                            "Target details restricted".to_string()
                        }
                    },
                ));

                let newer = link.newer.as_ref();
                if let Some(newer) = newer {
                    rows.push(("Current version".to_string(), newer.version.to_string()));
                }
                let changed = newer
                    .map(|newer| newer.changed_fields.iter().collect::<HashSet<_>>())
                    .unwrap_or_default();
                let columns = saved
                    .data
                    .keys()
                    .chain(newer.into_iter().flat_map(|newer| newer.data.keys()))
                    .filter(|column| !matches!(column.as_str(), "id" | "deleted" | "row_revision"))
                    .collect::<BTreeSet<_>>();
                for column in columns {
                    let saved_value = saved.data.get(column).cloned().unwrap_or_default();
                    let current = newer
                        .and_then(|newer| newer.data.get(column))
                        .cloned()
                        .unwrap_or_default();
                    if changed.contains(column) {
                        rows.push((
                            format!("{column} changed"),
                            format!("{saved_value} → {current}"),
                        ));
                    } else {
                        rows.push((column.clone(), saved_value));
                    }
                }
            }
            return Some((field.display_name.clone(), rows));
        }
        let raw = self.values.get(field_index)?.as_str();
        let semantic = self.field_semantics.get(field_index)?.as_ref().copied();
        let Some(semantic) = semantic else {
            return Some((
                field.display_name.clone(),
                vec![("Type".to_string(), field.data_type.clone())],
            ));
        };
        let diagnostics = semantic.semantic().diagnostics(raw);

        let mut rows = vec![("Type".to_string(), field.data_type.clone())];

        if !raw.trim().is_empty() && diagnostics.is_empty() {
            if matches!(
                semantic,
                ClientFieldSemantic::Jiff(field)
                    if field.field_type().requires_authenticated_user_timezone()
            ) {
                rows.push((
                    "Timezone".to_string(),
                    self.user_timezone
                        .clone()
                        .unwrap_or_else(|| "Unavailable".to_string()),
                ));
            }
            rows.extend(semantic.data_facts(raw));
        } else if !raw.trim().is_empty() {
            if let ClientFieldSemantic::Gtin(gtin) = semantic {
                if let Some(repair) = gtin_repair_fact(gtin, raw) {
                    rows.push(repair);
                }
            }
        }

        Some((field.display_name.clone(), rows))
    }

    pub fn new(profile_name: String, table_name: String, fields: Vec<FieldDefinition>) -> Self {
        let table_column_types = Self::build_current_table_column_types(&table_name, &fields);
        let field_semantics = fields
            .iter()
            .map(|field| {
                ClientFieldSemantic::from_logical_type(
                    &field.data_type,
                    None,
                    JiffDateOrder::YearMonthDay,
                )
            })
            .collect();
        let values = vec![String::new(); fields.len()];
        let len = values.len();
        FormState {
            id: 0,
            row_revision: 0,
            journal_id: None,
            owner_profile: profile_name.clone(),
            profile_name,
            table_name,
            is_global: false,
            confirm_versioned_update: false,
            confirmed_affected_profiles: Vec::new(),
            total_count: 0,
            current_position: 1,
            loaded_position: 1,
            active_filter: None,
            unfiltered_navigation: UnfilteredNavigationMode::default(),
            fields,
            field_semantics,
            user_timezone: None,
            phone_country: None,
            jiff_date_order: JiffDateOrder::YearMonthDay,
            baseline_values: values.clone(),
            values,
            has_unsaved_changes: false,
            pending_post_operation: None,
            autocomplete_active: false,
            autocomplete_suggestions: Vec::new(),
            selected_suggestion_index: None,
            autocomplete_loading: false,
            link_display_map: HashMap::new(),
            resolved_links: HashMap::new(),
            reference_displays: HashMap::new(),
            child_references: HashMap::new(),
            quantity_ledger_fields: HashSet::new(),
            server_owned_fields: HashSet::new(),
            link_projection_fields: HashMap::new(),
            app_mode: tui_pages::canvas::AppMode::Nor,
            table_scripts: Vec::new(),
            related_row_cache: HashMap::new(),
            script_dependency_cache: ScriptDependencyCache::default(),
            table_column_types,
            table_column_currencies: HashMap::new(),
            computed_recompute_version: 0,
            edit_version: 0,
            carry_rules: BTreeMap::new(),
            sticky_values: HashMap::new(),
            last_row_values: HashMap::new(),
            #[cfg(feature = "validation")]
            field_validations: vec![None; len],
            #[cfg(feature = "validation")]
            server_validations: vec![None; len],
        }
    }

    pub fn uses_ordinal_navigation(&self) -> bool {
        self.active_filter.is_some()
            || self.unfiltered_navigation == UnfilteredNavigationMode::Position
    }

    pub fn set_user_preferences(
        &mut self,
        timezone: Option<String>,
        phone_country: Option<String>,
    ) {
        self.user_timezone = timezone.filter(|timezone| !timezone.trim().is_empty());
        self.phone_country = phone_country.and_then(phone::parse_country);
        self.rebuild_field_semantics();
    }

    pub fn set_jiff_date_order(&mut self, date_order: JiffDateOrder) {
        self.jiff_date_order = date_order;
        self.rebuild_field_semantics();
    }

    fn rebuild_field_semantics(&mut self) {
        self.field_semantics = self
            .fields
            .iter()
            .map(|field| {
                ClientFieldSemantic::from_logical_type(
                    &field.data_type,
                    self.phone_country,
                    self.jiff_date_order,
                )
            })
            .collect();
    }

    pub fn canonical_server_value(&self, index: usize, raw: &str) -> Result<String, String> {
        let canonical = self
            .field_semantics
            .get(index)
            .and_then(|semantic| *semantic)
            .map_or_else(
                || Ok(raw.to_string()),
                |semantic| semantic.canonical_value(raw),
            )?;

        #[cfg(feature = "validation")]
        if let Some(mask) = self
            .field_validations
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|validation| validation.display_mask.as_ref())
        {
            return Ok(mask.apply_to_storage(&canonical));
        }

        Ok(canonical)
    }

    fn editor_value_from_server(&self, index: usize, stored: &str) -> Result<String, String> {
        #[cfg(feature = "validation")]
        let raw = self
            .field_validations
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|validation| validation.display_mask.as_ref())
            .map_or_else(|| Ok(stored.to_string()), |mask| mask.parse_stored(stored))?;
        #[cfg(not(feature = "validation"))]
        let raw = stored.to_string();

        Ok(self
            .field_semantics
            .get(index)
            .and_then(|semantic| *semantic)
            .map_or(raw.clone(), |semantic| semantic.presentation_value(&raw)))
    }

    pub fn canonical_row_data(&self) -> Result<HashMap<String, String>, String> {
        self.fields
            .iter()
            .zip(self.values.iter())
            .enumerate()
            .filter(|(index, _)| {
                !self.is_reference_display(*index)
                    && !self.is_child_reference(*index)
                    && !self.quantity_ledger_fields.contains(index)
                    && !self.server_owned_fields.contains(index)
            })
            .map(|(index, (field, value))| {
                self.canonical_server_value(index, value)
                    .map(|canonical| (field.data_key.clone(), canonical))
                    .map_err(|error| {
                        format!(
                            "Invalid value for '{}': {error}",
                            field.original_display_name
                        )
                    })
            })
            .collect()
    }

    fn build_current_table_column_types(
        table_name: &str,
        fields: &[FieldDefinition],
    ) -> HashMap<String, HashMap<String, String>> {
        let current_table_types = fields
            .iter()
            .map(|field| (field.data_key.clone(), field.data_type.clone()))
            .collect::<HashMap<_, _>>();

        let mut table_column_types = HashMap::new();
        table_column_types.insert(table_name.to_string(), current_table_types);
        table_column_types
    }

    pub fn set_table_scripts(&mut self, scripts: Vec<FormTableScript>) {
        self.table_scripts = scripts;

        let computed_targets = self
            .table_scripts
            .iter()
            .filter(|script| script.client_evaluable)
            .map(|script| script.target_column.as_str())
            .collect::<HashSet<_>>();
        let reference_display_fields = self
            .reference_displays
            .values()
            .flat_map(|display| display.read_only_fields.iter().copied())
            .collect::<HashSet<_>>();
        let child_reference_fields = self
            .child_references
            .keys()
            .copied()
            .collect::<HashSet<_>>();

        for (index, field) in self.fields.iter_mut().enumerate() {
            field.is_computed = self.quantity_ledger_fields.contains(&index)
                || self.server_owned_fields.contains(&index)
                || reference_display_fields.contains(&index)
                || child_reference_fields.contains(&index)
                || computed_targets.contains(field.data_key.as_str());
            field.display_name = if child_reference_fields.contains(&index) {
                format!("{} [children]", field.original_display_name)
            } else if self.server_owned_fields.contains(&index) {
                format!("{} [linked]", field.original_display_name)
            } else if field.is_computed {
                format!("{} [auto]", field.original_display_name)
            } else {
                field.original_display_name.clone()
            };
        }
    }

    pub fn set_quantity_ledger_fields(&mut self, field_indices: Vec<usize>) {
        self.quantity_ledger_fields = field_indices.into_iter().collect();
        for index in &self.quantity_ledger_fields {
            if let Some(field) = self.fields.get_mut(*index) {
                field.is_computed = true;
                field.display_name = format!("{} [auto]", field.original_display_name);
            }
            if let Some(value) = self.values.get_mut(*index) {
                *value = "0".to_string();
            }
        }
        self.sync_baseline();
    }

    pub fn set_link_projection_fields(&mut self, fields: HashMap<usize, Vec<(usize, String)>>) {
        self.server_owned_fields = fields
            .values()
            .flat_map(|fields| fields.iter().map(|(index, _)| *index))
            .collect();
        self.link_projection_fields = fields;
        for index in &self.server_owned_fields {
            if let Some(field) = self.fields.get_mut(*index) {
                field.is_computed = true;
                field.display_name = format!("{} [linked]", field.original_display_name);
            }
        }
    }

    pub fn apply_link_projection_hydration(
        &mut self,
        reference_field: usize,
        data: &HashMap<String, String>,
    ) {
        for (field_index, source_column) in self
            .link_projection_fields
            .get(&reference_field)
            .cloned()
            .unwrap_or_default()
        {
            if let Some(value) = self.values.get_mut(field_index) {
                *value = data.get(&source_column).cloned().unwrap_or_default();
            }
        }
    }

    pub fn set_reference_displays(&mut self, displays: Vec<ReferenceDisplayFields>) {
        self.reference_displays = displays
            .into_iter()
            .map(|display| (display.reference_field, display))
            .collect();
    }

    pub fn set_child_references(&mut self, references: Vec<ChildReferenceField>) {
        self.child_references = references
            .into_iter()
            .map(|reference| (reference.field_index, reference))
            .collect();
    }

    pub fn is_child_reference(&self, field_index: usize) -> bool {
        self.child_references.contains_key(&field_index)
    }

    pub fn set_child_reference_count(&mut self, field_index: usize, count: u64) {
        if !self.is_child_reference(field_index) {
            return;
        }
        if let Some(value) = self.values.get_mut(field_index) {
            *value = if count == 0 {
                "empty".to_string()
            } else {
                count.to_string()
            };
        }
        if let (Some(value), Some(baseline)) = (
            self.values.get(field_index),
            self.baseline_values.get_mut(field_index),
        ) {
            baseline.clone_from(value);
        }
    }

    pub fn apply_filter_locked_values(&mut self) {
        let values = self
            .active_filter
            .as_ref()
            .map(|filter| filter.locked_values.clone())
            .unwrap_or_default();
        for (data_key, value) in values {
            if let Some(field_index) = self
                .fields
                .iter()
                .position(|field| field.data_key == data_key)
            {
                self.set_field_value_with_mode(field_index, value, true);
            }
        }
    }

    /// Put the form on a fresh new row.
    ///
    /// Every route into a new entry — navigating past the last row, opening an
    /// empty table, reverting, the picker — goes through here so they all end up
    /// in the same state: the row blanked, then the values a new row must always
    /// carry put back on top. Values restored here are deliberately written after
    /// the baseline is synced, so the row reads as unsaved.
    pub fn begin_new_row(&mut self) {
        self.remember_row_left();
        self.reset_to_empty();
        self.apply_filter_locked_values();
        self.apply_carry_rules();
    }

    /// Keep the row being blanked as the one a new row carries from — but only
    /// when it is a saved row. Clearing a new entry and starting it over must
    /// carry the same values rather than incrementing off its own.
    fn remember_row_left(&mut self) {
        if self.id == 0 {
            return;
        }
        self.last_row_values = self
            .fields
            .iter()
            .zip(self.values.iter())
            .map(|(field, value)| (field.data_key.clone(), value.clone()))
            .collect();
    }

    /// Fill the fields of a blank row from their configured rules.
    ///
    /// Written with `mark_unsaved`, on top of the filter-locked values and the
    /// defaults `reset_to_empty` installs, so a carried row is one the user can
    /// still walk away from.
    fn apply_carry_rules(&mut self) {
        if self.carry_rules.is_empty() {
            return;
        }
        let today = self.today_date();
        let fields = self
            .fields
            .iter()
            .enumerate()
            .map(|(index, field)| NewRowField {
                data_key: &field.data_key,
                current: &self.values[index],
                writable: self.is_carry_writable(index),
            })
            .collect::<Vec<_>>();
        let resolved = resolve_new_row_values(
            &fields,
            &self.carry_rules,
            &NewRowSources {
                last_row: &self.last_row_values,
                sticky: &self.sticky_values,
                today: &today.to_string(),
            },
        );

        for (index, value) in resolved.into_iter().enumerate() {
            let Some(value) = value else {
                continue;
            };
            let rule = self
                .carry_rules
                .get(self.fields[index].data_key.as_str())
                .copied();
            // The resolver works in plain text; a temporal field needs today
            // written the way it displays it.
            let value = match rule {
                Some(FieldBehaviour::Today) => self.today_for_field(index, today),
                _ => value,
            };
            if value.is_empty() && rule != Some(FieldBehaviour::Clear) {
                continue;
            }
            self.set_field_value_with_mode(index, value, true);
        }
    }

    /// Fields a new row's rules may write: everything the user could type into
    /// themselves.
    fn is_carry_writable(&self, index: usize) -> bool {
        self.fields
            .get(index)
            .is_some_and(|field| !field.is_computed)
            && !self.is_filter_locked_field(index)
            && !self.is_reference_display(index)
            && !self.is_child_reference(index)
            && !self.server_owned_fields.contains(&index)
    }

    /// Record what the user just entered so a `sticky` rule can hand it back on
    /// a later row. Only the editor's own write path calls this, so a value put
    /// there by a script, a filter or a rule never counts as something typed.
    fn remember_sticky_value(&mut self, index: usize) {
        if self.is_filter_locked_field(index) {
            return;
        }
        let Some((data_key, value)) = self
            .fields
            .get(index)
            .zip(self.values.get(index))
            .filter(|(_, value)| !value.is_empty())
            .map(|(field, value)| (field.data_key.clone(), value.clone()))
        else {
            return;
        };
        self.sticky_values.insert(data_key, value);
    }

    /// Today in the timezone this user's rows are stamped in.
    fn today_date(&self) -> civil::Date {
        self.user_timezone
            .as_deref()
            .and_then(|timezone| jiff::tz::TimeZone::get(timezone).ok())
            .map_or_else(jiff::Zoned::now, |timezone| {
                jiff::Zoned::now().with_time_zone(timezone)
            })
            .date()
    }

    /// Everything [`FormState::begin_new_row`] reads when it fills a new row,
    /// hashed. Two forms with the same fingerprint would build the same new row,
    /// so anything cached off a new row can be kept until this moves.
    ///
    /// It lives here because this is what knows the full set of inputs: the
    /// rules, the three sources they draw from, and — for a `today` rule — the
    /// date, which moves on its own at midnight with nothing else changing.
    pub fn new_row_fingerprint(&self) -> u64 {
        self.new_row_fingerprint_on(self.today_date())
    }

    fn new_row_fingerprint_on(&self, today: civil::Date) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.id.hash(&mut hasher);
        self.edit_version.hash(&mut hasher);
        self.carry_rules.hash(&mut hasher);
        hash_sorted(&self.sticky_values, &mut hasher);
        hash_sorted(&self.last_row_values, &mut hasher);
        if let Some(filter) = &self.active_filter {
            hash_sorted(&filter.locked_values, &mut hasher);
        }
        // Only where a rule actually reads the clock: a form without one must
        // not rebuild everything it caches once a day for no reason.
        if self
            .carry_rules
            .values()
            .any(|rule| *rule == FieldBehaviour::Today)
        {
            today.to_string().hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Today written the way this field displays it: a date field takes the
    /// date, a date-and-time field the start of the day, a time-only field
    /// nothing at all.
    fn today_for_field(&self, index: usize, today: civil::Date) -> String {
        let Some(semantic) = self
            .field_semantics
            .get(index)
            .and_then(|semantic| *semantic)
        else {
            return today.to_string();
        };
        let ClientFieldSemantic::Jiff(jiff) = semantic else {
            return today.to_string();
        };
        let canonical = match jiff.field_type() {
            JiffFieldType::Date => today.to_string(),
            JiffFieldType::Time { .. } => return String::new(),
            _ => today.to_datetime(civil::Time::midnight()).to_string(),
        };
        semantic.presentation_value(&canonical)
    }

    pub fn is_filter_locked_field(&self, field_index: usize) -> bool {
        self.fields
            .get(field_index)
            .and_then(|field| {
                self.active_filter
                    .as_ref()?
                    .locked_values
                    .get(&field.data_key)
            })
            .is_some()
    }

    fn filter_allows_value(&self, field_index: usize, value: &str) -> bool {
        self.fields
            .get(field_index)
            .and_then(|field| {
                self.active_filter
                    .as_ref()?
                    .locked_values
                    .get(&field.data_key)
            })
            .is_none_or(|locked_value| locked_value == value)
    }

    pub fn is_link_field(&self, index: usize) -> bool {
        self.fields
            .get(index)
            .map(|field| field.is_link)
            .unwrap_or(false)
    }

    pub fn invalidate_pending_computed_recompute(&mut self) {
        self.computed_recompute_version = self.computed_recompute_version.wrapping_add(1);
    }

    pub fn next_computed_recompute_version(&mut self) -> u64 {
        self.invalidate_pending_computed_recompute();
        self.computed_recompute_version
    }

    pub fn bump_edit_version(&mut self) {
        self.edit_version = self.edit_version.wrapping_add(1);
    }

    pub fn post_operation(&mut self) -> PostOperation {
        *self
            .pending_post_operation
            .get_or_insert_with(PostOperation::new)
    }

    /// Snapshot the current values as the saved baseline and clear the unsaved
    /// marker. Call this after a successful load or save.
    pub fn sync_baseline(&mut self) {
        self.baseline_values = self.values.clone();
        self.has_unsaved_changes = false;
    }

    /// Derive the unsaved marker by comparing current values against the saved
    /// baseline, so reverting an edit clears the marker.
    pub fn recompute_unsaved_changes(&mut self) {
        self.has_unsaved_changes = self
            .values
            .iter()
            .zip(self.baseline_values.iter())
            .enumerate()
            .any(|(index, (value, baseline))| {
                !self.is_reference_display(index)
                    && !self.is_child_reference(index)
                    && value != baseline
            });
    }

    pub fn set_field_value_with_mode(&mut self, index: usize, value: String, mark_unsaved: bool) {
        if !self.filter_allows_value(index, &value) {
            return;
        }
        let changed = match self.values.get_mut(index) {
            Some(current) if *current != value => {
                *current = value;
                true
            }
            _ => false,
        };
        if changed {
            self.clear_reference_display(index);
            if mark_unsaved {
                self.bump_edit_version();
            }
            self.recompute_unsaved_changes();
        }
    }

    pub async fn ensure_table_type_cache(
        &mut self,
        grpc_client: &mut GrpcClient,
        table_name: &str,
    ) -> anyhow::Result<()> {
        if self.table_column_types.contains_key(table_name) {
            return Ok(());
        }

        let structure = grpc_client
            .get_table_structure(self.profile_name.clone(), table_name.to_string())
            .await?;

        let columns = structure
            .columns
            .into_iter()
            .map(|column| (column.name, column.data_type))
            .collect::<HashMap<_, _>>();

        self.table_column_types
            .insert(table_name.to_string(), columns);
        Ok(())
    }

    pub fn get_display_name_for_hit(&self, hit: &Hit) -> String {
        crate::link_display::link_display(&crate::link_display::hit_display_parts(hit), hit.id)
    }

    /// Link fields holding a row id whose display parts are not known yet.
    ///
    /// A record loaded from the server carries only the foreign key, so the
    /// referenced row has to be looked up before the field can show anything
    /// but a bare id.
    pub fn pending_link_hydrations(&self) -> Vec<PendingLinkHydration> {
        self.fields
            .iter()
            .enumerate()
            .filter(|(index, field)| {
                field.is_link
                    && (!self.link_display_map.contains_key(index)
                        || self.link_projection_fields.contains_key(index))
            })
            .filter_map(|(index, field)| {
                Some(PendingLinkHydration {
                    field_index: index,
                    table_name: field.link_target_table.clone()?,
                    id: self.values.get(index)?.trim().parse::<i64>().ok()?,
                    version: self
                        .resolved_links
                        .get(&field.data_key)
                        .and_then(|link| link.saved.as_ref())
                        .map(|saved| saved.version)
                        .unwrap_or(0),
                })
            })
            .collect()
    }

    pub(crate) fn is_reference_display(&self, field_index: usize) -> bool {
        self.reference_displays
            .values()
            .any(|display| display.read_only_fields.contains(&field_index))
    }

    fn clear_reference_display(&mut self, reference_field: usize) {
        self.link_display_map.remove(&reference_field);
        if let Some(data_key) = self
            .fields
            .get(reference_field)
            .map(|field| field.data_key.clone())
        {
            self.resolved_links.remove(&data_key);
        }
        let read_only_fields = self
            .reference_displays
            .get(&reference_field)
            .map(|display| display.read_only_fields.clone())
            .unwrap_or_default();
        for field_index in read_only_fields {
            if let Some(value) = self.values.get_mut(field_index) {
                value.clear();
            }
        }
        for (field_index, _) in self
            .link_projection_fields
            .get(&reference_field)
            .cloned()
            .unwrap_or_default()
        {
            if let Some(value) = self.values.get_mut(field_index) {
                value.clear();
            }
        }
    }

    /// Names a link field from its first display value and fills the remaining
    /// configured values into read-only form fields.
    pub fn apply_link_hydration(&mut self, field_index: usize, parts: &[String], id: i64) {
        let primary = parts.first().cloned().into_iter().collect::<Vec<_>>();
        self.link_display_map
            .insert(field_index, crate::link_display::link_display(&primary, id));

        let read_only_fields = self
            .reference_displays
            .get(&field_index)
            .map(|display| display.read_only_fields.clone())
            .unwrap_or_default();
        for (position, read_only_field) in read_only_fields.into_iter().enumerate() {
            if let Some(value) = self.values.get_mut(read_only_field) {
                *value = parts.get(position + 1).cloned().unwrap_or_default();
            }
        }
    }

    pub fn suggestion_items_for_hits(&self, hits: &[Hit], query: &str) -> Vec<SuggestionItem> {
        let needle = query.trim().to_lowercase();
        hits.iter()
            .map(|hit| {
                let display = self.get_display_name_for_hit(hit);
                SuggestionItem::new(display, hit.id.to_string())
            })
            .filter(|suggestion| {
                needle.is_empty()
                    || suggestion.display_text.to_lowercase().contains(&needle)
                    || suggestion.value_to_store.contains(&needle)
            })
            .collect()
    }

    pub fn reset_to_empty(&mut self) {
        self.journal_id = None;
        self.pending_post_operation = None;
        self.id = 0;
        self.row_revision = 0;
        for (index, value) in self.values.iter_mut().enumerate() {
            if self.quantity_ledger_fields.contains(&index) {
                *value = "0".to_string();
            } else if self.child_references.contains_key(&index) {
                *value = "empty".to_string();
            } else {
                value.clear();
            }
        }
        self.bump_edit_version();
        self.sync_baseline();
        if self.total_count > 0 {
            self.current_position = self.total_count + 1;
        } else {
            self.current_position = 1;
        }
        self.deactivate_autocomplete();
        self.link_display_map.clear();
        self.resolved_links.clear();
        self.related_row_cache.clear();
        self.script_dependency_cache = ScriptDependencyCache::default();
    }

    pub fn update_from_response(&mut self, record: LoadedFormRecord) -> Result<(), String> {
        self.journal_id = record.journal_id;
        let response_data = &record.data;
        self.resolved_links = record.resolved_links.clone();
        let values = self
            .fields
            .iter()
            .enumerate()
            .map(|(index, field_def)| {
                let stored = response_data
                    .get(&field_def.data_key)
                    .cloned()
                    .unwrap_or_default();
                self.editor_value_from_server(index, &stored)
                    .map_err(|error| {
                        format!(
                            "Invalid stored value for '{}': {error}",
                            field_def.original_display_name
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.pending_post_operation = None;
        self.values = values;
        self.bump_edit_version();

        let id_str_opt = response_data
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("id"))
            .map(|(_, v)| v);

        if let Some(id_str) = id_str_opt {
            if let Ok(parsed_id) = id_str.parse::<i64>() {
                self.id = parsed_id;
            } else {
                tracing::error!(
                    "Failed to parse 'id' field '{}' for table {}.{}",
                    id_str,
                    self.profile_name,
                    self.table_name
                );
                self.id = 0;
            }
        } else {
            self.id = 0;
        }

        self.row_revision = response_data
            .get("row_revision")
            .and_then(|revision| revision.parse::<i64>().ok())
            .unwrap_or(0);

        self.current_position = record.position;
        self.loaded_position = record.position;
        self.sync_baseline();
        self.deactivate_autocomplete();
        self.link_display_map.clear();
        let link_hydrations = self
            .fields
            .iter()
            .enumerate()
            .filter_map(|(field_index, field)| {
                let link = self.resolved_links.get(&field.data_key)?;
                let saved = link.saved.as_ref()?;
                let stored_id = self.values.get(field_index)?.parse::<i64>().ok()?;
                (stored_id == link.id)
                    .then(|| (field_index, saved.row_display_values.clone(), link.id))
            })
            .collect::<Vec<_>>();
        for (field_index, display_values, id) in link_hydrations {
            self.apply_link_hydration(field_index, &display_values, id);
        }
        Ok(())
    }

    // NEW: Keep the rich suggestions methods for compatibility
    pub fn get_rich_suggestions(&self) -> Option<&[Hit]> {
        if self.autocomplete_active {
            Some(&self.autocomplete_suggestions)
        } else {
            None
        }
    }

    pub fn activate_rich_suggestions(&mut self, suggestions: Vec<Hit>) {
        self.autocomplete_suggestions = suggestions;
        self.autocomplete_active = !self.autocomplete_suggestions.is_empty();
        self.selected_suggestion_index = if self.autocomplete_active {
            Some(0)
        } else {
            None
        };
        self.autocomplete_loading = false;
    }

    // Legacy method compatibility
    pub fn fields(&self) -> Vec<&str> {
        self.fields
            .iter()
            .map(|f| f.display_name.as_str())
            .collect()
    }

    pub fn get_display_value_for_field(&self, index: usize) -> &str {
        if let Some(display_text) = self.link_display_map.get(&index) {
            return display_text.as_str();
        }
        self.values.get(index).map(|s| s.as_str()).unwrap_or("")
    }

    pub fn has_display_override(&self, index: usize) -> bool {
        self.link_display_map.contains_key(&index)
    }

    pub fn current_mode(&self) -> AppMode {
        self.app_mode
    }

    // Add missing methods that used to come from CanvasState trait
    pub fn has_unsaved_changes(&self) -> bool {
        self.has_unsaved_changes
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.has_unsaved_changes = changed;
    }

    #[cfg(feature = "validation")]
    pub fn set_validation_rules(
        &mut self,
        field_validations: Vec<Option<ValidationConfig>>,
        server_validations: Vec<Option<FieldValidation>>,
    ) {
        if field_validations.len() == self.fields.len()
            && server_validations.len() == self.fields.len()
        {
            self.field_validations = field_validations;
            self.server_validations = server_validations;
        } else {
            tracing::warn!(
                "Validation config count {}/{} != field count {} for {}.{}",
                field_validations.len(),
                server_validations.len(),
                self.fields.len(),
                self.profile_name,
                self.table_name
            );
        }
    }

    #[cfg(feature = "validation")]
    pub fn server_validation(&self, index: usize) -> Option<&FieldValidation> {
        self.server_validations.get(index)?.as_ref()
    }

    pub fn max_input_width_for_field(&self, index: usize) -> Option<u16> {
        self.validation_max_input_width_for_field(index)
    }

    #[cfg(feature = "validation")]
    fn validation_max_input_width_for_field(&self, index: usize) -> Option<u16> {
        let validation = self.server_validation(index)?;
        let limits = validation.limits.as_ref()?;
        if limits.max == 0 {
            return None;
        }

        let mask_literal_width = validation
            .mask
            .as_ref()
            .and_then(|mask| {
                let mut input_chars = mask.input_char.chars();
                let input_char = input_chars.next()?;
                input_chars.next().is_none().then(|| {
                    mask.pattern
                        .chars()
                        .filter(|ch| *ch != input_char)
                        .map(|ch| ch.width().unwrap_or(0) as u32)
                        .sum::<u32>()
                })
            })
            .unwrap_or(0);

        Some(
            limits
                .max
                .saturating_add(mask_literal_width)
                .min(u16::MAX as u32) as u16,
        )
    }

    #[cfg(not(feature = "validation"))]
    fn validation_max_input_width_for_field(&self, _index: usize) -> Option<u16> {
        None
    }

    // This is the MAPPING.
    // It figures out what the focus index means for this specific page.
    pub fn map_focus(&self, focus_index: usize) -> FocusTarget {
        if focus_index < self.fields.len() {
            FocusTarget::CanvasField(focus_index)
        } else {
            // TODO form have no buttons this never happens, fix later i dont have metal focus rn
            tracing::debug!("something is wrong bro");
            FocusTarget::CanvasField(focus_index)
        }
    }
}

// Step 2: Implement DataProvider for FormState
impl DataProvider for FormState {
    fn field_count(&self) -> usize {
        self.fields.len()
    }

    fn field_name(&self, index: usize) -> &str {
        &self.fields[index].display_name
    }

    fn field_value(&self, index: usize) -> &str {
        &self.values[index]
    }

    fn max_input_width(&self, index: usize) -> Option<u16> {
        self.max_input_width_for_field(index)
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        if self
            .fields
            .get(index)
            .map(|field| field.is_computed)
            .unwrap_or(false)
        {
            return;
        }
        if !self.filter_allows_value(index, &value) {
            return;
        }
        let changed = match self.values.get_mut(index) {
            Some(v) if *v != value => {
                *v = value;
                true
            }
            _ => false,
        };
        if changed {
            self.remember_sticky_value(index);
            self.clear_reference_display(index);
            self.bump_edit_version();
            self.recompute_unsaved_changes();
        }
    }

    fn field_visibility(
        &self,
        field_index: usize,
        context: FieldVisibilityContext,
    ) -> FieldVisibility {
        phone::extension_visibility(
            &self.fields,
            &self.values,
            self.phone_country,
            field_index,
            context,
        )
        .unwrap_or(FieldVisibility::Visible)
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        if self.is_filter_locked_field(field_index) {
            return false;
        }
        self.fields
            .get(field_index)
            .map(|f| f.is_link)
            .unwrap_or(false)
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if self.supports_suggestions(field_index) {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        if !self.supports_suggestions(field_index) {
            return Vec::new();
        }

        self.suggestion_items_for_hits(&self.autocomplete_suggestions, query)
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        _cursor_char: usize,
        suggestion: &SuggestionItem,
        _query: &tui_pages::canvas::SuggestionQuery,
    ) -> usize {
        let value = suggestion.value_to_store.clone();
        let display_parts = self
            .autocomplete_suggestions
            .iter()
            .find(|hit| hit.id.to_string() == value)
            .map(|hit| hit.row_display_values.clone());
        self.set_field_value(field_index, value.clone());
        if let Some(display_parts) = display_parts {
            if let Ok(id) = value.parse::<i64>() {
                self.apply_link_hydration(field_index, &display_parts, id);
            }
        } else {
            self.link_display_map
                .insert(field_index, suggestion.display_text.clone());
        }
        value.chars().count()
    }

    fn display_value(&self, index: usize) -> Option<&str> {
        self.link_display_map
            .get(&index)
            .map(|value| value.as_str())
    }

    fn field_semantic(&self, index: usize) -> Option<&dyn FieldSemantic> {
        self.field_semantics
            .get(index)?
            .as_ref()
            .map(|semantic| semantic as &dyn FieldSemantic)
    }

    // Provide the per-field canvas validation config derived from the
    // server-owned table validation document.
    #[cfg(feature = "validation")]
    fn validation_config(&self, index: usize) -> Option<ValidationConfig> {
        self.field_validations.get(index)?.clone()
    }

    fn is_computed_field(&self, field_index: usize) -> bool {
        self.fields
            .get(field_index)
            .map(|field| {
                field.is_computed
                    || (self.table_name == "ledger_accounts"
                        && self.id > 0
                        && matches!(field.data_key.as_str(), "account" | "denomination_currency"))
            })
            .unwrap_or(false)
    }

    fn computed_field_value(&self, field_index: usize) -> Option<String> {
        self.is_computed_field(field_index)
            .then(|| self.values.get(field_index).cloned())
            .flatten()
    }
}

impl Focusable for FormState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        // Buttons would be added by the page if needed
        vec![FocusTarget::CanvasField(0)] // Placeholder index
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ClientFieldSemantic, FieldBehaviour, FieldDefinition, FormFilter, FormState,
        LoadedFormRecord, ReferenceDisplayFields,
    };
    use crate::services::grpc_client::PostOperation;
    use common::proto::komp_ac::search::{ColumnConstraint, MatchMode, search_response::Hit};
    use std::collections::HashMap;
    use tui_pages::canvas::{
        AppMode, DataProvider, FieldSemantic, FieldVisibility, FieldVisibilityContext,
        JiffDateOrder, JiffFieldType, PhoneNumberCountry, SuggestionItem, SuggestionQuery,
    };
    #[cfg(feature = "validation")]
    use tui_pages::canvas::{DisplayMask, MaskStorageMode, ValidationConfigBuilder};

    fn semantic_field(data_type: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_type.to_string(),
            display_name: data_type.to_string(),
            data_key: data_type.to_string(),
            data_type: data_type.to_string(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    #[test]
    fn navigation_path_uses_the_profile_the_server_reported() {
        let mut via_palette =
            FormState::new("eco_test".to_string(), "a_tab1".to_string(), Vec::new());
        via_palette.owner_profile = "__global".to_string();
        assert_eq!(via_palette.navigation_path(), "__global/a_tab1");

        let mut via_continue =
            FormState::new("__global".to_string(), "a_tab1".to_string(), Vec::new());
        via_continue.owner_profile = "__global".to_string();
        assert_eq!(via_continue.navigation_path(), "__global/a_tab1");

        // A table the server reports no differently keeps the profile it was
        // opened through, which is the same name.
        let scoped = FormState::new("eco_test".to_string(), "b_tab1".to_string(), Vec::new());
        assert_eq!(scoped.navigation_path(), "eco_test/b_tab1");
    }

    #[test]
    fn resetting_new_row_discards_pending_post_operation() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("text")],
        );
        state.pending_post_operation = Some(PostOperation::new());

        state.reset_to_empty();

        assert!(state.pending_post_operation.is_none());
    }

    #[test]
    fn loaded_journal_is_retained_until_the_form_resets() {
        let mut state = FormState::new(
            "profile".to_string(),
            "accounting_table".to_string(),
            Vec::new(),
        );
        state
            .update_from_response(LoadedFormRecord {
                data: HashMap::from([
                    ("id".to_string(), "9".to_string()),
                    ("row_revision".to_string(), "1".to_string()),
                ]),
                resolved_links: HashMap::new(),
                position: 1,
                journal_id: Some(42),
            })
            .expect("row should load");

        assert_eq!(state.journal_id, Some(42));

        state.reset_to_empty();

        assert_eq!(state.journal_id, None);
    }

    #[cfg(feature = "validation")]
    #[test]
    fn formatted_mask_is_applied_only_at_server_boundary() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![named_semantic_field("code", "text")],
        );
        let mask = DisplayMask::new("###/##/##", '#')
            .with_template('_')
            .with_storage_mode(MaskStorageMode::Formatted);
        state.set_validation_rules(
            vec![Some(
                ValidationConfigBuilder::new()
                    .with_display_mask(mask)
                    .build(),
            )],
            vec![None],
        );

        for (raw, stored) in [("ab", "ab"), ("abc", "abc/"), ("abcdefg", "abc/de/fg")] {
            state.values[0] = raw.to_string();
            assert_eq!(state.canonical_server_value(0, raw).unwrap(), stored);

            let row = HashMap::from([
                ("id".to_string(), "1".to_string()),
                ("row_revision".to_string(), "1".to_string()),
                ("code".to_string(), stored.to_string()),
            ]);
            state
                .update_from_response(LoadedFormRecord::from_position_response(row, 1))
                .unwrap();
            assert_eq!(state.values[0], raw);
        }
    }

    #[test]
    fn new_row_reuses_pending_post_operation_until_reset() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("text")],
        );

        let first = state.post_operation();
        let retry = state.post_operation();

        assert_eq!(retry, first);
    }

    fn named_semantic_field(data_key: &str, data_type: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            data_type: data_type.to_string(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    #[test]
    fn resolves_and_reports_every_supported_typed_field() {
        let cases = [
            ("date", "2026-07-20", ("Weekday", "Monday")),
            ("phone", "+421905123456", ("Country", "SK")),
            ("iban", "SK3112000000198742637541", ("Bank", "1200")),
            (
                "email_address",
                "user@example.com",
                ("Domain", "example.com"),
            ),
            ("credit_card", "4539571147647251", ("Card type", "Visa")),
            ("gtin_13", "1498279802125", ("Format", "GTIN-13")),
        ];

        for (data_type, value, expected_fact) in cases {
            let mut state = FormState::new(
                "profile".to_string(),
                "table".to_string(),
                vec![semantic_field(data_type)],
            );
            state.values[0] = value.to_string();

            let (_, rows) = state
                .semantic_data_menu(0)
                .unwrap_or_else(|| panic!("missing semantic menu for {data_type}"));

            assert!(rows.contains(&("Type".to_string(), data_type.to_string())));
            assert!(
                !rows
                    .iter()
                    .any(|(label, _)| label == "Status" || label == "Error")
            );
            assert!(rows.contains(&(expected_fact.0.to_string(), expected_fact.1.to_string())));
        }
    }

    #[test]
    fn credit_card_menu_never_exposes_the_full_number() {
        let card_number = "4539571147647251";
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("credit_card")],
        );
        state.values[0] = card_number.to_string();

        let (_, rows) = state.semantic_data_menu(0).expect("credit-card data menu");

        assert!(!rows.iter().any(|(_, value)| value.contains(card_number)));
        assert!(rows.contains(&("Card type".to_string(), "Visa".to_string())));
    }

    #[test]
    fn authenticated_country_configures_phone_and_extension_group() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![
                named_semantic_field("work_phone", "phone"),
                named_semantic_field("work_phone_ext", "phone_extension"),
            ],
        );
        state.set_user_preferences(
            Some("Europe/Bratislava".to_string()),
            Some("sk".to_string()),
        );

        assert_eq!(state.phone_country, Some(PhoneNumberCountry::SK));
        assert!(matches!(
            state.field_semantics[0],
            Some(ClientFieldSemantic::Phone(phone))
                if phone.default_country() == Some(PhoneNumberCountry::SK)
        ));
        assert!(matches!(
            state.field_semantics[1],
            Some(ClientFieldSemantic::PhoneExtension(_))
        ));
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(Some(0))),
            FieldVisibility::Hidden
        );

        state.values[0] = "0905 123 456".to_string();
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(Some(0))),
            FieldVisibility::Visible
        );
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(None)),
            FieldVisibility::Hidden
        );

        state.values[1] = "123".to_string();
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(None)),
            FieldVisibility::Visible
        );

        let (_, rows) = state.semantic_data_menu(0).expect("phone data menu");
        assert!(rows.contains(&("Country".to_string(), "SK".to_string())));
        assert!(
            !rows
                .iter()
                .any(|(label, _)| label == "Status" || label == "Error")
        );
    }

    #[test]
    fn authenticated_timezone_is_reported_for_instant_fields() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("instant")],
        );
        state.set_user_preferences(
            Some("Europe/Bratislava".to_string()),
            Some("SK".to_string()),
        );
        state.values[0] = "2026-07-20 13:00:00".to_string();

        let (_, rows) = state.semantic_data_menu(0).expect("instant data menu");

        assert!(rows.contains(&("Timezone".to_string(), "Europe/Bratislava".to_string())));
        assert!(
            !rows
                .iter()
                .any(|(label, _)| label == "Status" || label == "Error")
        );
    }

    #[test]
    fn linked_row_versions_and_changes_are_available_in_the_data_menu() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer".to_string(),
                data_type: "BIGINT".to_string(),
                is_link: true,
                is_computed: false,
                link_target_table: Some("customers".to_string()),
            }],
        );
        state.resolved_links.insert(
            "customer".to_string(),
            common::proto::komp_ac::tables_data::ResolvedTableLink {
                id: 7,
                saved: Some(
                    common::proto::komp_ac::tables_data::ResolvedTableLinkVersion {
                        version: 2,
                        data: HashMap::from([("vat".to_string(), "123".to_string())]),
                        ..Default::default()
                    },
                ),
                status: common::proto::komp_ac::tables_data::ResolvedTableLinkStatus::Superseded
                    as i32,
                newer: Some(
                    common::proto::komp_ac::tables_data::ResolvedTableLinkUpdate {
                        version: 7,
                        data: HashMap::from([("vat".to_string(), "456".to_string())]),
                        changed_fields: vec!["vat".to_string()],
                        ..Default::default()
                    },
                ),
            },
        );

        let (_, rows) = state.semantic_data_menu(0).expect("link data menu");

        assert!(rows.contains(&("Saved version".to_string(), "2".to_string())));
        assert!(rows.contains(&("Current version".to_string(), "7".to_string())));
        assert!(rows.contains(&("vat changed".to_string(), "123 → 456".to_string())));

        let link = state.resolved_links.get_mut("customer").unwrap();
        link.status = common::proto::komp_ac::tables_data::ResolvedTableLinkStatus::Deleted as i32;
        link.newer = None;
        let (_, deleted_rows) = state.semantic_data_menu(0).expect("deleted link data menu");
        assert!(deleted_rows.contains(&("Status".to_string(), "Current row deleted".to_string(),)));
        assert!(
            !deleted_rows
                .iter()
                .any(|(label, _)| label == "Current version")
        );
    }

    #[test]
    fn client_instant_has_fixed_compact_and_formatted_capacities() {
        let semantic = ClientFieldSemantic::Jiff(
            JiffFieldType::Instant { precision: 3 }.with_date_order(JiffDateOrder::YearMonthDay),
        );

        assert!(
            !semantic
                .input_capacity("20260720123456789")
                .unwrap()
                .is_exceeded()
        );
        assert!(
            semantic
                .input_capacity("202607201234567890")
                .unwrap()
                .is_exceeded()
        );
        assert!(
            !semantic
                .input_capacity("2026-07-20 12:34:56.123")
                .unwrap()
                .is_exceeded()
        );
        assert!(
            semantic
                .input_capacity("2026-07-20 12:34:56.1234")
                .unwrap()
                .is_exceeded()
        );
    }

    #[test]
    fn plain_field_menu_falls_back_to_the_column_type() {
        let state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("money")],
        );

        let (title, rows) = state.semantic_data_menu(0).expect("plain-field data menu");

        assert_eq!(title, "money");
        assert_eq!(rows, vec![("Type".to_string(), "money".to_string())]);
    }

    #[test]
    fn plain_field_menu_does_not_echo_the_entered_value() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("boolean")],
        );
        state.values[0] = "true".to_string();

        let (_, rows) = state.semantic_data_menu(0).expect("boolean data menu");

        assert_eq!(rows, vec![("Type".to_string(), "boolean".to_string())]);
    }

    #[test]
    fn forms_start_in_normal_mode() {
        let state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Name".to_string(),
                display_name: "Name".to_string(),
                data_key: "name".to_string(),
                data_type: "text".to_string(),
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        assert_eq!(state.current_mode(), AppMode::Nor);
    }

    #[cfg(feature = "validation")]
    #[test]
    fn max_input_width_uses_validation_max_limit() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Code".to_string(),
                display_name: "Code".to_string(),
                data_key: "code".to_string(),
                data_type: "text".to_string(),
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        state.set_validation_rules(
            vec![None],
            vec![Some(
                common::proto::komp_ac::table_validation::FieldValidation {
                    data_key: "code".to_string(),
                    limits: Some(common::proto::komp_ac::table_validation::CharacterLimits {
                        min: 0,
                        max: 12,
                        warn_at: None,
                        count_mode: common::proto::komp_ac::table_validation::CountMode::Chars
                            as i32,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                },
            )],
        );

        assert_eq!(state.max_input_width_for_field(0), Some(12));
    }

    #[cfg(feature = "validation")]
    #[test]
    fn max_input_width_includes_mask_literals() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Phone".to_string(),
                display_name: "Phone".to_string(),
                data_key: "phone".to_string(),
                data_type: "text".to_string(),
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        state.set_validation_rules(
            vec![None],
            vec![Some(
                common::proto::komp_ac::table_validation::FieldValidation {
                    data_key: "phone".to_string(),
                    limits: Some(common::proto::komp_ac::table_validation::CharacterLimits {
                        min: 0,
                        max: 10,
                        warn_at: None,
                        count_mode: common::proto::komp_ac::table_validation::CountMode::Chars
                            as i32,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: Some(common::proto::komp_ac::table_validation::DisplayMask {
                        pattern: "(###) ###-####".to_string(),
                        input_char: "#".to_string(),
                        template_char: None,
                        storage_mode: None,
                    }),
                    required: false,
                    locked: false,
                },
            )],
        );

        assert_eq!(state.max_input_width_for_field(0), Some(14));
    }

    #[cfg(feature = "validation")]
    #[test]
    fn max_input_width_ignores_unbounded_validation_limit() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Code".to_string(),
                display_name: "Code".to_string(),
                data_key: "code".to_string(),
                data_type: "text".to_string(),
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        state.set_validation_rules(
            vec![None],
            vec![Some(
                common::proto::komp_ac::table_validation::FieldValidation {
                    data_key: "code".to_string(),
                    limits: Some(common::proto::komp_ac::table_validation::CharacterLimits {
                        min: 0,
                        max: 0,
                        warn_at: None,
                        count_mode: common::proto::komp_ac::table_validation::CountMode::Chars
                            as i32,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                },
            )],
        );

        assert_eq!(state.max_input_width_for_field(0), None);
    }

    #[test]
    fn reverting_edit_to_baseline_clears_unsaved_marker() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Name".to_string(),
                display_name: "Name".to_string(),
                data_key: "name".to_string(),
                data_type: "text".to_string(),
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        // Load a record so "Alice" becomes the saved baseline.
        state.values[0] = "Alice".to_string();
        state.sync_baseline();
        assert!(!state.has_unsaved_changes());

        // Editing away from the baseline shows the marker.
        state.set_field_value(0, "Bob".to_string());
        assert!(state.has_unsaved_changes());

        // Reverting back to the baseline clears it again.
        state.set_field_value(0, "Alice".to_string());
        assert!(!state.has_unsaved_changes());
    }

    #[test]
    fn link_fields_expose_canvas_suggestions_and_store_selected_id() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                data_type: "int8".to_string(),
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );
        state.autocomplete_suggestions = vec![Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"name":"Acme"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        }];

        let suggestions = state.fetch_suggestions_sync(0, "ac");
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value_to_store, "42");

        let cursor = state.accept_suggestion(
            0,
            0,
            &SuggestionItem::new("Acme:42", "42"),
            &SuggestionQuery::whole_field("ac"),
        );

        assert_eq!(cursor, 2);
        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.display_value(0), Some("Acme:42"));
        assert!(state.has_unsaved_changes());
    }

    #[test]
    fn additional_link_display_values_populate_read_only_fields() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "customer".to_string(),
                    display_name: "customer".to_string(),
                    data_key: "customer_id".to_string(),
                    data_type: "int8".to_string(),
                    is_link: true,
                    is_computed: false,
                    link_target_table: Some("customer".to_string()),
                },
                FieldDefinition {
                    original_display_name: "customer.long_name".to_string(),
                    display_name: "customer.long_name [auto]".to_string(),
                    data_key: "__link_display_customer_id_1".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                },
            ],
        );
        state.set_reference_displays(vec![ReferenceDisplayFields {
            reference_field: 0,
            read_only_fields: vec![1],
        }]);
        state.set_table_scripts(Vec::new());
        state.autocomplete_suggestions = vec![Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"short_name":"ACME","long_name":"Acme Corporation"}"#
                .to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["ACME".to_string(), "Acme Corporation".to_string()],
            row_display_columns: vec!["short_name".to_string(), "long_name".to_string()],
            position: None,
            ..Default::default()
        }];

        state.accept_suggestion(
            0,
            0,
            &SuggestionItem::new("ACME Acme Corporation:42", "42"),
            &SuggestionQuery::whole_field("acme"),
        );

        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.display_value(0), Some("ACME:42"));
        assert_eq!(state.field_value(1), "Acme Corporation");
        assert!(state.is_computed_field(1));
        assert_eq!(state.field_name(1), "customer.long_name [auto]");
        assert_eq!(
            state.canonical_row_data().unwrap(),
            HashMap::from([("customer_id".to_string(), "42".to_string())])
        );

        state.set_field_value(0, String::new());
        assert_eq!(state.field_value(1), "");
    }

    #[test]
    fn quantity_ledger_field_remains_auto_and_is_not_submitted() {
        let mut state = FormState::new(
            "profile".to_string(),
            "products".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "name".to_string(),
                    display_name: "name".to_string(),
                    data_key: "name".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
                FieldDefinition {
                    original_display_name: "stock".to_string(),
                    display_name: "stock [auto]".to_string(),
                    data_key: "stock".to_string(),
                    data_type: "int".to_string(),
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                },
            ],
        );
        state.set_quantity_ledger_fields(vec![1]);
        state.set_table_scripts(Vec::new());

        assert_eq!(state.field_value(1), "0");
        assert!(state.is_computed_field(1));
        assert_eq!(state.field_name(1), "stock [auto]");

        state.set_field_value(0, "Widget".to_string());
        assert_eq!(
            state.canonical_row_data().unwrap(),
            HashMap::from([("name".to_string(), "Widget".to_string())])
        );

        state.reset_to_empty();
        assert_eq!(state.field_value(0), "");
        assert_eq!(state.field_value(1), "0");
        assert!(!state.has_unsaved_changes());
    }

    #[test]
    fn link_display_survives_reloading_the_record() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                data_type: "int8".to_string(),
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );

        // The user picks "Acme" from the picker: the id is stored, the name is shown.
        state.accept_suggestion(
            0,
            0,
            &SuggestionItem::new("Acme:42", "42"),
            &SuggestionQuery::whole_field("ac"),
        );
        assert_eq!(state.get_display_value_for_field(0), "Acme:42");

        // Navigate away and back: the server sends the raw foreign key.
        let mut row = std::collections::HashMap::new();
        row.insert("id".to_string(), "7".to_string());
        row.insert("customer_id".to_string(), "42".to_string());
        state
            .update_from_response(super::LoadedFormRecord::from_position_response(row, 1))
            .unwrap();

        // The loaded record names the link's target table and id, so the
        // referenced row can be looked up.
        let pending = state.pending_link_hydrations();
        assert_eq!(
            pending,
            vec![super::PendingLinkHydration {
                field_index: 0,
                table_name: "customer".to_string(),
                id: 42,
                version: 0,
            }]
        );

        // Applying what that lookup returns restores the name.
        state.apply_link_hydration(0, &["Acme".to_string()], 42);

        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.get_display_value_for_field(0), "Acme:42");
    }

    #[test]
    fn an_already_named_link_is_not_looked_up_again() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                data_type: "int8".to_string(),
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );

        state.set_field_value(0, "42".to_string());
        assert_eq!(state.pending_link_hydrations().len(), 1);

        state.apply_link_hydration(0, &["Acme".to_string()], 42);
        assert!(state.pending_link_hydrations().is_empty());
    }

    #[test]
    fn an_empty_link_field_has_nothing_to_look_up() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                data_type: "int8".to_string(),
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );

        assert!(state.pending_link_hydrations().is_empty());

        state.set_field_value(0, "not a row id".to_string());
        assert!(state.pending_link_hydrations().is_empty());
    }

    #[test]
    fn relationship_filter_prefills_and_locks_its_foreign_key() {
        let mut state = FormState::new(
            "profile".to_string(),
            "items".to_string(),
            vec![FieldDefinition {
                original_display_name: "orders".to_string(),
                display_name: "orders".to_string(),
                data_key: "orders_id".to_string(),
                data_type: "int8".to_string(),
                is_link: true,
                is_computed: false,
                link_target_table: Some("orders".to_string()),
            }],
        );
        state.active_filter = Some(FormFilter {
            free_query: String::new(),
            constraints: vec![ColumnConstraint {
                column: "orders_id".to_string(),
                query: "42".to_string(),
                mode: MatchMode::Exact as i32,
            }],
            order: None,
            locked_values: HashMap::from([("orders_id".to_string(), "42".to_string())]),
        });

        state.apply_filter_locked_values();
        assert_eq!(state.field_value(0), "42");
        assert!(state.has_unsaved_changes());
        assert!(!state.supports_suggestions(0));

        state.set_field_value(0, "99".to_string());
        assert_eq!(state.field_value(0), "42");
    }

    fn new_row_fixture() -> FormState {
        let mut state = FormState::new(
            "profile".to_string(),
            "items".to_string(),
            ["orders_id", "name", "stock"]
                .into_iter()
                .map(|name| FieldDefinition {
                    original_display_name: name.to_string(),
                    display_name: name.to_string(),
                    data_key: name.to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                })
                .collect(),
        );
        state.set_quantity_ledger_fields(vec![2]);
        state
    }

    #[test]
    fn begin_new_row_restores_filter_locked_values_as_unsaved() {
        let mut state = new_row_fixture();
        state.active_filter = Some(FormFilter {
            free_query: String::new(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::from([("orders_id".to_string(), "42".to_string())]),
        });
        state.set_field_value(1, "Widget".to_string());
        state.total_count = 7;
        state.current_position = 3;

        state.begin_new_row();

        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.field_value(1), "");
        assert!(state.has_unsaved_changes());
        assert_eq!(state.total_count, 7);
        assert_eq!(state.current_position, 8);
    }

    #[test]
    fn begin_new_row_keeps_the_defaults_reset_to_empty_installs() {
        let mut state = new_row_fixture();
        state.set_field_value(1, "Widget".to_string());

        state.begin_new_row();

        assert_eq!(state.field_value(2), "0");
    }

    #[test]
    fn begin_new_row_without_a_filter_leaves_a_clean_empty_row() {
        let mut state = new_row_fixture();
        state.id = 12;
        state.set_field_value(1, "Widget".to_string());

        state.begin_new_row();

        assert_eq!(state.id, 0);
        assert_eq!(state.field_value(0), "");
        assert_eq!(state.field_value(1), "");
        assert!(!state.has_unsaved_changes());
    }

    fn invoice_lines_fixture() -> FormState {
        let mut state = FormState::new(
            "sales".to_string(),
            "invoice_lines".to_string(),
            vec![
                named_semantic_field("document_number", "text"),
                named_semantic_field("line_number", "text"),
                named_semantic_field("issue_date", "date"),
                named_semantic_field("item_code", "text"),
            ],
        );
        state.carry_rules = [
            ("document_number", FieldBehaviour::Copy),
            ("line_number", FieldBehaviour::Increment),
            ("issue_date", FieldBehaviour::Today),
        ]
        .into_iter()
        .map(|(data_key, rule)| (data_key.to_string(), rule))
        .collect();
        // A saved row: the one a new row carries from.
        state.id = 44;
        state
    }

    fn today_compact() -> String {
        jiff::Zoned::now().date().strftime("%Y%m%d").to_string()
    }

    #[test]
    fn a_new_row_copies_increments_and_dates_the_fields_it_was_told_to() {
        let mut state = invoice_lines_fixture();
        state.set_field_value(0, "INV-2026-0044".to_string());
        state.set_field_value(1, "009".to_string());
        state.set_field_value(3, "SKU-1".to_string());

        state.begin_new_row();

        assert_eq!(state.field_value(0), "INV-2026-0044");
        assert_eq!(state.field_value(1), "010");
        assert_eq!(state.field_value(2), today_compact());
        // No rule, so the field is left the way a new row found it.
        assert_eq!(state.field_value(3), "");
        assert!(state.has_unsaved_changes());
    }

    #[test]
    fn a_field_with_nothing_to_carry_from_stays_empty() {
        let mut state = invoice_lines_fixture();
        state.carry_rules.remove("issue_date");

        state.begin_new_row();

        assert_eq!(state.field_value(0), "");
        assert_eq!(state.field_value(1), "");
        assert!(!state.has_unsaved_changes());
    }

    #[test]
    fn increment_leaves_a_value_it_cannot_raise() {
        let mut state = invoice_lines_fixture();
        state.carry_rules.remove("issue_date");
        state.set_field_value(1, "draft".to_string());

        state.begin_new_row();

        assert_eq!(state.field_value(1), "");
    }

    #[test]
    fn the_new_row_fingerprint_moves_when_only_the_date_has() {
        let state = invoice_lines_fixture();
        let today = jiff::civil::date(2026, 8, 16);
        let tomorrow = jiff::civil::date(2026, 8, 17);

        // The fixture has a `today` rule, so a new day is a different new row
        // even though nothing else about the form moved.
        assert_ne!(
            state.new_row_fingerprint_on(today),
            state.new_row_fingerprint_on(tomorrow)
        );
    }

    #[test]
    fn a_form_that_never_asks_for_the_date_is_not_stirred_by_it() {
        let mut state = invoice_lines_fixture();
        state.carry_rules.remove("issue_date");

        assert_eq!(
            state.new_row_fingerprint_on(jiff::civil::date(2026, 8, 16)),
            state.new_row_fingerprint_on(jiff::civil::date(2026, 8, 17))
        );
    }

    #[test]
    fn the_new_row_fingerprint_moves_when_a_source_does() {
        let state = invoice_lines_fixture();
        let today = jiff::civil::date(2026, 8, 16);

        let mut restuck = state.clone();
        restuck
            .sticky_values
            .insert("item_code".to_string(), "SKU-8841".to_string());
        assert_ne!(
            state.new_row_fingerprint_on(today),
            restuck.new_row_fingerprint_on(today)
        );

        let mut reruled = state.clone();
        reruled
            .carry_rules
            .insert("item_code".to_string(), FieldBehaviour::Sticky);
        assert_ne!(
            state.new_row_fingerprint_on(today),
            reruled.new_row_fingerprint_on(today)
        );
    }

    #[test]
    fn today_lands_on_a_datetime_field_at_the_start_of_the_day() {
        let mut state = FormState::new(
            "sales".to_string(),
            "invoice_lines".to_string(),
            vec![named_semantic_field("created_at", "user_datetime")],
        );
        state
            .carry_rules
            .insert("created_at".to_string(), FieldBehaviour::Today);
        state.id = 44;

        state.begin_new_row();

        assert_eq!(state.field_value(0), format!("{}000000", today_compact()));
    }

    #[test]
    fn clearing_a_new_row_and_starting_it_again_carries_the_same_values() {
        let mut state = invoice_lines_fixture();
        state.set_field_value(0, "INV-2026-0044".to_string());
        state.set_field_value(1, "009".to_string());

        state.begin_new_row();
        // What reverting a new entry does.
        state.begin_new_row();

        assert_eq!(state.field_value(0), "INV-2026-0044");
        assert_eq!(state.field_value(1), "010");
    }

    #[test]
    fn sticky_hands_back_the_last_value_the_user_entered() {
        let mut state = invoice_lines_fixture();
        state
            .carry_rules
            .insert("item_code".to_string(), FieldBehaviour::Sticky);
        // Typed on one row, then a different row is loaded over it.
        state.set_field_value(3, "SKU-8841".to_string());
        state
            .update_from_response(LoadedFormRecord::from_position_response(
                HashMap::from([("item_code".to_string(), "SKU-2".to_string())]),
                1,
            ))
            .expect("row loads");

        state.begin_new_row();

        assert_eq!(state.field_value(3), "SKU-8841");
    }

    #[test]
    fn a_rule_never_overwrites_a_filter_locked_field() {
        let mut state = invoice_lines_fixture();
        state
            .carry_rules
            .insert("document_number".to_string(), FieldBehaviour::Copy);
        state.active_filter = Some(FormFilter {
            free_query: String::new(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::from([(
                "document_number".to_string(),
                "INV-2026-0100".to_string(),
            )]),
        });
        state.values[0] = "INV-2026-0044".to_string();

        state.begin_new_row();

        assert_eq!(state.field_value(0), "INV-2026-0100");
    }

    #[test]
    fn a_rule_never_writes_a_computed_field() {
        let mut state = invoice_lines_fixture();
        state.fields[0].is_computed = true;
        state.values[0] = "INV-2026-0044".to_string();

        state.begin_new_row();

        assert_eq!(state.field_value(0), "");
    }
}
