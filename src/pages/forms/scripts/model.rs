pub use komp_app::scripts::{
    TableScript as FormTableScript, ScriptDependency as FormScriptDependency,
    ScriptDependencyKind as FormScriptDependencyKind, ScriptDependencyCache,
    scripts_from_response as form_scripts_from_response,
};
use komp_app::scripts::prepare_client_script_context;
#[cfg(test)]
use komp_app::scripts::HydratedScriptValue;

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

