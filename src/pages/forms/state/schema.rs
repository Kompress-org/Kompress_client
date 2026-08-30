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
}
