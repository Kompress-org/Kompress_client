impl FormState {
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
                || self.read_only_fields.contains(&index)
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

    pub fn set_read_only_fields(&mut self, fields: Vec<usize>) {
        self.read_only_fields = fields.into_iter().collect();
        for index in &self.read_only_fields {
            if let Some(field) = self.fields.get_mut(*index) {
                field.is_computed = true;
            }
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
            if let Some(source_value) = data.get(&source_column)
                && let Some(value) = self.values.get_mut(field_index)
            {
                *value = source_value.clone();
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

    pub fn refresh_child_references(&mut self, catalog: &crate::table_scope::TableCatalog) {
        let field_count = self.child_references.keys().copied().min().unwrap_or(self.fields.len());
        self.fields.truncate(field_count);
        self.values.truncate(field_count);
        self.baseline_values.truncate(field_count);
        self.field_semantics.truncate(field_count);
        #[cfg(feature = "validation")]
        {
            self.field_validations.truncate(field_count);
            self.server_validations.truncate(field_count);
        }
        self.child_references.clear();
        self.child_reference_profile = catalog.scope.profile_name().to_string();

        if self.is_global || self.owner_profile == self.child_reference_profile {
            for candidate in &catalog.tables {
                for dependency in &candidate.depends_on {
                    if dependency.table_name != self.table_name {
                        continue;
                    }
                    let field_index = self.fields.len();
                    self.fields.push(FieldDefinition {
                        original_display_name: candidate.name.clone(),
                        display_name: format!("{} [children]", candidate.name),
                        data_key: format!("__child_reference_{}", candidate.name),
                        data_type: "count".to_string(),
                        is_link: false,
                        is_computed: true,
                        link_target_table: None,
                    });
                    self.values.push(String::new());
                    self.baseline_values.push(String::new());
                    self.field_semantics.push(None);
                    #[cfg(feature = "validation")]
                    {
                        self.field_validations.push(None);
                        self.server_validations.push(None);
                    }
                    self.child_references.insert(field_index, ChildReferenceField {
                        field_index,
                        child_table: candidate.name.clone(),
                        foreign_key: dependency.column_name.clone(),
                    });
                }
            }
        }
        self.queue_child_reference_counts();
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

    pub fn queue_child_reference_counts(&mut self) {
        self.child_count_request = None;
        self.child_counts_pending = self.id > 0 && !self.child_references.is_empty();
        if self.child_counts_pending {
            self.child_count_request = Some(std::sync::Arc::new(()));
        }
        for index in self.child_references.keys().copied().collect::<Vec<_>>() {
            if self.id <= 0 {
                self.set_child_reference_count(index, 0);
            } else if let Some(value) = self.values.get_mut(index) {
                *value = "…".to_string();
            }
        }
    }

    pub fn apply_child_reference_counts(
        &mut self,
        request: &std::sync::Arc<()>,
        row_id: i64,
        counts: Vec<(usize, Result<u64, String>)>,
    ) -> bool {
        if self.id != row_id || !self.child_count_request.as_ref()
            .is_some_and(|current| std::sync::Arc::ptr_eq(current, request))
        {
            return false;
        }
        self.child_count_request = None;
        self.child_counts_pending = false;
        for (index, count) in counts {
            match count {
                Ok(count) => self.set_child_reference_count(index, count),
                Err(error) => {
                    tracing::warn!("Failed to refresh child count: {}", error);
                    if let Some(value) = self.values.get_mut(index) {
                        *value = "?".to_string();
                    }
                }
            }
        }
        true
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
}
