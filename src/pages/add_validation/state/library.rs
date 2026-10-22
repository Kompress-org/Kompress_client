impl AddValidationPageState {
    pub fn library_entries(&self) -> Vec<AddValidationLibraryEntry> {
        let mut entries = Vec::with_capacity(
            self.state.validation_sets.len() + self.state.validation_rules.len(),
        );
        entries.extend(
            self.state
                .validation_sets
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::ValidationSet,
                    index,
                }),
        );
        entries.extend(
            self.state
                .validation_rules
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::GlobalRule,
                    index,
                }),
        );
        if self.selected_column_uses_automatic_jiff_input() {
            entries.retain(|entry| !self.library_entry_contains_mask(*entry));
        }
        entries
    }

    pub fn library_item_count(&self) -> usize {
        self.library_entries().len()
    }

    pub fn library_entry_position(&self, entry: AddValidationLibraryEntry) -> Option<usize> {
        self.library_entries()
            .iter()
            .position(|candidate| *candidate == entry)
    }

    fn assignment_source_for_entry(
        &self,
        entry: AddValidationLibraryEntry,
    ) -> Option<ColumnValidationAssignmentSource> {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                let set = self.state.validation_sets.get(entry.index)?;
                Some(ColumnValidationAssignmentSource::ValidationSet {
                    name: set.name.clone(),
                    index: entry.index,
                })
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                let rule = self.state.validation_rules.get(entry.index)?;
                Some(ColumnValidationAssignmentSource::GlobalRule {
                    name: rule.name.clone(),
                    index: entry.index,
                })
            }
        }
    }

    fn library_entry_for_assignment_source(
        &self,
        source: &ColumnValidationAssignmentSource,
    ) -> Option<AddValidationLibraryEntry> {
        match source {
            ColumnValidationAssignmentSource::ValidationSet { name, index } => self
                .state
                .validation_sets
                .get(*index)
                .filter(|set| set.name == *name)
                .map(|_| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::ValidationSet,
                    index: *index,
                }),
            ColumnValidationAssignmentSource::GlobalRule { name, index } => self
                .state
                .validation_rules
                .get(*index)
                .filter(|rule| rule.name == *name)
                .map(|_| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::GlobalRule,
                    index: *index,
                }),
        }
    }

    fn sync_selected_assignment_fields(&mut self, entry: AddValidationLibraryEntry) {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                self.state.selected_set_index = Some(entry.index);
                self.state.selected_rule_index = None;
                self.state.use_set_assignment = true;
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                self.state.selected_rule_index = Some(entry.index);
                self.state.selected_set_index = None;
                self.state.use_set_assignment = false;
            }
        }
    }

    pub fn apply_library_entry(&mut self, entry: AddValidationLibraryEntry) -> bool {
        if self.selected_column_has_stored_validation() {
            return false;
        }
        if self.selected_column_uses_automatic_jiff_input()
            && self.library_entry_contains_mask(entry)
        {
            return false;
        }

        self.library_list_state
            .select(self.library_entry_position(entry));
        let Some(source) = self.assignment_source_for_entry(entry) else {
            return false;
        };
        let Some(column) = self
            .selected_column_index()
            .and_then(|index| self.state.table_columns.get(index))
            .cloned()
            .or_else(|| {
                (!self.state.target_column.trim().is_empty())
                    .then(|| self.state.target_column.clone())
            })
        else {
            return false;
        };

        if let Some(assignment) = self
            .state
            .column_assignments
            .iter_mut()
            .find(|assignment| assignment.column == column)
        {
            assignment.pending_source = Some(source);
            assignment.dirty = true;
        } else {
            self.state
                .column_assignments
                .push(ColumnValidationAssignment {
                    column,
                    pending_source: Some(source),
                    dirty: true,
                });
        }

        self.sync_selected_assignment_fields(entry);
        self.state.has_unsaved_changes = true;
        self.normalize_preview_rule_selection();
        true
    }

    fn selected_column_uses_automatic_jiff_input(&self) -> bool {
        self.state
            .table_column_types
            .get(&self.state.target_column)
            .is_some_and(|field_type| matches!(
                field_type,
                common::field_type::FieldType::Date | common::field_type::FieldType::Time(_)
                    | common::field_type::FieldType::RawDateTime(_)
                    | common::field_type::FieldType::Instant(_)
            ))
    }

    fn library_entry_contains_mask(&self, entry: AddValidationLibraryEntry) -> bool {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => self
                .state
                .validation_sets
                .get(entry.index)
                .and_then(|set| set.resolved_validation.as_ref()),
            AddValidationLibraryEntryKind::GlobalRule => self
                .state
                .validation_rules
                .get(entry.index)
                .and_then(|rule| rule.validation.as_ref()),
        }
        .and_then(|validation| validation.mask.as_ref())
        .is_some()
    }

    pub fn apply_library_entry_by_position(&mut self, position: usize) -> bool {
        let Some(entry) = self.library_entries().get(position).copied() else {
            return false;
        };

        self.apply_library_entry(entry)
    }

    pub fn focus_library_entry(&mut self, entry: AddValidationLibraryEntry) -> Option<usize> {
        let position = self.library_entry_position(entry)?;
        self.library_list_state.select(Some(position));
        self.normalize_preview_rule_selection();
        Some(position)
    }

    fn normalize_preview_rule_selection(&mut self) {
        let item_count = self.selected_preview_rule_item_count();
        if item_count == 0 {
            self.preview_rule_list_state.select(None);
            return;
        }

        let selected = self
            .preview_rule_list_state
            .selected()
            .map(|index| index.min(item_count - 1))
            .or(Some(0));
        self.preview_rule_list_state.select(selected);
    }

    pub fn selected_preview_rule_item_count(&self) -> usize {
        let Some(entry) = self.selected_library_entry() else {
            return 0;
        };

        if !matches!(entry.kind, AddValidationLibraryEntryKind::ValidationSet) {
            return 0;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.len())
            .unwrap_or(0)
    }

    pub fn selected_preview_rule_items(
        &self,
    ) -> Option<&[common::proto::komp_ac::table_validation::ValidationSetRuleItem]> {
        let entry = self.selected_library_entry()?;
        self.rule_items_for_library_entry(entry)
    }

    pub fn rule_items_for_library_entry(
        &self,
        entry: AddValidationLibraryEntry,
    ) -> Option<&[common::proto::komp_ac::table_validation::ValidationSetRuleItem]> {
        if !matches!(entry.kind, AddValidationLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.as_slice())
    }

    pub fn selected_library_entry(&self) -> Option<AddValidationLibraryEntry> {
        self.focused_library_entry()
            .or_else(|| self.applied_library_entry())
    }

    pub fn focused_library_entry(&self) -> Option<AddValidationLibraryEntry> {
        let index = self.library_list_state.selected()?;
        self.library_entries().get(index).copied()
    }

    pub fn applied_library_entry(&self) -> Option<AddValidationLibraryEntry> {
        self.selected_column_assignment()
            .and_then(|assignment| assignment.pending_source.as_ref())
            .and_then(|source| self.library_entry_for_assignment_source(source))
    }

    pub fn existing_selection_preview_data(
        &self,
    ) -> anyhow::Result<Option<crate::pages::add_validation::logic::AssignmentRulePreviewData>>
    {
        let Some(entry) = self.selected_library_entry() else {
            return Ok(None);
        };

        self.preview_data_for_library_entry(entry)
    }

    pub fn preview_data_for_library_entry(
        &self,
        entry: AddValidationLibraryEntry,
    ) -> anyhow::Result<Option<crate::pages::add_validation::logic::AssignmentRulePreviewData>>
    {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                let Some(set) = self.state.validation_sets.get(entry.index) else {
                    return Ok(None);
                };
                let Some(index) = self
                    .preview_rule_list_state
                    .selected()
                    .filter(|index| *index < set.rule_items.len())
                    .or_else(|| (!set.rule_items.is_empty()).then_some(0))
                else {
                    return Ok(None);
                };
                build_rule_preview_data_for_set_item(&self.state, &set.rule_items[index]).map(Some)
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                let Some(rule) = self.state.validation_rules.get(entry.index) else {
                    return Ok(None);
                };
                build_rule_preview_data_for_assignment_rule(&self.state.profile_name, rule)
                    .map(Some)
            }
        }
    }

    pub fn build_library_picker(&self) -> PickerData {
        let mut picker = PickerData::with_entries(self.library_picker_entries())
            .with_field_weights(client_field_weights());
        picker.title = Some(ADD_VALIDATION_LIBRARY_PICKER_TITLE.to_string());
        picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
        picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        picker.set_scopes(self.library_picker_scopes());
        picker
    }

    pub fn sync_library_picker(&self, picker: &mut PickerData) {
        picker.title = Some(ADD_VALIDATION_LIBRARY_PICKER_TITLE.to_string());
        picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
        picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        picker.set_scopes(self.library_picker_scopes());
        picker.set_entries(self.library_picker_entries());
    }

    fn library_picker_scopes(&self) -> Vec<PickerScope> {
        vec![
            PickerScope::new(
                "set",
                crate::tr!("validation-set-scope-validation-set"),
                vec![ADD_VALIDATION_LIBRARY_PICKER_SET_FIELD.to_string()],
            )
            .with_aliases(["sets"])
            .with_completion_key(ADD_VALIDATION_LIBRARY_PICKER_SET_FIELD),
            PickerScope::new(
                "rule",
                crate::tr!("validation-set-scope-global-rule"),
                vec![ADD_VALIDATION_LIBRARY_PICKER_RULE_FIELD.to_string()],
            )
            .with_aliases(["rules"])
            .with_completion_key(ADD_VALIDATION_LIBRARY_PICKER_RULE_FIELD),
        ]
    }

    fn library_picker_entries(&self) -> Vec<PickerEntry> {
        self.library_entries()
            .into_iter()
            .filter_map(|entry| self.library_entry_picker_entry(entry))
            .collect()
    }

    fn library_entry_picker_entry(&self, entry: AddValidationLibraryEntry) -> Option<PickerEntry> {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                let set = self.state.validation_sets.get(entry.index)?;
                let description = set.description.clone().unwrap_or_default();
                Some(
                    PickerEntry::new(
                        set.name.clone(),
                        vec![
                            crate::tr!("validation-set-kind-set"),
                            crate::tr!("validation-set-rule-count", "count" => set.rule_items.len() as i64),
                            if description.trim().is_empty() {
                                crate::tr!("validation-set-no-description")
                            } else {
                                description.clone()
                            },
                        ],
                    )
                    .with_fields(vec![
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_SET_FIELD,
                            format!("{} {} {}", set.name, set.rule_items.len(), description),
                        ),
                        PickerField::new("kind_label", "set"),
                        PickerField::new(
                            "details",
                            crate::tr!("validation-set-rule-count", "count" => set.rule_items.len() as i64),
                        ),
                        PickerField::new("description", description),
                    ]),
                )
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                let rule = self.state.validation_rules.get(entry.index)?;
                let raw_description = rule.description.clone().unwrap_or_default();
                let description = if raw_description.trim().is_empty() {
                    crate::tr!("validation-set-no-description")
                } else {
                    raw_description.clone()
                };
                Some(
                    PickerEntry::new(
                        rule.name.clone(),
                        vec![
                            crate::tr!("validation-set-kind-global-rule"),
                            description.clone(),
                        ],
                    )
                    .with_fields(vec![
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_RULE_FIELD,
                            format!("{} {}", rule.name, raw_description),
                        ),
                        PickerField::new("kind_label", "rule"),
                        PickerField::new("description", description),
                    ]),
                )
            }
        }
    }

}
