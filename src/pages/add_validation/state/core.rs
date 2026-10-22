impl AddValidationPageState {
    pub fn new(
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    ) -> Self {
        let state = AddValidationState {
            profile_name,
            selected_table_id: Some(table_id),
            selected_table_name: Some(table_name),
            target_column,
            ..AddValidationState::default()
        };
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            column_list_state: ListState::default(),
            library_list_state: ListState::default(),
            preview_rule_list_state: ListState::default(),
        }
    }

    pub fn sync_from_editor(&mut self) {}

    pub fn sync_editor_from_state(&mut self) {}

    pub fn handle_key_event(
        &mut self,
        _key_event: crossterm::event::KeyEvent,
    ) -> tui_pages::canvas::KeyEventOutcome {
        tui_pages::canvas::KeyEventOutcome::NotMatched
    }

    pub fn mode(&self) -> AppMode {
        AppMode::Nor
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
    }

    pub fn selected_column_validation(&self) -> Option<&FieldValidation> {
        self.state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == self.state.target_column)
    }

    pub fn selected_column_has_stored_validation(&self) -> bool {
        self.selected_column_validation().is_some()
    }

    pub fn stored_validation_label_for_column(&self, column: &str) -> Option<String> {
        let _ = self
            .state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == column)?;

        self.stored_validation_library_entry_for_column(column)
            .and_then(|entry| self.library_entry_label(entry))
            .or_else(|| Some(crate::tr!("validation-stored-label")))
    }

    pub fn stored_validation_library_entry_for_column(
        &self,
        column: &str,
    ) -> Option<AddValidationLibraryEntry> {
        let validation = self
            .state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == column)?;

        self.state
            .validation_sets
            .iter()
            .enumerate()
            .find_map(|(index, set)| {
                let resolved = set.resolved_validation.as_ref()?;
                validation_payload_matches(validation, resolved).then_some(
                    AddValidationLibraryEntry {
                        kind: AddValidationLibraryEntryKind::ValidationSet,
                        index,
                    },
                )
            })
            .or_else(|| {
                self.state
                    .validation_rules
                    .iter()
                    .enumerate()
                    .find_map(|(index, rule)| {
                        let rule_validation = rule.validation.as_ref()?;
                        validation_payload_matches(validation, rule_validation).then_some(
                            AddValidationLibraryEntry {
                                kind: AddValidationLibraryEntryKind::GlobalRule,
                                index,
                            },
                        )
                    })
            })
    }

    fn library_entry_label(&self, entry: AddValidationLibraryEntry) -> Option<String> {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => self
                .state
                .validation_sets
                .get(entry.index)
                .map(|set| crate::tr!("validation-source-set", "name" => set.name.clone())),
            AddValidationLibraryEntryKind::GlobalRule => self
                .state
                .validation_rules
                .get(entry.index)
                .map(|rule| crate::tr!("validation-source-rule", "name" => rule.name.clone())),
        }
    }

    pub fn selected_column_index(&self) -> Option<usize> {
        self.state
            .table_columns
            .iter()
            .position(|column| column == &self.state.target_column)
    }

    pub fn selected_column_assignment(&self) -> Option<&ColumnValidationAssignment> {
        let selected_column = self.state.target_column.as_str();
        self.state
            .column_assignments
            .iter()
            .find(|assignment| assignment.column == selected_column)
    }

    pub fn column_assignment(&self, column: &str) -> Option<&ColumnValidationAssignment> {
        self.state
            .column_assignments
            .iter()
            .find(|assignment| assignment.column == column)
    }

    pub fn set_table_context(
        &mut self,
        columns: Vec<String>,
        validations: Vec<FieldValidation>,
    ) -> Option<String> {
        self.state.table_column_types.clear();
        self.set_table_context_inner(columns, validations)
    }

    pub fn set_table_context_with_types(
        &mut self,
        columns: Vec<(String, common::field_type::FieldType)>,
        validations: Vec<FieldValidation>,
    ) -> Option<String> {
        self.state.table_column_types = columns.iter().cloned().collect();
        self.set_table_context_inner(
            columns.into_iter().map(|(column, _)| column).collect(),
            validations,
        )
    }

    fn set_table_context_inner(
        &mut self,
        columns: Vec<String>,
        validations: Vec<FieldValidation>,
    ) -> Option<String> {
        self.state.loaded_table_context_id = self.state.selected_table_id;
        let previous_assignments = std::mem::take(&mut self.state.column_assignments);
        self.state.table_columns = columns;
        self.state.table_validations = validations;
        self.state.column_assignments = self
            .state
            .table_columns
            .iter()
            .map(|column| {
                previous_assignments
                    .iter()
                    .find(|assignment| assignment.column == *column)
                    .cloned()
                    .unwrap_or_else(|| ColumnValidationAssignment {
                        column: column.clone(),
                        pending_source: None,
                        dirty: false,
                    })
            })
            .collect();

        if !self.state.target_column.trim().is_empty()
            && !self
                .state
                .table_columns
                .iter()
                .any(|column| column == &self.state.target_column)
        {
            self.state.target_column.clear();
        }

        self.column_list_state.select(self.selected_column_index());
        None
    }

    pub fn mark_assignments_saved(&mut self) {
        if let Some(removed_column) = self.state.pending_validation_removal.take() {
            self.state
                .table_validations
                .retain(|validation| validation.data_key != removed_column);
            if let Some(assignment) = self
                .state
                .column_assignments
                .iter_mut()
                .find(|assignment| assignment.column == removed_column)
            {
                assignment.pending_source = None;
                assignment.dirty = false;
            }
        }

        let saved_validations = self
            .state
            .column_assignments
            .iter()
            .filter(|assignment| assignment.dirty)
            .filter_map(|assignment| {
                let source = assignment.pending_source.as_ref()?;
                self.validation_for_assignment_source(&assignment.column, source)
            })
            .collect::<Vec<_>>();

        for validation in saved_validations {
            if let Some(existing) = self
                .state
                .table_validations
                .iter_mut()
                .find(|existing| existing.data_key == validation.data_key)
            {
                *existing = validation;
            } else {
                self.state.table_validations.push(validation);
            }
        }

        for assignment in &mut self.state.column_assignments {
            if assignment.dirty {
                assignment.pending_source = None;
                assignment.dirty = false;
            }
        }
    }

    fn validation_for_assignment_source(
        &self,
        column: &str,
        source: &ColumnValidationAssignmentSource,
    ) -> Option<FieldValidation> {
        let mut validation = match source {
            ColumnValidationAssignmentSource::ValidationSet { name, index } => self
                .state
                .validation_sets
                .get(*index)
                .filter(|set| set.name == *name)
                .and_then(|set| set.resolved_validation.clone()),
            ColumnValidationAssignmentSource::GlobalRule { name, index } => self
                .state
                .validation_rules
                .get(*index)
                .filter(|rule| rule.name == *name)
                .and_then(|rule| rule.validation.clone()),
        }?;
        validation.data_key = column.to_string();
        Some(validation)
    }

    pub fn needs_table_context_fetch(&self) -> bool {
        let Some(table_id) = self.state.selected_table_id else {
            return false;
        };

        self.state.loaded_table_context_id != Some(table_id)
    }

    fn focus_column(&mut self, index: usize) -> Option<String> {
        let Some(column) = self.state.table_columns.get(index).cloned() else {
            return None;
        };

        if self.state.target_column == column {
            self.column_list_state.select(Some(index));
            return None;
        }

        self.state.target_column = column;
        self.column_list_state.select(Some(index));
        if let Some(entry) = self.applied_library_entry() {
            self.library_list_state
                .select(self.library_entry_position(entry));
            self.sync_selected_assignment_fields(entry);
            self.normalize_preview_rule_selection();
        } else {
            self.state.selected_set_index = None;
            self.state.selected_rule_index = None;
            self.library_list_state.select(None);
            self.preview_rule_list_state.select(None);
        }
        None
    }

    pub fn select_column(&mut self, index: usize) -> Option<String> {
        self.focus_column(index)
    }

    pub fn deselect_column(&mut self) {
        self.state.target_column.clear();
        self.state.selected_set_index = None;
        self.state.selected_rule_index = None;
        self.column_list_state.select(None);
        self.library_list_state.select(None);
        self.preview_rule_list_state.select(None);
    }

    pub fn clear_selected_column_pending_assignment(&mut self) -> bool {
        let selected_column = self.state.target_column.as_str();
        if selected_column.trim().is_empty() {
            return false;
        }

        let Some(assignment) = self
            .state
            .column_assignments
            .iter_mut()
            .find(|assignment| assignment.column == selected_column && assignment.dirty)
        else {
            return false;
        };

        assignment.pending_source = None;
        assignment.dirty = false;
        self.state.selected_set_index = None;
        self.state.selected_rule_index = None;
        self.library_list_state.select(None);
        self.preview_rule_list_state.select(None);
        self.state.has_unsaved_changes = self
            .state
            .column_assignments
            .iter()
            .any(|assignment| assignment.dirty);
        true
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        match *section {
            ADD_VALIDATION_COLUMNS_SECTION => {
                if *item >= self.state.table_columns.len() {
                    self.column_list_state.select(None);
                    return;
                }

                self.column_list_state.select(Some(*item));
            }
            ADD_VALIDATION_LIBRARY_SECTION => {
                if *item < self.library_item_count() {
                    self.library_list_state.select(Some(*item));
                }
            }
            ADD_VALIDATION_PREVIEW_SECTION => {
                if *item < self.selected_preview_rule_item_count() {
                    self.preview_rule_list_state.select(Some(*item));
                }
            }
            _ => {}
        }
    }

    pub fn set_assignment_options_loaded(&mut self) {
        if self.library_item_count() == 0 {
            self.library_list_state.select(None);
            self.preview_rule_list_state.select(None);
            return;
        }

        if let Some(entry) = self.applied_library_entry() {
            self.library_list_state
                .select(self.library_entry_position(entry));
            self.sync_selected_assignment_fields(entry);
            self.normalize_preview_rule_selection();
        }
    }

}
