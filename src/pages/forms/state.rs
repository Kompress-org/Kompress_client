use common::proto::kompress::tables_data::ValueOverride;
// src/pages/forms/state.rs

use crate::config::form_navigation::UnfilteredNavigationMode;
use crate::pages::forms::behaviour::{NewRowField, NewRowSources, carry_fields, resolve_new_row_values};
use crate::pages::forms::decimal::{self, DecimalField};
use crate::pages::forms::phone;
use crate::pages::forms::scripts::{FormTableScript, ScriptDependencyCache};
use crate::services::grpc_client::{GrpcClient, PostOperation};
use common::carry::{CarryDestination, CarryRule, CarryRules};
use common::proto::kompress::accounting::{AccountingPeriod, AccountingPeriodStatus};
use common::proto::kompress::search::search_response::Hit;
use common::proto::kompress::search::{ChildConstraint, ColumnConstraint, LinkedConstraint, SearchOrder};
#[cfg(feature = "validation")]
use common::proto::kompress::table_validation::FieldValidation;
use common::proto::kompress::table_definition::{LinkMode, MoneyRounding};
use common::proto::kompress::tables_data::{ResolvedTableLink, ResolvedTableLinkStatus};
use email_address::EmailAddress;
use iban::{Iban, IbanLike};
use jiff::civil;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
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
    pub field_type: common::field_type::FieldType,
    pub is_link: bool,
    pub is_computed: bool,
    pub link_target_table: Option<String>,
}

include!("semantics.rs");

#[derive(Debug, Clone)]
pub struct FormState {
    pub is_search: bool,
    pub id: i64,
    pub row_revision: i64,
    pub journal_id: Option<i64>,
    pub profile_name: String,
    /// The profile the server stores this table in, as the server reported it.
    /// Equal to `profile_name` except for a global table, which is visible from
    /// every profile but belongs to only one.
    pub owner_profile: String,
    pub owner_link_column: Option<String>,
    pub reload_warning: Option<String>,
    pub field_state_labels: HashMap<String, String>,
    pub table_name: String,
    pub is_global: bool,
    pub confirm_versioned_update: bool,
    pub confirmed_affected_profiles: Vec<String>,
    pub change_review: Option<common::proto::kompress::tables_data::RecordChangeReview>,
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
    pub filter_position: Option<u64>,
    pub active_filter: Option<FormFilter>,
    /// Navigation/numbering model used when `active_filter` is absent.
    pub unfiltered_navigation: UnfilteredNavigationMode,
    pub fields: Vec<FieldDefinition>,
    pub money_groups: Vec<common::money_layout::MoneyGroup>,
    pub currency_source_links: HashMap<String, String>,
    pub paired_currencies: HashMap<String, String>,
    pub fixed_currencies: HashMap<String, String>,
    pub field_semantics: Vec<Option<ClientFieldSemantic>>,
    pub user_timezone: Option<String>,
    pub phone_country: Option<PhoneNumberCountry>,
    pub jiff_date_order: JiffDateOrder,
    /// `[date_words]` from config.toml: words a date field reads as a date.
    pub date_words: kompress_app::date_words::DateWords,
    /// The profile's accounting period, which completes a date typed as `0101`.
    pub accounting_year: Option<kompress_app::short_date::AccountingYear>,
    pub values: Vec<String>,
    /// Saved values and the automatic values behind saved manual choices.
    /// An edit can change the choice without changing the displayed value.
    pub baseline_values: Vec<String>,
    pub baseline_manual: HashMap<String, String>,
    pub has_unsaved_changes: bool,
    pub pending_post_operation: Option<PostOperation>,
    pub conversions: Vec<super::conversion_info::FormConversion>,
    pub conversion_previews: HashMap<usize, super::conversion_info::ConversionPreview>,
    pub conversion_preview_display: HashMap<usize, String>,
    pub(crate) draft_conversion_labels: HashMap<String, String>,
    pub conversion_preview_pending: bool,
    pub custom_rate_dates: HashMap<i64, String>,
    pub conversion_proofs: HashMap<i64, super::conversion_info::ProofDetails>,
    pub changed_rates: Vec<common::proto::kompress::exchange_rates::ChangedRate>,
    pub autocomplete_active: bool,
    pub autocomplete_suggestions: Vec<Hit>,
    pub(crate) suggestion_catalog: Vec<CatalogSuggestionTable>,
    pub(crate) option_suggestions: HashMap<usize, Vec<SuggestionItem>>,
    pub company_source_fields: HashMap<usize, (usize, HashMap<String, common::proto::kompress::companies::CompanyDirectory>)>,
    pub company_autocomplete: super::companies::CompanyAutocomplete,
    pub selected_suggestion_index: Option<usize>,
    pub autocomplete_loading: bool,
    pub link_display_map: HashMap<usize, String>,
    pub resolved_links: HashMap<String, ResolvedTableLink>,
    pub link_modes: HashMap<String, LinkMode>,
    /// What each column is, keyed by data key, as `kompress_app::field_info`
    /// works it out from the schema. Empty until a table view loads it.
    pub column_info: HashMap<String, kompress_app::field_info::ColumnInfo>,
    pub(crate) accounting_period_details: Option<AccountingPeriodDetails>,
    pub reference_displays: HashMap<usize, ReferenceDisplayFields>,
    pub child_references: HashMap<usize, ChildReferenceField>,
    pub child_reference_profile: String,
    pub child_count_request: Option<std::sync::Arc<()>>,
    pub child_counts_pending: bool,
    pub quantity_ledger_fields: HashSet<usize>,
    pub server_owned_fields: HashSet<usize>,
    pub read_only_fields: HashSet<usize>,
    pub link_projection_fields: HashMap<usize, Vec<(usize, String)>>,
    /// Per link field with projections, the linked row its projected values belong to.
    pub link_projection_states: HashMap<usize, LinkProjectionState>,
    /// Every link of the table that copies values, including copied columns the
    /// form does not show. A save resolves them as the server does.
    pub linked_value_sources: Vec<kompress_app::scripts::LinkedValueSource>,
    /// Copied values a save loaded for columns the form does not show.
    pub hidden_linked_values: HashMap<String, String>,
    pub app_mode: AppMode,
    pub value_overrides: HashMap<String, super::scripts::FormOverride>,
    pub table_scripts: Vec<FormTableScript>,
    pub related_row_cache: HashMap<String, HashMap<String, String>>,
    pub script_dependency_cache: ScriptDependencyCache,
    /// The loaded row as stored, including columns the form does not show.
    /// Scripts read those columns from here; it is empty on a new row.
    pub stored_row_data: HashMap<String, String>,
    /// Script results for targets the form does not show, set by every recompute.
    /// A save submits them, because the server checks every script target.
    pub hidden_script_values: HashMap<String, String>,
    pub table_column_types: HashMap<String, HashMap<String, common::field_type::FieldType>>,
    pub column_money_rounding: HashMap<String, MoneyRounding>,
    pub table_column_currencies: HashMap<String, HashMap<String, String>>,
    pub computed_recompute_version: u64,
    pub edit_version: u64,
    /// The table's server-stored rules for filling new rows.
    pub carry_rules: CarryRules,
    /// Revision of the table settings used to save changes to the carry rules.
    pub table_row_version: i64,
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
    pub companies: Option<Vec<common::proto::kompress::companies::CompanySuggestion>>,
    pub company_generation: Option<(std::sync::Arc<std::sync::atomic::AtomicU64>, u64)>,
}

