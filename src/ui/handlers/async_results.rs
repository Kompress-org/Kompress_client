use crate::dialog::{hide_dialog, show_dialog};
use crate::focus_manager::ClientFocusManager;
use crate::navigation::{Page, Router};
use crate::pages::change_password::ChangePasswordResult;
use crate::pages::import_export::import::logic::ImportResult;
use crate::pages::login;
use crate::pages::login::LoginResult;
use crate::pages::register;
use crate::pages::register::RegisterResult;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::ui::handlers::context::DialogPurpose;
use anyhow::Result;
use tokio::sync::mpsc;
use tracing::error;

pub async fn process_login_result(
    receiver: &mut mpsc::Receiver<LoginResult>,
    router: &mut Router,
    app_state: &mut AppState,
    grpc_client: &mut GrpcClient,
    orchestrator: &mut ClientFocusManager,
    buffers: &mut crate::buffer::BufferState,
    pane_editors: &mut crate::buffer::PaneEditors,
) -> bool {
    let Page::Login(page) = &mut router.current else {
        let _ = receiver.try_recv();
        return false;
    };

    match receiver.try_recv() {
        Ok(LoginResult::Success(response)) if response.second_factor.is_some() => {
            page.clear();
            page.editor = tui_pages::canvas::FormEditor::new(page.state().clone());
            hide_dialog(orchestrator);
            let (_, intent) = crate::navigation::NavigationCoordinator::navigate(
                crate::navigation::NavigationEvent::NavigateTo(crate::buffer::AppView::VerifyLogin),
                router,
                buffers,
                pane_editors,
                app_state,
            );
            if let Some(intent) = intent {
                use crate::focus_manager::FocusManagerExt;
                orchestrator.apply_client_focus_intent(intent);
            }
            true
        }
        Ok(LoginResult::Success(response)) => {
            grpc_client.set_auth_token(Some(response.access_token.clone()));
            let result = if response.requires_security_setup {
                LoginResult::Success(response)
            } else {
                match crate::table_scope::load_profile_tree(grpc_client).await {
                    Ok(profile_tree) => {
                        app_state.profile_tree = profile_tree;
                        LoginResult::Success(response)
                    }
                    Err(error) => {
                        grpc_client.set_auth_token(app_state.auth_state.auth_token.clone());
                        LoginResult::ConnectionError(format!(
                            "Login succeeded, but the authorized profile tree could not be loaded: {error:#}"
                        ))
                    }
                }
            };
            let needs_redraw = login::handle_login_result(result, app_state, page, orchestrator);
            grpc_client.set_auth_token(app_state.auth_state.auth_token.clone());
            needs_redraw
        }
        Ok(result) => {
            let needs_redraw = login::handle_login_result(result, app_state, page, orchestrator);
            grpc_client.set_auth_token(app_state.auth_state.auth_token.clone());
            needs_redraw
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Login result channel disconnected unexpectedly.");
            false
        }
    }
}

pub fn process_register_result(
    receiver: &mut mpsc::Receiver<RegisterResult>,
    app_state: &mut AppState,
    router: &mut Router,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    let Page::Register(register_state) = &mut router.current else {
        let _ = receiver.try_recv();
        return false;
    };

    match receiver.try_recv() {
        Ok(result) => {
            register::handle_registration_result(result, app_state, register_state, orchestrator)
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Register result channel disconnected unexpectedly.");
            false
        }
    }
}

pub fn process_change_password_result(
    receiver: &mut mpsc::Receiver<ChangePasswordResult>,
    app_state: &mut AppState,
    router: &mut Router,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    let Page::ChangePassword(change_password_state) = &mut router.current else {
        let _ = receiver.try_recv();
        return false;
    };

    match receiver.try_recv() {
        Ok(result) => crate::pages::change_password::handle_change_password_result(
            result,
            app_state,
            change_password_state,
            orchestrator,
        ),
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Change password result channel disconnected unexpectedly.");
            false
        }
    }
}

