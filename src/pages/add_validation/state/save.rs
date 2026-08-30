impl AddValidationPageState {
    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        if self.state.selected_table_id.is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-no-target-table"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if let Err(error) =
            crate::pages::add_validation::logic::SaveValidationDraft::try_from(&self.state)
        {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidation {
            draft: self.state.clone(),
        }))
    }

    fn remove_selected_validation(&mut self) -> anyhow::Result<Option<AppAction>> {
        if self.state.selected_table_id.is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: crate::tr!("error-cannot-remove-no-target-table"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.clear_selected_column_pending_assignment() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-assignment-removed-title"),
                message: crate::tr!("dialog-assignment-removed-message"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.selected_column_validation().is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: crate::tr!("error-no-stored-validation-to-remove"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self
            .state
            .column_assignments
            .iter()
            .any(|assignment| assignment.dirty)
        {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: crate::tr!("error-save-cancel-pending-before-remove"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        self.state.pending_validation_removal = Some(self.state.target_column.clone());
        self.state.has_unsaved_changes = true;

        if let Err(error) =
            crate::pages::add_validation::logic::SaveValidationDraft::try_from(&self.state)
        {
            self.state.pending_validation_removal = None;
            self.state.has_unsaved_changes = false;
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidation {
            draft: self.state.clone(),
        }))
    }
}
