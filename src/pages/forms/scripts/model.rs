pub use kompress_app::scripts::{
    TableScript as FormTableScript, ScriptDependency as FormScriptDependency,
    ScriptDependencyKind as FormScriptDependencyKind, ScriptDependencyCache,
    scripts_from_response as form_scripts_from_response,
};
use kompress_app::scripts::prepare_client_script_context;
#[cfg(test)]
use kompress_app::scripts::HydratedScriptValue;

#[derive(Debug, Clone, Default)]
pub struct FormComputedProvider {
    current_table: String,
    field_index_by_key: HashMap<String, usize>,
    scripts_by_target_index: HashMap<usize, FormTableScript>,
    script_dependency_cache: ScriptDependencyCache,
    table_column_types: HashMap<String, HashMap<String, common::field_type::FieldType>>,
    column_money_rounding: HashMap<String, MoneyRounding>,
    table_column_currencies: HashMap<String, HashMap<String, String>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OverrideMode {
    #[default]
    Automatic,
    Manual,
}

#[derive(Debug, Clone)]
pub struct LedgerReview {
    pub reference: common::proto::kompress::common::LedgerReference,
    pub balance: common::iso_money::IsoMoney,
    pub original: Option<(common::proto::kompress::common::LedgerReference, common::iso_money::IsoMoney)>,
    pub carry: Option<common::iso_money::IsoMoney>,
    pub confirmed: bool,
}

impl LedgerReview {
    pub fn from_point(point: common::proto::kompress::common::LedgerPoint) -> std::result::Result<Self, String> {
        Ok(Self {
            reference: point.reference.ok_or("Missing ledger position")?,
            balance: common::iso_money::money_from_proto(point.balance.as_ref().ok_or("Missing ledger balance")?)?,
            original: None,
            carry: None,
            confirmed: false,
        })
    }

    pub fn moved(&self) -> bool {
        !self.confirmed && self.original.is_some_and(|(reference, _)| reference != self.reference)
    }
}

#[derive(Debug, Clone, Default)]
pub struct FormOverride {
    pub mode: OverrideMode,
    pub expected: Option<String>,
    pub live_expected: Option<String>,
    pub ledger: Option<LedgerReview>,
}

impl FormOverride {
    pub fn is_manual(&self) -> bool {
        self.mode == OverrideMode::Manual
    }
}

pub fn initialize_value_overrides(
    form: &mut FormState,
    values: Vec<common::proto::kompress::tables_data::ValueOverride>,
) -> std::result::Result<(), String> {
    let values = values.into_iter().map(|value| {
        common::cell_input::override_source(&value).map(|source| (source, value))
    }).collect::<std::result::Result<Vec<_>, _>>()?;
    let previous = std::mem::take(&mut form.value_overrides);
    if form.id == 0 {
        return Ok(());
    }
    for script in &form.table_scripts {
        if script.enforcement.is_strict() {
            continue;
        }
        form.value_overrides.insert(script.target_column.clone(), FormOverride {
            live_expected: previous.get(&script.target_column).and_then(|entry| entry.live_expected.clone()),
            ..Default::default()
        });
    }
    for (source, value) in values {
        let entry = form.value_overrides.entry(value.column).or_default();
        entry.mode = OverrideMode::Manual;
        entry.expected = Some(value.expected_value);
        if source == common::proto::kompress::tables_data::OverrideSource::QuantityLedger {
            let mut review = LedgerReview::from_point(value.ledger_current.ok_or("Missing ledger preview")?)?;
            let original = value.ledger_decision.ok_or("Missing ledger decision")?;
            let currency = review.balance.currency().iso_alpha_code;
            review.original = Some((
                original.reference.ok_or("Missing original ledger position")?,
                common::iso_money::money_from_proto_in(original.balance.as_ref().ok_or("Missing original balance")?, currency)?,
            ));
            review.carry = value.keep_difference.as_ref()
                .map(|amount| common::iso_money::money_from_proto_in(amount, currency)).transpose()?;
            entry.expected = Some(common::iso_money::money_text(&review.balance));
            entry.ledger = Some(review);
        }
    }
    for index in 0..form.fields.len() {
        let column = form.fields[index].data_key.clone();
        if form.value_overrides.contains_key(&column)
            || !(form.is_overridable_copy(&column) || form.is_exchange_rate_field(&column))
        {
            continue;
        }
        let automatic = form.canonical_server_value(index, &form.values[index])?;
        form.value_overrides.insert(column, FormOverride {
            expected: Some(automatic),
            ..Default::default()
        });
    }
    Ok(())
}

pub fn mark_value_override(form: &mut FormState, index: usize) {
    let Some(field) = form.fields.get(index) else { return; };
    if !form.is_overridable_field(&field.data_key) {
        return;
    }
    let entry = form.value_overrides.entry(field.data_key.clone()).or_default();
    entry.mode = OverrideMode::Manual;
    if let Some(expected) = &entry.live_expected {
        entry.expected = Some(expected.clone());
    }
    form.invalidate_pending_computed_recompute();
    form.recompute_unsaved_changes();
}

pub enum KeepLedger {
    Amount,
    Difference,
}

pub fn keep_ledger_value(form: &mut FormState, index: usize, choice: KeepLedger) -> bool {
    let Some(field) = form.fields.get(index) else { return false; };
    let Some(entry) = form.value_overrides.get(&field.data_key) else { return false; };
    let Some(review) = &entry.ledger else { return false; };
    if !entry.is_manual() || !review.moved() || form.values.get(index) != form.baseline_values.get(index) {
        return false;
    }
    let value = if matches!(choice, KeepLedger::Difference) {
        let Some(amount) = review.carry.as_ref() else { return false; };
        let Ok(value) = form.editor_value_from_server(index, &common::iso_money::money_text(amount)) else { return false; };
        value
    } else {
        form.values[index].clone()
    };
    let Some(review) = form.value_overrides.get_mut(&field.data_key).and_then(|entry| entry.ledger.as_mut()) else { return false; };
    review.confirmed = true;
    form.set_field_value_with_mode(index, value, true);
    clear_dependent_script_fields(form, index);
    form.invalidate_pending_computed_recompute();
    form.bump_edit_version();
    form.recompute_unsaved_changes();
    true
}

pub fn reset_value_override(form: &mut FormState, index: usize) -> bool {
    let Some(field) = form.fields.get(index) else { return false; };
    let Some(entry) = form.value_overrides.get(&field.data_key) else { return false; };
    if !entry.is_manual() {
        return false;
    }
    let expected = entry.live_expected.clone().or_else(|| entry.expected.clone()).unwrap_or_default();
    let Ok(value) = form.editor_value_from_server(index, &expected) else { return false; };
    if entry.ledger.is_some() || form.is_overridable_copy(&field.data_key) || form.is_exchange_rate_field(&field.data_key) {
        form.value_overrides.insert(field.data_key.clone(), FormOverride {
            ledger: entry.ledger.clone().map(|mut review| { review.confirmed = false; review }),
            expected: Some(expected),
            ..Default::default()
        });
    } else {
        form.value_overrides.remove(&field.data_key);
    }
    form.set_field_value_with_mode(index, value, true);
    clear_dependent_script_fields(form, index);
    form.invalidate_pending_computed_recompute();
    form.bump_edit_version();
    form.recompute_unsaved_changes();
    true
}