pub fn process_save_table_result(
    receiver: &mut mpsc::Receiver<Result<String>>,
    router: &mut Router,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            hide_dialog(orchestrator);
            match result {
                Ok(ref success_message) => {
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-save-success-title"),
                        success_message,
                        vec![crate::tr!("common-ok")],
                        DialogPurpose::SaveTableSuccess,
                    );
                    if let Page::AddTable(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                    }
                }
                Err(e) => {
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-save-failed-title"),
                        &format!("{:#}", e),
                        vec![crate::tr!("common-ok")],
                        DialogPurpose::LoginFailed,
                    );
                    app_state.interaction.command_message =
                        crate::tr!("status-save-failed", "error" => format!("{}", e));
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save table result channel disconnected unexpectedly.");
            false
        }
    }
}

pub fn process_save_logic_result(
    receiver: &mut mpsc::Receiver<Result<String>>,
    router: &mut Router,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            hide_dialog(orchestrator);
            match result {
                Ok(ref success_message) => {
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-save-success-title"),
                        success_message,
                        vec![crate::tr!("common-ok")],
                        DialogPurpose::SaveLogicSuccess,
                    );
                    if let Page::AddLogic(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                    }
                }
                Err(e) => {
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-save-failed-title"),
                        &format!("{:#}", e),
                        vec![crate::tr!("common-ok")],
                        DialogPurpose::LoginFailed,
                    );
                    app_state.interaction.command_message =
                        crate::tr!("status-save-failed", "error" => format!("{}", e));
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save logic result channel disconnected unexpectedly.");
            false
        }
    }
}

pub fn process_save_validation_result(
    receiver: &mut mpsc::Receiver<Result<String>>,
    router: &mut Router,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            hide_dialog(orchestrator);
            let is_delete_result = app_state.interaction.pending_validation_delete_result;
            app_state.interaction.pending_validation_delete_result = false;
            match result {
                Ok(ref success_message) => {
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-save-success-title"),
                        success_message,
                        vec![crate::tr!("common-ok")],
                        if is_delete_result {
                            DialogPurpose::DeleteValidationSuccess
                        } else {
                            DialogPurpose::SaveValidationSuccess
                        },
                    );
                    if is_delete_result {
                        // The delete path already pruned the Add_Rules library list.
                    } else if let Page::AddValidation(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.mark_assignments_saved();
                    } else if let Page::AddValidationRule(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                    } else if let Page::AddValidationSet(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                    }
                }
                Err(e) => {
                    app_state.interaction.command_message =
                        crate::tr!("status-save-failed", "error" => format!("{}", e));
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-save-error-title"),
                        &e.to_string(),
                        vec![crate::tr!("common-ok")],
                        DialogPurpose::LoginFailed,
                    );
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save validation result channel disconnected unexpectedly.");
            false
        }
    }
}

