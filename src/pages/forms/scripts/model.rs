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

#[derive(Debug, Clone, Default)]
pub struct ScriptOverride {
    pub expected: Option<String>,
    pub actual: Option<String>,
    pub overridden_at: Option<String>,
    pub preserved: bool,
    pub live_expected: Option<String>,
}

impl ScriptOverride {
    pub fn has_visible_override(&self) -> bool {
        !self.preserved && self.expected.is_some()
    }
}

pub fn initialize_script_overrides(
    form: &mut FormState,
    warnings: Vec<common::proto::kompress::tables_data::ScriptOverrideWarning>,
) {
    let previous = std::mem::take(&mut form.script_overrides);
    if form.id == 0 {
        return;
    }
    for script in &form.table_scripts {
        if script.enforcement.is_strict() {
            continue;
        }
        form.script_overrides.insert(script.target_column.clone(), ScriptOverride {
            preserved: true,
            live_expected: previous.get(&script.target_column).and_then(|entry| entry.live_expected.clone()),
            ..Default::default()
        });
    }
    for warning in warnings {
        let copied = warning.source()
            == common::proto::kompress::tables_data::OverrideSource::CopiedLinkedValue;
        let entry = form.script_overrides.entry(warning.column).or_default();
        entry.preserved = false;
        entry.expected = Some(warning.expected_value);
        entry.actual = Some(warning.actual_value);
        entry.overridden_at = (!copied).then_some(warning.overridden_at);
    }
    // An overridable copied value the row does not override shows its copy.
    for index in 0..form.fields.len() {
        let column = form.fields[index].data_key.clone();
        if !form.is_overridable_copy(&column) || form.script_overrides.contains_key(&column) {
            continue;
        }
        if let Ok(copied) = form.canonical_server_value(index, &form.values[index]) {
            form.script_overrides.insert(column, ScriptOverride {
                expected: Some(copied),
                preserved: true,
                ..Default::default()
            });
        }
    }
}

fn matches_calculation(actual: &str, expected: &str, field_type: &common::field_type::FieldType) -> bool {
    actual == expected || field_type.is_numeric()
        && actual.parse::<rust_decimal::Decimal>().is_ok_and(|actual| {
            expected.parse::<rust_decimal::Decimal>().is_ok_and(|expected| actual == expected)
        })
}

pub fn mark_script_override(form: &mut FormState, index: usize) {
    let Some(field) = form.fields.get(index) else { return; };
    if form.is_overridable_copy(&field.data_key) {
        // An overridable copied value keeps its copy as `expected`; emptied or
        // equal to the copy, it is no override.
        let copied = form.script_overrides.get(&field.data_key).and_then(|entry| entry.expected.clone());
        let value = &form.values[index];
        let overridden = !value.trim().is_empty() && !copied.as_ref()
            .is_some_and(|copied| matches_calculation(value, copied, &field.field_type));
        form.script_overrides.insert(field.data_key.clone(), ScriptOverride {
            expected: copied,
            actual: overridden.then(|| value.clone()),
            preserved: !overridden,
            ..Default::default()
        });
        form.invalidate_pending_computed_recompute();
        return;
    }
    if !form.table_scripts.iter().any(|script| {
        script.target_column == field.data_key && !script.enforcement.is_strict()
    }) {
        return;
    }
    let previous = form.script_overrides.remove(&field.data_key).unwrap_or_default();
    let expected = previous.live_expected.clone().or(previous.expected);
    if expected.as_ref().is_some_and(|expected| {
        matches_calculation(&form.values[index], expected, &field.field_type)
    }) {
        form.invalidate_pending_computed_recompute();
        return;
    }
    form.script_overrides.insert(field.data_key.clone(), ScriptOverride {
        expected,
        actual: Some(form.values[index].clone()),
        live_expected: previous.live_expected,
        ..Default::default()
    });
    form.invalidate_pending_computed_recompute();
}

pub fn reset_script_override(form: &mut FormState, index: usize) -> bool {
    let Some(field) = form.fields.get(index) else { return false; };
    let Some(entry) = form.script_overrides.get(&field.data_key) else { return false; };
    if !entry.has_visible_override() {
        return false;
    }
    let Some(expected) = entry.live_expected.clone().or_else(|| entry.expected.clone()) else {
        return false;
    };
    let Ok(value) = form.editor_value_from_server(index, &expected) else { return false; };
    if form.is_overridable_copy(&field.data_key) {
        form.script_overrides.insert(field.data_key.clone(), ScriptOverride {
            expected: Some(expected),
            preserved: true,
            ..Default::default()
        });
    } else {
        form.script_overrides.remove(&field.data_key);
    }
    form.set_field_value_with_mode(index, value, true);
    clear_dependent_script_fields(form, index);
    form.invalidate_pending_computed_recompute();
    form.bump_edit_version();
    true
}
