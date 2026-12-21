impl FormComputedProvider {
    pub fn from_form_state(form_state: &FormState) -> Self {
        let field_index_by_key = form_state
            .fields
            .iter()
            .enumerate()
            .filter(|(idx, _)| !form_state.is_reference_display(*idx))
            .map(|(idx, field)| (field.data_key.clone(), idx))
            .collect::<HashMap<_, _>>();

        let scripts_by_target_index = form_state
            .table_scripts
            .iter()
            .filter(|script| script.client_evaluable && script.enforcement.is_strict()
                && !form_state.field_state_labels.contains_key(&script.target_column)
                && !form_state.draft_conversion_labels.contains_key(&script.target_column))
            .filter_map(|script| {
                field_index_by_key
                    .get(&script.target_column)
                    .copied()
                    .map(|idx| (idx, script.clone()))
            })
            .collect::<HashMap<_, _>>();

        Self {
            current_table: form_state.table_name.clone(),
            field_index_by_key,
            scripts_by_target_index,
            script_dependency_cache: form_state.script_dependency_cache.clone(),
            table_column_types: form_state.table_column_types.clone(),
            table_column_currencies: form_state.table_column_currencies.clone(),
            column_money_rounding: form_state.column_money_rounding.clone(),
        }
    }
}

impl ComputedProvider for FormComputedProvider {
    fn compute_field(&mut self, context: ComputedContext) -> String {
        let Some(script) = self.scripts_by_target_index.get(&context.target_field) else {
            return String::new();
        };

        let row_data = self
            .field_index_by_key
            .iter()
            .filter_map(|(key, index)| {
                context
                    .field_values
                    .get(*index)
                    .map(|value| (key.clone(), (*value).to_string()))
            })
            .collect::<HashMap<_, _>>();

        let context = prepare_client_script_context(
            script,
            &self.current_table,
            &row_data,
            &self.script_dependency_cache,
            &self.table_column_types,
            &self.table_column_currencies,
        );
        let context = context.map(|context| {
            context.with_money_rounding(
                self.column_money_rounding.get(&script.target_column).copied().unwrap_or_default(),
            )
        });
        match context.and_then(|context| {
            crate::steel::execute_client_script_typed(&script.script, &self.current_table, context)
        }) {
            Ok(value) => value.unwrap_or_default(),
            Err(error) => {
                tracing::error!(
                    "Computed script for '{}' failed: {}",
                    script.target_column,
                    error
                );
                String::new()
            }
        }
    }

    fn handles_field(&self, field_index: usize) -> bool {
        self.scripts_by_target_index.contains_key(&field_index)
    }

    fn field_dependencies(&self, field_index: usize) -> Vec<usize> {
        let Some(script) = self.scripts_by_target_index.get(&field_index) else {
            return Vec::new();
        };

        let mut deps = Vec::new();
        for dep in &script.dependencies {
            match &dep.kind {
                FormScriptDependencyKind::ColumnAccess { column }
                    if dep.target_table == self.current_table && dep.link_column.is_empty() =>
                {
                    if let Some(index) = self.field_index_by_key.get(column) {
                        deps.push(*index);
                    }
                }
                FormScriptDependencyKind::ColumnAccess { .. }
                | FormScriptDependencyKind::LedgerEffect { .. } => {
                    // The field that decides which row is read is the link's
                    // own column, which a table may declare more than once for
                    // the same target.
                    if let Some(index) = self.field_index_by_key.get(&dep.link_column) {
                        deps.push(*index);
                    }
                }
                FormScriptDependencyKind::RelatedAggregate { .. } => {}
            }
        }

        deps.sort_unstable();
        deps.dedup();
        deps
    }
}
