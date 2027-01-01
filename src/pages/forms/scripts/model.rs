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

#[derive(Debug, Clone, Default)]
pub struct FormOverride {
    pub mode: OverrideMode,
    pub expected: Option<String>,
    pub live_expected: Option<String>,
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
    for value in &values {
        common::cell_input::override_source(value)?;
    }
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
    for value in values {
        let entry = form.value_overrides.entry(value.column).or_default();
        entry.mode = OverrideMode::Manual;
        entry.expected = Some(value.expected_value);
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

pub fn reset_value_override(form: &mut FormState, index: usize) -> bool {
    let Some(field) = form.fields.get(index) else { return false; };
    let Some(entry) = form.value_overrides.get(&field.data_key) else { return false; };
    if !entry.is_manual() {
        return false;
    }
    let expected = entry.live_expected.clone().or_else(|| entry.expected.clone()).unwrap_or_default();
    let Ok(value) = form.editor_value_from_server(index, &expected) else { return false; };
    if super::companies::is_company_field(form, index) {
        // The automatic link is not the one the person accepted, even with the same record.
        form.company_autocomplete.edit(index);
        form.company_autocomplete.unaccepted.remove(&index);
    }
    if form.is_overridable_copy(&field.data_key) || form.is_exchange_rate_field(&field.data_key) {
        form.value_overrides.insert(field.data_key.clone(), FormOverride {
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
