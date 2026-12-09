impl AddValidationSetPageState {
    pub fn preview_text(&self) -> String {
        if self.new_set_draft_active {
            match self.selected_draft_rule_entry() {
                Some(AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index }) => {
                    let Some(item) = self.state().rule_items.get(rule_item_index) else {
                        return crate::tr!("preview-select-rule");
                    };
                    return format_rule_item_preview_text(self.state(), item);
                }
                Some(AddValidationSetDraftRuleEntry::GlobalRule(entry)) => {
                    let Some(rule) = self.state().reusable_rules.get(entry.index) else {
                        return crate::tr!("preview-select-rule");
                    };
                    let item = common::proto::kompress::table_validation::ValidationSetRuleItem {
                        position: 0,
                        name: Some(rule.name.clone()),
                        description: rule.description.clone(),
                        source: Some(
                            common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                                rule.name.clone(),
                            ),
                        ),
                    };
                    return format_rule_item_preview_text(self.state(), &item);
                }
                None => return crate::tr!("preview-select-rule"),
            };
        }

        format_set_preview_text(self.editor.data_provider())
    }

    pub fn preview_title(&self) -> String {
        if self.new_set_draft_active {
            crate::tr!("validation-set-rule-preview-title")
        } else {
            crate::tr!("validation-set-set-preview-title")
        }
    }

    pub fn selected_rule_preview_data(&self) -> anyhow::Result<Option<RuleItemPreviewData>> {
        if self.new_set_draft_active {
            let Some(entry) = self.selected_draft_rule_entry() else {
                return Ok(None);
            };

            return match entry {
                AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index } => {
                    let Some(item) = self.state().rule_items.get(rule_item_index) else {
                        return Ok(None);
                    };
                    build_rule_item_preview_data(self.state(), item).map(Some)
                }
                AddValidationSetDraftRuleEntry::GlobalRule(entry) => {
                    let Some(rule) = self.state().reusable_rules.get(entry.index) else {
                        return Ok(None);
                    };
                    let item = common::proto::kompress::table_validation::ValidationSetRuleItem {
                        position: 0,
                        name: Some(rule.name.clone()),
                        description: rule.description.clone(),
                        source: Some(
                            common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                                rule.name.clone(),
                            ),
                        ),
                    };
                    build_rule_item_preview_data(self.state(), &item).map(Some)
                }
            };
        }

        let Some(index) = self
            .draft_rule_list_state
            .selected()
            .filter(|index| *index < self.state().rule_items.len())
        else {
            return Ok(None);
        };

        build_rule_item_preview_data(self.state(), &self.state().rule_items[index]).map(Some)
    }

    pub fn preview_data_for_global_rule_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> anyhow::Result<Option<RuleItemPreviewData>> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return Ok(None);
        }

        let Some(rule) = self.state().reusable_rules.get(entry.index) else {
            return Ok(None);
        };
        let item = common::proto::kompress::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some(rule.name.clone()),
            description: rule.description.clone(),
            source: Some(
                common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                    rule.name.clone(),
                ),
            ),
        };
        build_rule_item_preview_data(self.state(), &item).map(Some)
    }

    pub fn preview_data_for_library_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> anyhow::Result<Option<RuleItemPreviewData>> {
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
                let Some(set) = self.state().validation_sets.get(entry.index) else {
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
                build_rule_item_preview_data(self.state(), &set.rule_items[index]).map(Some)
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                self.preview_data_for_global_rule_entry(entry)
            }
        }
    }

    pub fn existing_selection_preview_data(&self) -> anyhow::Result<Option<RuleItemPreviewData>> {
        let Some(entry) = self.selected_library_entry() else {
            return Ok(None);
        };

        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
                let Some(set) = self.state().validation_sets.get(entry.index) else {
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
                build_rule_item_preview_data(self.state(), &set.rule_items[index]).map(Some)
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                let Some(rule) = self.state().reusable_rules.get(entry.index) else {
                    return Ok(None);
                };
                let item = common::proto::kompress::table_validation::ValidationSetRuleItem {
                    position: 0,
                    name: Some(rule.name.clone()),
                    description: rule.description.clone(),
                    source: Some(
                        common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                            rule.name.clone(),
                        ),
                    ),
                };
                build_rule_item_preview_data(self.state(), &item).map(Some)
            }
        }
    }

    pub fn selected_library_entry_count(&self) -> usize {
        self.selected_library_entries.len()
    }

    pub fn set_library_loaded(&mut self) {
        if self.state().validation_sets.is_empty() && self.state().reusable_rules.is_empty() {
            self.library_list_state.select(None);
            self.preview_rule_list_state.select(None);
        } else if self.library_list_state.selected().is_none() {
            self.apply_library_entry_by_position(0);
        } else if self
            .library_list_state
            .selected()
            .is_some_and(|index| index >= self.library_entries().len())
        {
            self.apply_library_entry_by_position(0);
        }
    }

}