#[derive(Debug, Clone)]
pub(crate) struct AccountingPeriodDetails {
    id: i64,
    start: civil::Date,
    end: civil::Date,
    status: AccountingPeriodStatus,
}

#[derive(Debug, Clone)]
pub struct LoadedFormRecord {
    field_states: HashMap<String, common::proto::kompress::tables_data::FieldState>,
    value_overrides: Vec<ValueOverride>,
    data: HashMap<String, String>,
    resolved_links: HashMap<String, ResolvedTableLink>,
    position: u64,
    journal_id: Option<i64>,
}

pub(super) fn journal_id_from_module_records(
    records: &[common::proto::kompress::common::ModuleRecordReference],
) -> Option<i64> {
    records
        .iter()
        .find(|record| record.module_id == "accounting" && record.table_name == "journal_books")
        .map(|record| record.record_id)
        .filter(|id| *id > 0)
}

impl LoadedFormRecord {
    pub fn with_value_overrides(mut self, values: Vec<ValueOverride>) -> Self {
        self.value_overrides = values;
        self
    }

    pub fn from_position_response(data: HashMap<String, String>, position: u64) -> Self {
        Self {
            field_states: HashMap::new(),
            value_overrides: Vec::new(),
            data,
            resolved_links: HashMap::new(),
            position,
            journal_id: None,
        }
    }

