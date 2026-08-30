impl AddValidationSetPageState {
    pub fn library_entries(&self) -> Vec<AddValidationSetLibraryEntry> {
        let mut entries =
            Vec::with_capacity(self.state.validation_sets.len() + self.state.reusable_rules.len());
        entries.extend(
            self.state
                .validation_sets
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::ValidationSet,
                    index,
                }),
        );
        entries.extend(
            self.state
                .reusable_rules
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index,
                }),
        );
        entries
    }

    pub fn library_item_count(&self) -> usize {
        self.state.validation_sets.len() + self.state.reusable_rules.len()
    }

    pub fn apply_library_entry(&mut self, entry: AddValidationSetLibraryEntry) {
        let selected_position = match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => Some(entry.index),
            AddValidationSetLibraryEntryKind::GlobalRule => {
                Some(self.state.validation_sets.len() + entry.index)
            }
        };
        self.library_list_state.select(selected_position);
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
                self.state.select_existing_set(entry.index);
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                self.state.select_global_rule_for_item(entry.index);
            }
        }
        self.normalize_preview_rule_selection();
        self.sync_editor_from_state();
    }

    pub fn remove_selected_draft_rule(&mut self) {
        let Some(index) = self.selected_draft_rule_index else {
            return;
        };
        if index >= self.state.rule_items.len() {
            return;
        }

        self.state.rule_items.remove(index);
        self.selected_draft_rule_index = None;
        for (position, item) in self.state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }
        self.normalize_draft_rule_selection();
        self.sync_editor_from_state();
    }

    fn refresh_draft_rule_focus_targets(&self, item: usize) -> FocusIntent {
        crate::focus_manager::register_page_and_enter_section(
            self.focus_targets(),
            ADD_VALIDATION_SET_SETS_SECTION,
            self.draft_rule_item_count(),
            item,
        )
    }

    pub fn apply_library_entry_by_position(&mut self, position: usize) {
        let Some(entry) = self.library_entries().get(position).copied() else {
            return;
        };

        self.library_list_state.select(Some(position));
        self.apply_library_entry(entry);
    }

    pub fn toggle_library_entry(&mut self, entry: AddValidationSetLibraryEntry) {
        let Some(selection) = self.selection_for_entry(entry) else {
            return;
        };

        if !self.selected_library_entries.insert(selection.clone()) {
            self.selected_library_entries.remove(&selection);
        }
    }

    pub fn toggle_library_entry_by_position(&mut self, position: usize) {
        let Some(entry) = self.library_entries().get(position).copied() else {
            return;
        };

        self.library_list_state.select(Some(position));
        self.toggle_library_entry(entry);
    }

    pub fn focus_library_entry(&mut self, entry: AddValidationSetLibraryEntry) -> Option<usize> {
        let position = self
            .library_entries()
            .iter()
            .position(|candidate| *candidate == entry)?;
        self.library_list_state.select(Some(position));
        self.normalize_preview_rule_selection();
        Some(position)
    }

    pub fn draft_global_rule_entries(&self) -> Vec<AddValidationSetLibraryEntry> {
        let mut entries = self
            .state
            .reusable_rules
            .iter()
            .enumerate()
            .map(|(index, _)| AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index,
            })
            .collect::<Vec<_>>();

        entries.sort_by(|left, right| {
            self.is_global_rule_entry_in_draft(*right)
                .cmp(&self.is_global_rule_entry_in_draft(*left))
                .then_with(|| left.index.cmp(&right.index))
        });
        entries
    }

    pub fn draft_rule_entries(&self) -> Vec<AddValidationSetDraftRuleEntry> {
        let mut entries = self
            .state
            .rule_items
            .iter()
            .enumerate()
            .filter_map(|(rule_item_index, item)| {
                matches!(
                    item.source.as_ref(),
                    Some(
                        common::proto::komp_ac::table_validation::validation_set_rule_item::Source::InlineValidation(_)
                    )
                )
                .then_some(AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index })
            })
            .collect::<Vec<_>>();

        entries.extend(
            self.draft_global_rule_entries()
                .into_iter()
                .map(AddValidationSetDraftRuleEntry::GlobalRule),
        );
        entries
    }

    pub fn draft_rule_item_count(&self) -> usize {
        self.draft_rule_entries().len()
    }

    pub fn selected_draft_rule_entry(&self) -> Option<AddValidationSetDraftRuleEntry> {
        let index = self.draft_rule_list_state.selected()?;
        self.draft_rule_entries().get(index).copied()
    }

    pub fn selected_draft_global_rule_entry(&self) -> Option<AddValidationSetLibraryEntry> {
        match self.selected_draft_rule_entry()? {
            AddValidationSetDraftRuleEntry::GlobalRule(entry) => Some(entry),
            AddValidationSetDraftRuleEntry::PrivateRule { .. } => None,
        }
    }

    pub fn is_private_rule_selected(&self, rule_item_index: usize) -> bool {
        let Some(item) = self.state.rule_items.get(rule_item_index) else {
            return false;
        };
        let Some(key) = private_rule_key(item) else {
            return false;
        };

        !self.state.deselected_private_rule_keys.contains(&key)
    }

    pub fn toggle_private_rule_in_draft(&mut self, rule_item_index: usize) -> Option<usize> {
        let item = self.state.rule_items.get(rule_item_index)?;
        let key = private_rule_key(item)?;

        if !self.state.deselected_private_rule_keys.insert(key.clone()) {
            self.state.deselected_private_rule_keys.remove(&key);
        }

        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(true);
        self.sync_editor_from_state();

        self.draft_rule_entries().iter().position(|draft_entry| {
            *draft_entry == AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index }
        })
    }

    pub fn focus_draft_global_rule_entry(
        &mut self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<usize> {
        let position = self.draft_rule_entries().iter().position(|draft_entry| {
            *draft_entry == AddValidationSetDraftRuleEntry::GlobalRule(entry)
        })?;

        self.draft_rule_list_state.select(Some(position));
        self.selected_draft_rule_index = None;
        Some(position)
    }

    pub fn is_global_rule_entry_in_draft(&self, entry: AddValidationSetLibraryEntry) -> bool {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return false;
        }

        let Some(rule) = self.state.reusable_rules.get(entry.index) else {
            return false;
        };

        self.selection_for_entry(entry)
            .is_some_and(|selection| self.selected_library_entries.contains(&selection))
            || self.state.rule_items.iter().any(|item| {
                matches!(
                    item.source.as_ref(),
                    Some(
                        common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                            rule_name,
                        )
                    ) if rule_name == &rule.name
                ) || matches!(
                    item.source.as_ref(),
                    Some(
                        common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleId(
                            rule_id,
                        )
                    ) if rule.id == Some(*rule_id)
                )
            })
    }

    fn draft_has_global_rule_entry(&self, entry: AddValidationSetLibraryEntry) -> bool {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return false;
        }

        let Some(rule) = self.state.reusable_rules.get(entry.index) else {
            return false;
        };

        self.state.rule_items.iter().any(|item| {
            matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        rule_name,
                    )
                ) if rule_name == &rule.name
            ) || matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleId(
                        rule_id,
                    )
                ) if rule.id == Some(*rule_id)
            )
        })
    }

    pub fn add_global_rule_to_draft(
        &mut self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<usize> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return None;
        }

        let rule = self.state.reusable_rules.get(entry.index)?.clone();

        if !self.draft_has_global_rule_entry(entry) {
            self.state.rule_items.push(common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some(rule.name.clone()),
                description: rule
                    .description
                    .clone()
                    .filter(|description| !description.trim().is_empty()),
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        rule.name.clone(),
                    ),
                ),
            });
        }

        if let Some(selection) = self.selection_for_entry(entry) {
            self.selected_library_entries.insert(selection);
        }

        for (position, item) in self.state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }

        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(true);
        self.sync_editor_from_state();

        self.draft_global_rule_entries()
            .iter()
            .position(|draft_entry| *draft_entry == entry)
    }

    pub fn toggle_global_rule_in_draft(
        &mut self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<usize> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return None;
        }

        if !self.is_global_rule_entry_in_draft(entry) {
            return self.add_global_rule_to_draft(entry);
        }

        let rule = self.state.reusable_rules.get(entry.index)?.clone();
        self.state.rule_items.retain(|item| {
            !(matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        rule_name,
                    )
                ) if rule_name == &rule.name
            ) || matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleId(
                        rule_id,
                    )
                ) if rule.id == Some(*rule_id)
            ))
        });
        if let Some(selection) = self.selection_for_entry(entry) {
            self.selected_library_entries.remove(&selection);
        }

        for (position, item) in self.state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }

        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(true);
        self.sync_editor_from_state();

        self.draft_rule_entries().iter().position(|draft_entry| {
            *draft_entry == AddValidationSetDraftRuleEntry::GlobalRule(entry)
        })
    }

    pub fn is_library_entry_selected(&self, entry: AddValidationSetLibraryEntry) -> bool {
        self.selection_for_entry(entry)
            .is_some_and(|selection| self.selected_library_entries.contains(&selection))
    }

    pub fn selected_set_name(&self) -> Option<&str> {
        let index = self.library_list_state.selected()?;
        let entry = self.library_entries().get(index).copied()?;
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.name.as_str())
    }

    pub fn build_library_picker(&self) -> PickerData {
        let mut picker = PickerData::with_entries(self.current_library_picker_entries())
            .with_field_weights(client_field_weights());
        picker.title = Some(ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE.to_string());
        if self.new_set_draft_active {
            picker.query_placeholder = crate::tr!("picker-search-global-rules");
            picker.empty_preview = crate::tr!("picker-no-global-rules");
        } else {
            picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
            picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        }
        picker.set_scopes(self.current_library_picker_scopes());
        picker
    }

    pub fn sync_library_picker(&self, picker: &mut PickerData) {
        picker.title = Some(ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE.to_string());
        if self.new_set_draft_active {
            picker.query_placeholder = crate::tr!("picker-search-global-rules");
            picker.empty_preview = crate::tr!("picker-no-global-rules");
        } else {
            picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
            picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        }
        picker.set_scopes(self.current_library_picker_scopes());
        picker.set_entries(self.current_library_picker_entries());
    }

    fn current_library_picker_scopes(&self) -> Vec<PickerScope> {
        if self.new_set_draft_active {
            vec![
                PickerScope::new(
                    "rule",
                    crate::tr!("validation-set-scope-global-rule"),
                    vec![ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD.to_string()],
                )
                .with_aliases(["rules"])
                .with_completion_key(ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD),
            ]
        } else {
            self.library_picker_scopes()
        }
    }

    fn current_library_picker_entries(&self) -> Vec<PickerEntry> {
        if self.new_set_draft_active {
            self.draft_global_rule_entries()
                .into_iter()
                .filter_map(|entry| self.library_entry_picker_entry(entry))
                .collect()
        } else {
            self.library_picker_entries()
        }
    }

    fn library_picker_scopes(&self) -> Vec<PickerScope> {
        vec![
            PickerScope::new(
                "set",
                crate::tr!("validation-set-scope-validation-set"),
                vec![ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD.to_string()],
            )
            .with_aliases(["sets"])
            .with_completion_key(ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD),
            PickerScope::new(
                "rule",
                crate::tr!("validation-set-scope-global-rule"),
                vec![ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD.to_string()],
            )
            .with_aliases(["rules"])
            .with_completion_key(ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD),
        ]
    }

    fn library_picker_entries(&self) -> Vec<PickerEntry> {
        self.library_entries()
            .into_iter()
            .filter_map(|entry| self.library_entry_picker_entry(entry))
            .collect()
    }

    fn library_entry_picker_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<PickerEntry> {
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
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
                            ADD_VALIDATION_SET_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD,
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
            AddValidationSetLibraryEntryKind::GlobalRule => {
                let rule = self.state.reusable_rules.get(entry.index)?;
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
                            ADD_VALIDATION_SET_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD,
                            format!("{} {}", rule.name, raw_description),
                        ),
                        PickerField::new("kind_label", "rule"),
                        PickerField::new("description", description),
                    ]),
                )
            }
        }
    }

    fn selection_for_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<AddValidationSetLibrarySelection> {
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
                self.state.validation_sets.get(entry.index).map(|set| {
                    AddValidationSetLibrarySelection {
                        kind: entry.kind,
                        name: set.name.clone(),
                    }
                })
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                self.state.reusable_rules.get(entry.index).map(|rule| {
                    AddValidationSetLibrarySelection {
                        kind: entry.kind,
                        name: rule.name.clone(),
                    }
                })
            }
        }
    }

    fn seed_new_set_from_selected_entries(&mut self) {
        let mut seeded_items = Vec::new();

        for entry in self.library_entries() {
            if !self.is_library_entry_selected(entry) {
                continue;
            }

            match entry.kind {
                AddValidationSetLibraryEntryKind::ValidationSet => {
                    if let Some(set) = self.state.validation_sets.get(entry.index) {
                        seeded_items.extend(set.rule_items.clone());
                    }
                }
                AddValidationSetLibraryEntryKind::GlobalRule => {
                    if let Some(rule) = self.state.reusable_rules.get(entry.index) {
                        seeded_items.push(common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                            position: 0,
                            name: Some(rule.name.clone()),
                            description: rule
                                .description
                                .clone()
                                .filter(|description| !description.trim().is_empty()),
                            source: Some(
                                common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                                    rule.name.clone(),
                                ),
                            ),
                        });
                    }
                }
            }
        }

        for (index, item) in seeded_items.iter_mut().enumerate() {
            item.position = index as i32;
        }

        self.state.rule_items = seeded_items;
    }

    fn normalize_draft_rule_selection(&mut self) {
        if self.state.rule_items.is_empty() {
            self.draft_rule_list_state.select(None);
            self.selected_draft_rule_index = None;
        } else {
            let focused = self
                .draft_rule_list_state
                .selected()
                .map(|index| index.min(self.state.rule_items.len() - 1));
            let selected = self
                .selected_draft_rule_index
                .map(|index| index.min(self.state.rule_items.len() - 1));
            self.draft_rule_list_state.select(focused);
            self.selected_draft_rule_index = selected;
        }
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

        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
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
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.as_slice())
    }

    pub fn rule_items_for_library_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<&[common::proto::komp_ac::table_validation::ValidationSetRuleItem]> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.as_slice())
    }

    pub fn selected_library_entry(&self) -> Option<AddValidationSetLibraryEntry> {
        let index = self.library_list_state.selected()?;
        self.library_entries().get(index).copied()
    }

    pub fn selected_delete_targets(&self) -> Vec<AddValidationSetDeleteTarget> {
        self.selected_library_entries
            .iter()
            .map(|selection| match selection.kind {
                AddValidationSetLibraryEntryKind::ValidationSet => {
                    AddValidationSetDeleteTarget::ValidationSet {
                        name: selection.name.clone(),
                    }
                }
                AddValidationSetLibraryEntryKind::GlobalRule => {
                    AddValidationSetDeleteTarget::GlobalRule {
                        name: selection.name.clone(),
                    }
                }
            })
            .collect()
    }

    pub fn remove_library_targets(&mut self, targets: &[AddValidationSetDeleteTarget]) {
        let set_names = targets
            .iter()
            .filter_map(|target| match target {
                AddValidationSetDeleteTarget::ValidationSet { name } => Some(name.as_str()),
                AddValidationSetDeleteTarget::GlobalRule { .. } => None,
            })
            .collect::<BTreeSet<_>>();
        let rule_names = targets
            .iter()
            .filter_map(|target| match target {
                AddValidationSetDeleteTarget::GlobalRule { name } => Some(name.as_str()),
                AddValidationSetDeleteTarget::ValidationSet { .. } => None,
            })
            .collect::<BTreeSet<_>>();

        self.state
            .validation_sets
            .retain(|set| !set_names.contains(set.name.as_str()));
        self.state.validation_set_names = self
            .state
            .validation_sets
            .iter()
            .map(|set| set.name.clone())
            .collect();
        self.state
            .reusable_rules
            .retain(|rule| !rule_names.contains(rule.name.as_str()));
        self.state.reusable_rule_names = self
            .state
            .reusable_rules
            .iter()
            .map(|rule| rule.name.clone())
            .collect();

        self.selected_library_entries.clear();
        self.state.start_new_set();
        self.normalize_preview_rule_selection();
        self.set_library_loaded();
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
    }

    pub fn remove_current_library_seed_selection(&mut self) {
        let Some(index) = self.library_list_state.selected() else {
            return;
        };
        let Some(entry) = self.library_entries().get(index).copied() else {
            return;
        };
        let Some(selection) = self.selection_for_entry(entry) else {
            return;
        };
        self.selected_library_entries.remove(&selection);
    }

    pub fn button_label(button: AddValidationSetButton, _in_new_set_draft: bool) -> String {
        match button {
            AddValidationSetButton::NewSet => crate::tr!("validation-set-btn-new-set"),
            AddValidationSetButton::SaveSet => crate::tr!("validation-set-btn-save-set"),
            AddValidationSetButton::AddGlobalRule => crate::tr!("validation-set-btn-unselect"),
            AddValidationSetButton::PrivateRule => crate::tr!("validation-set-btn-private-rule"),
            AddValidationSetButton::GlobalRule => crate::tr!("validation-set-btn-global-rule"),
            AddValidationSetButton::Remove => crate::tr!("common-remove"),
            AddValidationSetButton::Cancel => crate::tr!("common-cancel"),
        }
    }

    pub fn visible_buttons(&self) -> Vec<AddValidationSetButton> {
        let mut buttons = Vec::new();
        if !self.new_set_draft_active {
            buttons.push(AddValidationSetButton::NewSet);
            buttons.push(AddValidationSetButton::GlobalRule);
            buttons.push(AddValidationSetButton::Remove);
            buttons.push(AddValidationSetButton::Cancel);
            return buttons;
        }
        buttons.push(AddValidationSetButton::SaveSet);
        buttons.push(AddValidationSetButton::PrivateRule);
        buttons.push(AddValidationSetButton::Cancel);
        buttons
    }
}
