// src/executor/dialog_executor.rs

use crate::buffer::state::{AppView, BufferState, PaneEditors};
use crate::executor::action::AppAction;
use crate::executor::logic::ActionExecutor;
use crate::focus_manager::FocusManagerExt;
use crate::navigation::Page;
use crate::ui::handlers::context::DialogPurpose;
use crate::{
    dialog::DialogResult, navigation::Router, state::app::state::AppState,
    state::pages::auth::default_view_for_role,
};

impl ActionExecutor {
    /// Tells everybody what to execute if certain button is hit in the dialog
    pub fn handle_dialog_result(
        result: DialogResult,
        state: &mut AppState,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: Option<&mut crate::focus_manager::ClientFocusManager>,
    ) -> Option<AppAction> {
        let (purpose, index) = match result {
            DialogResult::Selected { purpose, index } => (purpose, index),
            DialogResult::Dismissed => {
                state.pending_change_review = None;
                state.posting_templates.confirm = None;
                state.posting_templates.discard = None;
                state.accounting.pending = None;
                state.accounting.pending_discard = None;
                return None;
            }
        };

        match purpose {
            Some(DialogPurpose::TrustServerIdentity) => {
                if let Page::Welcome(page) = &mut router.current {
                    if index == 1 {
                        page.connection.trust_identity();
                    }
                }
            }
            Some(DialogPurpose::ConfirmSwitchConnection) => {
                if let Page::Connections(page) = &mut router.current {
                    if index == 0 {
                        page.confirm_open();
                    }
                }
            }
            Some(DialogPurpose::DiscardConnectionEdits) => {
                if let Page::Connections(page) = &mut router.current {
                    if index == 0 {
                        page.discard_edits();
                    }
                    if let Some(orchestrator) = orchestrator {
                        orchestrator.apply_client_focus_intent(
                            crate::focus_manager::register_page(page.page_spec()),
                        );
                    }
                }
            }
            Some(DialogPurpose::PostingTemplateApply) => {
                let pending = state.posting_templates.confirm.take();
                if index == 1 { return pending.map(|(key, request)| AppAction::PostingTemplateApply(key, request)); }
            }
            Some(DialogPurpose::DiscardPostingTemplate) => {
                if let Some(key) = state.posting_templates.discard.take() {
                    if index == 1 && matches!(&router.current, Page::PostingTemplate(current) if current == &key) {
                        if let Some(page) = state.posting_templates.pages.get_mut(&key) { page.reset(false); }
                        return Some(AppAction::CloseCurrentBuffer);
                    }
                }
            }
            Some(DialogPurpose::AccountingMutation) => {
                let pending = state.accounting.pending.take();
                if index == 1 {
                    return pending.map(AppAction::AccountingMutation);
                }
            }
            Some(DialogPurpose::DiscardAccountingDraft) => {
                let profile = state.accounting.pending_discard.take();
                if index == 1 {
                    if let Some(profile) = profile {
                        if matches!(&router.current, Page::Accounting(current) if current == &profile)
                        {
                            if let Some(page) = state.accounting.pages.get_mut(&profile) {
                                page.show_period();
                            }
                            return Some(AppAction::CloseCurrentBuffer);
                        }
                    }
                }
            }

            Some(DialogPurpose::DiscardCarryRules) => {
                if index == 1 {
                    state.carry_picker = None;
                }
            }
            Some(DialogPurpose::LoginSuccess) => {
                if index == 0 {
                    pane_editors.close_client_buffer(buffer);
                    pane_editors.sanitize_for_role(buffer, state.auth_state.role.as_ref());
                    return Some(AppAction::Navigate(AppView::Intro));
                } else {
                    state.interaction.command_message = crate::tr!("status-login-dialog-closed");
                }
            }

            Some(DialogPurpose::RegisterSuccess) => {
                if index == 0 {
                    pane_editors.close_client_buffer(buffer);
                    return Some(AppAction::Navigate(AppView::Login));
                }
            }

            Some(DialogPurpose::ChangePasswordSuccess) => {
                if index == 0 {
                    pane_editors.close_client_buffer(buffer);
                    return Some(AppAction::Navigate(AppView::Auth));
                }
            }

            Some(DialogPurpose::LogoutSuccess) => {
                state.interaction.command_message = crate::tr!("status-logged-out");
            }

            Some(DialogPurpose::ImportSuccess) => {
                if index == 0 {
                    state.interaction.command_message = crate::tr!("status-import-completed");
                    return Some(AppAction::ReplaceCurrentBuffer(AppView::Admin));
                }
            }

            Some(DialogPurpose::PrintExportSuccess) => {
                if index == 0 {
                    if state.pending_print_preview.take().is_some() {
                        return Some(AppAction::CloseCurrentBuffer);
                    }
                    state.interaction.command_message = crate::tr!("status-dialog-closed");
                }
                if index == 1 {
                    if let Some(data) = state.pending_print_preview.take() {
                        return Some(AppAction::ReplaceCurrentBuffer(AppView::PrintPreview {
                            data,
                        }));
                    }
                }
            }

            Some(DialogPurpose::ConfirmDeleteColumns) => {
                if index == 0 {
                    if let Page::AddTable(ref mut page) = router.current {
                        let msg = page
                            .state_mut()
                            .delete_selected_columns()
                            .unwrap_or_else(|message| message);
                        state.interaction.command_message = msg;
                    }
                } else {
                    state.interaction.command_message = crate::tr!("status-deletion-cancelled");
                }
            }

            Some(DialogPurpose::ConfirmDeleteFormRow) => {
                if index == 0 {
                    if let Some(pending) = state.pending_form_delete.take() {
                        return Some(AppAction::TriggerDeleteFormRow {
                            path: pending.path,
                            record_id: pending.record_id,
                        });
                    }
                    return None;
                }

                state.pending_form_delete = None;
                state.interaction.command_message = crate::tr!("status-deletion-cancelled");
            }

            Some(DialogPurpose::ConfirmSaveFormRowVersion) => {
                if index == 0 {
                    if let Some(pending) = state.pending_form_version_save.take() {
                        return Some(AppAction::SaveFormRowVersion {
                            path: pending.path,
                            save_after: false,
                        });
                    }
                    return None;
                }

                state.pending_form_version_save = None;
                state.interaction.command_message = "Saving the row version was cancelled.".to_string();
            }

            Some(DialogPurpose::ConfirmPostAsNew) => {
                if index == 0 {
                    if let Some(path) = state.pending_post_as_new_path.take() {
                        return Some(AppAction::FormSave { path });
                    }
                    return None;
                }

                state.pending_post_as_new_path = None;
                state.interaction.command_message = crate::tr!("status-save-cancelled");
            }

            Some(DialogPurpose::ConfirmRecordReview) => {
                use crate::pages::forms::logic::ReviewAction;
                let (instance, review) = state.pending_change_review.take()?;
                let path = instance.path().to_string();
                if state.editor_instance_for_path(&path) != instance
                    || !state.form_state_for_path_ref(&path).is_some_and(|form| review.matches(form)) {
                    state.interaction.command_message = crate::tr!("status-save-cancelled");
                    return None;
                }
                match *review.actions.get(index)? {
                    ReviewAction::Page(page) => {
                        review.show_page(state, instance, orchestrator?, page);
                        return None;
                    }
                    ReviewAction::Save if !review.review.preview_token.is_empty() => {
                        let form = state.form_state_for_path(&path)?;
                        form.change_review = Some(review.review);
                        form.confirmed_affected_profiles = review.profiles;
                    }
                    ReviewAction::RevertDate(date) => {
                        if !state.form_state_for_path(&path)?.revert_reviewed_date(date, review.review) { return None }
                    }
                    _ => {
                        state.interaction.command_message = crate::tr!("status-save-cancelled");
                        return None;
                    }
                }
                if let Some(delta) = review.change_position {
                    return Some(AppAction::FormSaveAndChangePosition { path, delta });
                }
                return Some(AppAction::FormSave { path });
            }

            Some(DialogPurpose::ConfirmVersionedUpdate) => {
                let Some(path) = state.pending_versioned_update_path.take() else {
                    return None;
                };
                if let Some((instance, pending)) = state.pending_change_review.take() {
                    if index > 1 || state.editor_instance_for_path(&path) != instance
                        || !state.form_state_for_path_ref(&path).is_some_and(|form| pending.matches(form))
                    {
                        state.interaction.command_message = crate::tr!("status-save-cancelled");
                        return None;
                    }
                    // Retry the same refresh and obtain its preview after the profile decision.
                    let form = state.form_state_for_path(&path)?;
                    form.change_review = Some(pending.review);
                    if index == 1 { form.confirmed_affected_profiles = pending.profiles; }
                }
                if index == 0 {
                    return Some(AppAction::SaveFormRowVersion {
                        path,
                        save_after: true,
                    });
                }
                if index == 1 {
                    if let Some(form) = state.form_state_for_path(&path) {
                        form.confirm_versioned_update = true;
                    }
                    return Some(AppAction::FormSave { path });
                }
                state.interaction.command_message = crate::tr!("status-save-cancelled");
            }

            Some(DialogPurpose::MissingAccount) => {
                let pending = state.pending_missing_account.take()?;
                if index == 0 {
                    if let Page::Form(path) = &router.current {
                        if let Some(editor) = state.editor_for_path(path) {
                            if let Err(error) = editor.transition_to_field(pending.field_index) {
                                tracing::warn!("Unable to focus the account field: {error}");
                            }
                        }
                    }
                    if let Some(orchestrator) = orchestrator {
                        orchestrator.apply_client_focus_intent(crate::focus_manager::focus_set(
                            crate::focus_manager::FocusTarget::Component(
                                crate::focus_manager::FORM_EDITOR,
                            ),
                        ));
                    }
                    state.interaction.command_message =
                        "Save cancelled. Change the account and save again.".to_string();
                    return None;
                }
                if index == 1 {
                    let target_path = format!("{}/ledger_accounts", pending.profile_name);
                    crate::pages::forms::picker::set_pending_prefilled_new_entry(
                        state,
                        target_path.clone(),
                        std::collections::HashMap::from([
                            ("account".to_string(), pending.account),
                            ("denomination_currency".to_string(), pending.currency),
                        ]),
                    );
                    state.interaction.command_message = if pending.existing_prefix.is_empty() {
                        "Complete the account details and save the account.".to_string()
                    } else {
                        "Complete the subaccount details and save the subaccount.".to_string()
                    };
                    return Some(AppAction::Navigate(AppView::Form(target_path)));
                }
            }

            Some(DialogPurpose::ConfirmDeleteValidationLibraryItems) => {
                if index == 0 {
                    let targets = state.interaction.pending_validation_delete_targets.clone();
                    state.interaction.pending_validation_delete_targets.clear();
                    if targets.is_empty() {
                        return None;
                    }
                    if let Page::AddValidationSet(page) = &mut router.current {
                        page.remove_library_targets(&targets);
                    }
                    return Some(AppAction::TriggerDeleteValidationSetLibraryItems { targets });
                }

                state.interaction.pending_validation_delete_targets.clear();
                state.interaction.command_message = crate::tr!("status-deletion-cancelled");
            }

            Some(DialogPurpose::DeleteValidationSuccess) => {
                if index == 0 {
                    state.interaction.command_message = crate::tr!("status-dialog-closed");
                }
            }

            Some(DialogPurpose::SaveTableSuccess)
            | Some(DialogPurpose::SaveLogicSuccess)
            | Some(DialogPurpose::SaveValidationSuccess) => {
                if index == 0 {
                    state.interaction.command_message = format!("{:?} dismissed.", purpose);
                    if matches!(purpose, Some(DialogPurpose::SaveValidationSuccess)) {
                        if matches!(router.current, Page::AddValidation(_)) {
                            return None;
                        }

                        if let Page::AddValidationRule(page) = &router.current {
                            if page.state().return_to_set {
                                let profile_name = page.state().profile_name.clone();
                                if let Some(draft) = state.pending_validation_set_draft.as_mut() {
                                    if draft.profile_name == profile_name {
                                        draft.loaded_reusable_rules_profile = None;
                                    }
                                }
                                return Some(AppAction::ReplaceCurrentBuffer(
                                    AppView::AddValidationSet { profile_name },
                                ));
                            }
                        }
                    }
                    return Some(AppAction::ReplaceCurrentBuffer(default_view_for_role(
                        state.auth_state.role.as_ref(),
                    )));
                }
            }

            Some(DialogPurpose::AdminAddTableNeedsProfile) => {
                // Clear the section state since we can't be "inside" a table list without a profile
                if let Some(orch) = orchestrator {
                    if orch.is_inside_section() {
                        orch.apply_client_focus_intent(
                            crate::focus_manager::FocusIntent::LeaveSection,
                        );
                    }
                }
                if index == 0 {
                    // Retry - stay on Admin page, user can select a profile
                    state.interaction.command_message = crate::tr!("status-select-profile-retry");
                } else {
                    // Return to Intro
                    return Some(AppAction::ReplaceCurrentBuffer(AppView::Intro));
                }
            }

            Some(DialogPurpose::DiscardValidationRuleDraft) => {
                if index == 0 {
                    if let Page::AddValidationRule(page) = &mut router.current {
                        if let Some(orch) = orchestrator {
                            orch.apply_client_focus_intent(
                                page.discard_selected_rule_and_return_to_picker(),
                            );
                        }
                    }
                } else {
                    state.interaction.command_message = crate::tr!("status-rule-changes-kept");
                }
            }

            Some(DialogPurpose::DiscardValidationSetDraft) => {
                if index == 0 {
                    if let Page::AddValidationSet(page) = &mut router.current {
                        if let Some(orch) = orchestrator {
                            orch.apply_client_focus_intent(
                                page.discard_new_set_draft_and_return_to_library(),
                            );
                        }
                    }
                } else {
                    state.interaction.command_message = crate::tr!("status-new-set-draft-kept");
                }
            }

            Some(DialogPurpose::ConfirmCloseUnsavedBuffer) => {
                if index == 1 {
                    return Some(AppAction::DiscardAndCloseCurrentFormRow);
                }
            }

            _ => {
                state.interaction.command_message = crate::tr!("status-dialog-closed");
            }
        }

        None
    }
}
