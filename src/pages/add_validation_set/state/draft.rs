impl AddValidationSetPageState {
    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        let state_for_save = self.state_for_save();

        let draft = match SaveValidationSetDraft::try_from(&state_for_save) {
            Ok(draft) => draft,
            Err(error) => {
                return Ok(Some(AppAction::ShowDialog {
                    title: crate::tr!("dialog-save-error-title"),
                    message: error.to_string(),
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: DialogPurpose::LoginFailed,
                }));
            }
        };

        if let Err(error) = validate_rule_items_for_save(&state_for_save, &draft.rule_items) {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidationSet {
            draft: state_for_save,
        }))
    }

    fn state_for_save(&self) -> AddValidationSetState {
        let mut state = self.state.clone();
        let deselected_private_rule_keys = state.deselected_private_rule_keys.clone();
        state
            .rule_items
            .retain(|item| match private_rule_key(item) {
                Some(key) => !deselected_private_rule_keys.contains(&key),
                None => true,
            });
        for (position, item) in state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }
        state.deselected_private_rule_keys.clear();
        state
    }

    fn start_new_set(&mut self) {
        self.state.start_new_set();
        self.library_list_state.select(None);
        self.seed_new_set_from_selected_entries();
        self.new_set_draft_active = true;
        self.normalize_draft_rule_selection();
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
        let _ = self.editor.execute(CanvasAction::MoveFirstLine);
    }

    fn selected_new_set_has_user_progress(&self) -> bool {
        let draft = self.editor.data_provider();
        self.new_set_draft_active
            && (draft.has_unsaved_changes
                || !draft.rule_items.is_empty()
                || !draft.set_name_input.trim().is_empty()
                || !draft.description_input.trim().is_empty())
    }

    pub fn discard_new_set_draft_and_return_to_library(&mut self) -> FocusIntent {
        let _ = self.editor.execute(CanvasAction::ExitEditMode);
        self.new_set_draft_active = false;
        self.state.start_new_set();
        self.draft_rule_list_state.select(None);
        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
        crate::focus_manager::register_page_and_enter_section(
            self.focus_targets(),
            ADD_VALIDATION_SET_SETS_SECTION,
            self.library_item_count(),
            self.library_list_state.selected().unwrap_or(0),
        )
    }

    pub fn request_return_to_library(&mut self) -> FocusIntent {
        if !self.selected_new_set_has_user_progress() {
            return self.discard_new_set_draft_and_return_to_library();
        }

        crate::focus_manager::show_dialog(DialogData {
            title: crate::tr!("dialog-discard-new-set-title"),
            message: crate::tr!("dialog-discard-new-set-message"),
            buttons: vec![crate::tr!("common-discard"), crate::tr!("common-cancel")],
            purpose: Some(DialogPurpose::DiscardValidationSetDraft),
            is_loading: false,
        })
    }

    fn confirm_new_set(&mut self) -> FocusIntent {
        let _ = self.editor.execute(CanvasAction::MoveFirstLine);
        crate::focus_manager::register_page(self.focus_targets())
    }

    fn open_private_rule(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        Ok(Some(AppAction::OpenAddValidationRuleForSet {
            draft: self.state.clone(),
        }))
    }

}
