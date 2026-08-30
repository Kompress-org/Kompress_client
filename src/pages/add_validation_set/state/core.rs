impl AddValidationSetPageState {
    pub fn new(profile_name: String) -> Self {
        let state = AddValidationSetState {
            profile_name,
            ..AddValidationSetState::default()
        };
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            library_list_state: ListState::default(),
            draft_rule_list_state: ListState::default(),
            preview_rule_list_state: ListState::default(),
            selected_draft_rule_index: None,
            selected_library_entries: BTreeSet::new(),
            new_set_draft_active: false,
        }
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
    }

    pub fn handle_key_event(
        &mut self,
        key_event: crossterm::event::KeyEvent,
    ) -> tui_pages::canvas::KeyEventOutcome {
        self.editor.handle_key_event(key_event)
    }

    pub fn mode(&self) -> AppMode {
        self.editor.mode()
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
        self.state.validation.has_unsaved_changes = changed;
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        match *section {
            ADD_VALIDATION_SET_SETS_SECTION => {
                if self.new_set_draft_active {
                    if *item < self.draft_rule_item_count() {
                        self.draft_rule_list_state.select(Some(*item));
                    }
                } else if *item < self.library_entries().len() {
                    self.library_list_state.select(Some(*item));
                    self.normalize_preview_rule_selection();
                }
            }
            ADD_VALIDATION_SET_PREVIEW_SECTION => {
                if *item < self.selected_preview_rule_item_count() {
                    self.preview_rule_list_state.select(Some(*item));
                }
            }
            _ => {}
        }
    }

}