    pub fn from_table_response(
        response: common::proto::kompress::tables_data::GetTableDataResponse,
        position: u64,
    ) -> Self {
        Self {
            field_states: response.field_states,
            value_overrides: response.value_overrides,
            data: response.data,
            resolved_links: response.resolved_links,
            position,
            journal_id: journal_id_from_module_records(&response.module_records),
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

/// Which linked row a link field's projected values belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkProjectionState {
    /// The projected values are being loaded from this row.
    Loading(i64),
    /// The projected values show this row.
    Loaded(i64),
    /// Loading this row failed; it is not retried until the link changes.
    Failed(i64),
}

impl LinkProjectionState {
    pub fn id(self) -> i64 {
        match self {
            Self::Loading(id) | Self::Loaded(id) | Self::Failed(id) => id,
        }
    }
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
    pub linked: Vec<LinkedConstraint>,
    pub children: Vec<ChildConstraint>,
    /// The browsing profile in which the child constraints were entered.
    pub child_reference_profile: Option<String>,
    pub order: Option<SearchOrder>,
    /// Values a relationship filter must apply to every new row in its scope.
    pub locked_values: HashMap<String, String>,
}

impl FormFilter {
    pub fn profile_name<'a>(&'a self, form_profile: &'a str) -> &'a str {
        self.child_reference_profile.as_deref().unwrap_or(form_profile)
    }

    pub fn restricts_rows(&self) -> bool {
        !self.free_query.trim().is_empty() || !self.constraints.is_empty() || !self.linked.is_empty() || !self.children.is_empty()
    }
}

include!("state/core.rs");
include!("state/schema.rs");
include!("state/new_row.rs");
include!("state/references.rs");
include!("state/view.rs");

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
        if self.is_search {
            if let Some(field) = self.values.get_mut(index) {
                *field = value;
            }
            self.link_display_map.remove(&index);
            super::search::repeat_child_slot(self, index);
            return;
        }
        if self.conversion_field_locked(index) { return; }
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
            super::scripts::mark_value_override(self, index);
            super::scripts::clear_dependent_script_fields(self, index);
            self.currency_source_changed(index);
            self.conversion_input_changed(index);
            self.clear_company_for_source(index);
            if super::companies::is_company_field(self, index) {
                self.company_autocomplete.edit(index);
            }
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
        if self.is_filter_locked_field(field_index) || self.conversion_field_locked(field_index) {
            return false;
        }
        self.fields
            .get(field_index)
            .map(|field| {
                field.is_link
                    || self.has_catalog_suggestions(field_index)
                    || self.option_suggestions.contains_key(&field_index)
                    || super::revaluation::has_choices(&field.field_type)
            })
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
        if let Some(suggestions) = self.catalog_suggestion_items(field_index) {
            let query = query.trim().to_lowercase();
            return suggestions
                .into_iter()
                .filter(|item| {
                    query.is_empty()
                        || item.display_text.to_lowercase().contains(&query)
                        || item.value_to_store.to_lowercase().contains(&query)
                })
                .cloned()
                .collect();
        }
        if super::companies::is_company_field(self, field_index) {
            return self
                .company_autocomplete
                .suggestion_items(field_index, query);
        }

        if let Some(field) = self.fields.get(field_index)
            && super::revaluation::has_choices(&field.field_type)
        {
            return super::revaluation::suggestions(&field.field_type, query);
        }
        let hits = self.autocomplete_suggestions.iter().filter(|hit| self.rate_hit_allowed(field_index, hit)).cloned().collect::<Vec<_>>();
        self.suggestion_items_for_hits(&hits, query)
    }

    fn suggestion_completion(
        &self,
        field_index: usize,
        typed: &str,
        suggestion: &SuggestionItem,
    ) -> Option<String> {
        if self.has_catalog_suggestions(field_index)
            || self.option_suggestions.contains_key(&field_index)
            || super::companies::is_company_field(self, field_index)
        {
            return super::companies::completion_suffix(typed, &suggestion.display_text);
        }
        suggestion
            .value_to_store
            .strip_prefix(typed)
            .filter(|rest| !rest.is_empty())
            .map(str::to_string)
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        _cursor_char: usize,
        suggestion: &SuggestionItem,
        _query: &tui_pages::canvas::SuggestionQuery,
    ) -> usize {
        if super::companies::accept(self, field_index, suggestion) {
            return self.values[field_index].chars().count();
        }
        let value = suggestion.value_to_store.clone();
        if self.conversions.iter().any(|conversion| conversion.rate == Some(field_index)) {
            if let Some(hit) = self.autocomplete_suggestions.iter().find(|hit| hit.id.to_string() == value) {
                if !self.rate_hit_allowed(field_index, hit) { return self.values[field_index].chars().count(); }
                if let Ok(data) = serde_json::from_str::<HashMap<String, serde_json::Value>>(&hit.content_json)
                    && let Some(date) = data.get("rate_date").and_then(serde_json::Value::as_str)
                {
                    self.custom_rate_dates.insert(hit.id, date.to_string());
                }
            }
        }
        if self
            .fields
            .get(field_index)
            .is_some_and(|field| !field.is_link)
        {
            self.set_field_value(field_index, value.clone());
            return value.chars().count();
        }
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
        if self.is_computed_field(index) && let Some(warning) = &self.reload_warning {
            return Some(warning);
        }
        if let Some(label) = self.field_state_label(index) { return Some(label); }
        self.conversion_preview_display.get(&index).or_else(|| self.link_display_map.get(&index))
            .map(|value| value.as_str())
            .or_else(|| {
                self.catalog_suggestion_items(index)?
                    .into_iter()
                    .find(|item| self.values.get(index) == Some(&item.value_to_store))
                    .map(|item| item.display_text.as_str())
            })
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
        self.conversion_field_locked(field_index) || self.fields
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
        if self.is_computed_field(field_index) && let Some(warning) = &self.reload_warning {
            return Some(warning.clone());
        }
        if let Some(label) = self.field_state_label(field_index) { return Some(label.to_owned()); }
        if let Some(value) = self.conversion_preview_display.get(&field_index) { return Some(value.clone()); }
        self.is_computed_field(field_index)
            .then(|| self.values.get(field_index).cloned())
            .flatten()
    }
}

#[cfg(test)]
include!("state/tests.rs");