pub fn process_form_save_result(
    receiver: &mut mpsc::Receiver<crate::pages::forms::AsyncFormSaveCompletion>,
    app_state: &mut AppState,
    grpc_client: &crate::services::grpc_client::GrpcClient,
    orchestrator: &mut ClientFocusManager,
) -> (bool, Option<(tui_pages::ActionTicket, bool)>) {
    match receiver.try_recv() {
        Ok(completion) => {
            app_state.forms_runtime.finish_job();
            let action_ticket = completion.action_ticket;
            let succeeded = completion.outcome.is_ok();
            match completion.outcome {
                Ok(save_result) => {
                    crate::pages::forms::apply_async_save_result(app_state, save_result)
                }
                Err(failure) => {
                    if let Some(blocker) = crate::pages::forms::rate_dependency(&failure.error) {
                        crate::pages::forms::show_rate_dependency(
                            blocker, app_state, &failure.editor_instance, orchestrator,
                        );
                    } else if let Some(details) =
                        crate::pages::forms::missing_account_details(&failure.error)
                    {
                        let field_index = app_state
                            .form_state_for_instance_ref(&failure.editor_instance)
                            .and_then(|form| {
                                form.fields
                                    .iter()
                                    .position(|field| field.data_key == details.field)
                            });
                        if let Some(field_index) = field_index {
                            let is_subaccount = !details.existing_prefix.is_empty();
                            let missing_suffix = details
                                .account
                                .strip_prefix(&details.existing_prefix)
                                .unwrap_or(&details.account)
                                .trim_start_matches('/');
                            let title = if is_subaccount {
                                "Subaccount not found"
                            } else {
                                "Account not found"
                            };
                            let message = if is_subaccount {
                                format!(
                                    "Account '{}' exists, but subaccount '{}' does not.\n\
                                     Creating it will add '{}' in {}.",
                                    details.existing_prefix,
                                    missing_suffix,
                                    details.account,
                                    details.currency,
                                )
                            } else {
                                format!(
                                    "Account '{}' does not exist.\n\
                                     No matching parent account was found.",
                                    details.account,
                                )
                            };
                            let create_label = if is_subaccount {
                                "Create subaccount"
                            } else {
                                "Create account"
                            };
                            app_state.pending_missing_account =
                                Some(crate::state::app::state::PendingMissingAccount {
                                    field_index,
                                    profile_name: app_state
                                        .form_state_for_instance_ref(&failure.editor_instance)
                                        .map(|form| form.profile_name.clone())
                                        .unwrap_or_default(),
                                    account: details.account,
                                    existing_prefix: details.existing_prefix,
                                    currency: details.currency,
                                });
                            app_state.interaction.command_message =
                                "Account must be created before this row can be saved.".to_string();
                            show_dialog(
                                orchestrator,
                                title,
                                &message,
                                vec!["Cancel".to_string(), create_label.to_string()],
                                DialogPurpose::MissingAccount,
                            );
                        } else {
                            app_state.interaction.command_message = crate::tr!(
                                "status-save-failed",
                                "error" => format!("{}", failure.error)
                            );
                            show_dialog(
                                orchestrator,
                                &crate::tr!("dialog-save-failed-title"),
                                &format!("{:#}", failure.error),
                                vec![crate::tr!("common-ok")],
                                DialogPurpose::SaveFormFailed,
                            );
                        }
                    } else if let Some(review) = failure.error.downcast_ref::<crate::pages::forms::CalculationReview>() {
                        app_state.pending_calculation_save = Some((failure.editor_instance.clone(), review.clone()));
                        show_dialog(
                            orchestrator,
                            &crate::tr!("dialog-computed-values-changed-title"),
                            &review.to_string(),
                            vec![crate::tr!("common-cancel"), crate::tr!("record-calculation-save")],
                            DialogPurpose::ConfirmCalculatedSave,
                        );
                    } else if crate::pages::forms::is_computed_value_mismatch(&failure.error) {
                        let _ = crate::pages::forms::runtime::schedule_full_computed_refresh_for_instance(
                            grpc_client,
                            app_state,
                            &failure.editor_instance,
                        );
                        app_state.interaction.command_message =
                            crate::tr!("status-computed-values-refreshed");
                        show_dialog(
                            orchestrator,
                            &crate::tr!("dialog-computed-values-changed-title"),
                            &crate::tr!("dialog-computed-values-changed-message"),
                            vec![crate::tr!("common-ok")],
                            DialogPurpose::ComputedValuesChanged,
                        );
                    } else if crate::pages::forms::is_versioned_update_confirmation(&failure.error)
                    {
                        app_state.pending_rate_review = failure.error.downcast_ref::<crate::pages::forms::RateReview>()
                            .map(|review| (failure.editor_instance.clone(), review.clone()));
                        let affected_profiles =
                            crate::pages::forms::versioned_update_affected_profiles(&failure.error);
                        app_state.pending_versioned_update_path =
                            Some(failure.editor_instance.path().to_string());
                        if app_state.pending_rate_review.is_none()
                            && let Some(form) = app_state.form_state_for_path(failure.editor_instance.path())
                        {
                            form.confirmed_affected_profiles = affected_profiles;
                        }
                        app_state.interaction.command_message = crate::tr!(
                            "status-save-failed",
                            "error" => format!("{}", failure.error)
                        );
                        show_dialog(
                            orchestrator,
                            "Referenced data is in use",
                            &format!("{:#}", failure.error),
                            vec![
                                "Save version first".to_string(),
                                "Update anyway".to_string(),
                                crate::tr!("common-cancel"),
                            ],
                            DialogPurpose::ConfirmVersionedUpdate,
                        );
                    } else if let Some(review) = failure.error.downcast_ref::<crate::pages::forms::RateReview>() {
                        review.show(app_state, failure.editor_instance.clone(), orchestrator, None);
                    } else if crate::pages::forms::is_row_stale(&failure.error) {
                        app_state.interaction.command_message = crate::tr!(
                            "status-save-failed",
                            "error" => format!("{}", failure.error)
                        );
                        show_dialog(
                            orchestrator,
                            &crate::tr!("dialog-row-stale-title"),
                            &format!("{:#}", failure.error),
                            vec![crate::tr!("common-ok")],
                            DialogPurpose::RowStale,
                        );
                    } else if crate::pages::forms::is_row_id_conflict(&failure.error) {
                        app_state.pending_post_as_new_path =
                            Some(failure.editor_instance.path().to_string());
                        app_state.interaction.command_message = crate::tr!(
                            "status-save-failed",
                            "error" => format!("{}", failure.error)
                        );
                        show_dialog(
                            orchestrator,
                            &crate::tr!("dialog-row-id-conflict-title"),
                            &format!(
                                "{:#}\n\n{}",
                                failure.error,
                                crate::tr!("dialog-row-id-conflict-message")
                            ),
                            vec![crate::tr!("common-create-new"), crate::tr!("common-cancel")],
                            DialogPurpose::ConfirmPostAsNew,
                        );
                    } else {
                        if crate::pages::forms::is_computed_preparation_error(&failure.error) {
                            let _ = crate::pages::forms::runtime::schedule_full_computed_refresh_for_instance(
                                grpc_client,
                                app_state,
                                &failure.editor_instance,
                            );
                        }
                        app_state.interaction.command_message = crate::tr!(
                            "status-save-failed",
                            "error" => format!("{}", failure.error)
                        );
                        show_dialog(
                            orchestrator,
                            &crate::tr!("dialog-save-failed-title"),
                            &format!("{:#}", failure.error),
                            vec![crate::tr!("common-ok")],
                            DialogPurpose::SaveFormFailed,
                        );
                    }
                }
            }
            (true, Some((action_ticket, succeeded)))
        }
        Err(mpsc::error::TryRecvError::Empty) => (false, None),
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save form result channel disconnected unexpectedly.");
            (false, None)
        }
    }
}

pub fn process_import_result(
    receiver: &mut mpsc::Receiver<ImportResult>,
    router: &mut Router,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    match receiver.try_recv() {
        Ok(mut import_result) => {
            match import_result.result {
                Ok(message) => {
                    import_result.state.status_message = message.clone();
                    if let Page::Import(page) = &mut router.current {
                        *page.state_mut() = import_result.state;
                    }
                    app_state.interaction.command_message = message.clone();
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-import-success-title"),
                        &message,
                        vec![crate::tr!("common-ok")],
                        DialogPurpose::ImportSuccess,
                    );
                }
                Err(error) => {
                    let message = crate::pages::import_export::import::logic::import_failure_message(
                        &error, import_result.state.failed_csv_row,
                    );
                    import_result.state.status_message = message.clone();
                    import_result.state.progress.last_error = message.clone();
                    if let Page::Import(page) = &mut router.current {
                        *page.state_mut() = import_result.state;
                    }
                    app_state.interaction.command_message = message.clone();
                    show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-import-failed-title"),
                        &message,
                        vec![crate::tr!("common-ok")],
                        DialogPurpose::ImportFailed,
                    );
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Import result channel disconnected unexpectedly.");
            false
        }
    }
}
