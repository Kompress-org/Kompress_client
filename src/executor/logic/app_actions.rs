impl ActionExecutor {
    fn handle_app_action(
        action: AppAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        config: &Config,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
    ) -> Option<AppAction> {
        match action {
            AppAction::OpenRateChoice { path, origin } => crate::pages::rates::logic::open(state, grpc, path, origin),
            AppAction::PostingTemplate(key, action) => crate::pages::posting_templates::logic::handle(key, action, state, grpc, orchestrator),
            AppAction::PostingTemplateApply(key, request) => crate::pages::posting_templates::logic::apply(key, request, state, grpc),
            AppAction::Accounting(action) => crate::pages::accounting::logic::handle(action, state, grpc, router, orchestrator, config),
            AppAction::AccountingMutation(mutation) => crate::pages::accounting::logic::mutate(mutation, state, grpc, orchestrator, config),
            AppAction::Security(operation) => {
                if let crate::navigation::Page::Security(page) = &mut router.current { page.start(operation); }
                None
            }
            AppAction::SshAuth(operation) => {
                if let crate::navigation::Page::SshAuth(page) = &mut router.current {
                    crate::ssh_auth::logic::start(page, operation, orchestrator);
                }
                None
            }
            AppAction::TriggerLogin { username, password, remember } => {
                crate::pages::login::logic::handle_login_side_effect(
                    username,
                    password,
                    remember,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::LoginSecondary => Some(AppAction::ReplaceCurrentBuffer(
                if state.auth_state.auth_token.is_some() {
                    AppView::Auth
                } else {
                    AppView::Register
                },
            )),
            AppAction::Logout => {
                let message = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::tui::functions::common::logout::logout(
                            state,
                            buffer,
                            pane_editors,
                            grpc.channel(),
                        ),
                    )
                });
                grpc.set_auth_token(None);
                state.selected_profile = None;
                state.table_catalog = None;
                state.interaction.command_message = message;
                Some(AppAction::Navigate(AppView::Login))
            }
            AppAction::TriggerRegister {
                username,
                email,
                password,
                password_confirmation,
                timezone,
                phone_country,
            } => {
                crate::pages::register::logic::handle_register_side_effect(
                    username,
                    email,
                    password,
                    password_confirmation,
                    timezone,
                    phone_country,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerChangePassword {
                current_password,
                new_password,
                new_password_confirmation,
            } => {
                crate::pages::change_password::logic::handle_change_password_side_effect(
                    state.auth_state.auth_token.clone(),
                    current_password,
                    new_password,
                    new_password_confirmation,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerResetUserPassword {
                username,
                new_password,
                new_password_confirmation,
            } => {
                crate::pages::change_password::logic::handle_reset_password_side_effect(
                    state.auth_state.auth_token.clone(),
                    username,
                    new_password,
                    new_password_confirmation,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::ContinueSelectedProfile => {
                crate::pages::intro::handle_continue_selected_profile(
                    state,
                    grpc,
                    config,
                    orchestrator,
                )
            }
            AppAction::SetSelectedProfile { profile_name } => {
                if let Err(e) = state.set_selected_profile(profile_name) {
                    tracing::error!("Failed to persist selected profile: {}", e);
                }
                None
            }
            AppAction::OpenAdminPicker => {
                crate::pages::admin::admin::logic::handle_open_admin_picker(
                    state,
                    orchestrator,
                    grpc,
                    router,
                );
                None
            }
            AppAction::OpenImport {
                profile_name,
                table_name,
            } => match tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(Self::validate_import_targets_empty(
                    state,
                    grpc,
                    &profile_name,
                    &table_name,
                ))
            }) {
                Ok(()) => Some(AppAction::OpenImport {
                    profile_name,
                    table_name,
                }),
                Err(error) => {
                    let message = format!("{:#}", error);
                    state.interaction.command_message = message.clone();
                    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                        DialogData::new(
                            &crate::tr!("dialog-import-blocked-title"),
                            &message,
                            vec![crate::tr!("common-ok")],
                            crate::ui::handlers::context::DialogPurpose::ImportFailed,
                        ),
                    ));
                    None
                }
            },
            AppAction::OpenAddValidation { .. }
            | AppAction::OpenAddValidationSet { .. }
            | AppAction::OpenAddValidationRule { .. }
            | AppAction::OpenAddValidationRuleForSet { .. }
            | AppAction::OpenAddTable { .. }
            | AppAction::OpenAddLogic { .. }
            | AppAction::OpenExport { .. } => Some(action),
            AppAction::TriggerSaveTable { draft } => {
                // Any valid profile name is accepted: an existing one adds the
                // table to that profile, a new one creates the profile.
                crate::pages::add_table::logic::handle_save_side_effect(
                    draft,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerSaveLogic { draft } => {
                crate::pages::add_logic::logic::handle_save_side_effect(
                    draft,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerSaveValidation { draft } => {
                crate::pages::add_validation::logic::handle_save_side_effect(
                    draft,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerSaveValidationRule { draft } => {
                crate::pages::add_validation_rule::logic::handle_save_side_effect(
                    draft,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerSaveValidationSet { draft } => {
                crate::pages::add_validation_set::logic::handle_save_side_effect(
                    draft,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerDeleteValidationSetLibraryItems { targets } => {
                crate::pages::add_validation_set::logic::handle_delete_side_effect(
                    targets,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::ConfirmDeleteValidationSetLibraryItems { targets } => {
                let count = targets.len();
                state.interaction.pending_validation_delete_targets = targets;
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                    crate::dialog::DialogData::new(
                        "Confirm delete",
                        format!("Delete {} selected validation item(s)?", count),
                        vec![crate::tr!("common-remove"), crate::tr!("common-cancel")],
                        crate::ui::handlers::context::DialogPurpose::ConfirmDeleteValidationLibraryItems,
                    ),
                ));
                None
            }
            AppAction::ConfirmDeleteFormRow { path, record_id } => {
                state.pending_form_delete =
                    Some(crate::state::app::state::PendingFormDelete { path, record_id });
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                    crate::dialog::DialogData::new(
                        "Delete entry",
                        format!("Delete entry {}?", record_id),
                        vec![crate::tr!("common-delete"), crate::tr!("common-cancel")],
                        crate::ui::handlers::context::DialogPurpose::ConfirmDeleteFormRow,
                    ),
                ));
                None
            }
            AppAction::ConfirmArchiveFormRow { path } => {
                let Some(form) = state.form_state_for_path_ref(&path) else {
                    return None;
                };
                let message = crate::pages::forms::logic::archive_confirmation_message(form);
                state.pending_form_archive =
                    Some(crate::state::app::state::PendingFormArchive { path });
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                    crate::dialog::DialogData::new(
                        "Archive entry",
                        message,
                        vec!["Archive".to_string(), crate::tr!("common-cancel")],
                        crate::ui::handlers::context::DialogPurpose::ConfirmArchiveFormRow,
                    ),
                ));
                None
            }
            AppAction::PreviewCsvImport => {
                if let Page::Import(page) = &mut router.current {
                    crate::pages::import_export::import::logic::handle_preview_csv_action(
                        page, state, grpc,
                    );
                }
                None
            }
            AppAction::ExportCsvImportHead => {
                if let Page::Import(page) = &mut router.current {
                    crate::pages::import_export::import::logic::handle_export_head_action(
                        page, state, grpc,
                    );
                }
                None
            }
            AppAction::RunCsvImport => {
                if let Page::Import(page) = &mut router.current {
                    crate::pages::import_export::import::logic::handle_import_csv_action(
                        page,
                        state,
                        orchestrator,
                        grpc,
                    );
                }
                None
            }
            AppAction::RunCsvExport => {
                if let Page::Export(page) = &mut router.current {
                    crate::pages::import_export::export::logic::handle_export_csv_action(
                        page,
                        state,
                        orchestrator,
                        grpc,
                    );
                }
                None
            }
            AppAction::RunPrintJsonExport => {
                if let Page::Print(page) = &mut router.current {
                    crate::pages::print::logic::handle_export_json_action(
                        page,
                        state,
                        orchestrator,
                        grpc,
                    );
                }
                None
            }
            AppAction::OpenPostingTemplates => {
                if let Some(profile) = crate::pages::posting_templates::state::selected_profile(state.selected_profile.as_deref()).map(str::to_owned) {
                    let result = tokio::task::block_in_place(|| {
                        tokio::runtime::Handle::current().block_on(crate::pages::posting_templates::picker::templates(grpc, &profile))
                    });
                    match result {
                        Ok(list) => {
                            state.posting_templates.lists.insert(profile.clone(), list);
                            Some(AppAction::Navigate(AppView::PostingTemplates { profile_name: profile }))
                        }
                        Err(error) => {
                            state.interaction.command_message = format!("{error:#}");
                            None
                        }
                    }
                } else {
                    state.interaction.command_message = crate::tr!("posting-template-select-profile");
                    None
                }
            }
            AppAction::OpenDocumentArchive => {
                let response = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(grpc.get_documents(
                        common::proto::komp_ac::document_data::GetDocumentsRequest {
                            profile_name: state.selected_profile.clone().unwrap_or_default(),
                            schema_id: None,
                            limit: 200,
                            template_name: None,
                            source_profile_name: None,
                            source_table_name: None,
                        },
                    ))
                });
                let entries = response.and_then(|response| response.documents.into_iter()
                    .map(crate::pages::print::logic::document_to_archive_entry)
                    .collect::<anyhow::Result<Vec<_>>>());
                match entries {
                    Ok(entries) => {
                        let mut data = PrintPreviewData::document_archive(entries);
                        crate::pages::print::state::load_latest_archive_entry(&mut data);
                        Some(AppAction::Navigate(AppView::PrintPreview { data }))
                    }
                    Err(error) => {
                        let message = format!("Failed to load document archive: {error:#}");
                        state.interaction.command_message = message.clone();
                        orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                            DialogData::new(
                                "Documents",
                                &message,
                                vec![crate::tr!("common-ok")],
                                crate::ui::handlers::context::DialogPurpose::ImportFailed,
                            ),
                        ));
                        None
                    }
                }
            }
            AppAction::SavePrintPreview => {
                if let Page::PrintPreview(page) = &mut router.current {
                    crate::pages::print::logic::handle_save_preview_action(
                        page,
                        state,
                        orchestrator,
                        grpc,
                    );
                    let active_index = buffer.active_index;
                    if let Some(active_view) = buffer.history.get_mut(active_index) {
                        *active_view = AppView::PrintPreview {
                            data: page.data.clone(),
                        };
                        pane_editors.sync_editor_pane(buffer);
                    }
                }
                None
            }
            AppAction::ToggleAddValidationLibrarySearch => {
                if let Page::AddValidation(page) = &mut router.current {
                    crate::pages::add_validation::logic::toggle_library_search(page, orchestrator);
                }
                None
            }
            AppAction::SelectAddValidationLibrarySearchResult => {
                if let Page::AddValidation(page) = &mut router.current {
                    crate::pages::add_validation::logic::select_library_search_result(
                        page,
                        state,
                        orchestrator,
                    );
                }
                None
            }
            AppAction::ToggleAddValidationSetLibrarySearch => {
                if let Page::AddValidationSet(page) = &mut router.current {
                    crate::pages::add_validation_set::logic::toggle_library_search(
                        page,
                        orchestrator,
                    );
                }
                None
            }
            AppAction::SelectAddValidationSetLibrarySearchResult => {
                if let Page::AddValidationSet(page) = &mut router.current {
                    crate::pages::add_validation_set::logic::select_library_search_result(
                        page,
                        state,
                        orchestrator,
                    );
                }
                None
            }
            AppAction::ReturnInlineValidationRuleToSet { draft } => {
                crate::pages::add_validation_set::logic::return_inline_validation_rule_to_set(
                    state, draft,
                )
            }
            AppAction::ShowDialog {
                title,
                message,
                buttons,
                purpose,
            } => {
                tracing::info!(target: "ui_focus", "EXECUTOR: Showing Dialog now!");
                let data = DialogData {
                    title: title.clone(),
                    message: message.clone(),
                    buttons: buttons.clone(),
                    purpose: Some(purpose),
                    is_loading: false,
                };
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(data));
                None
            }
            AppAction::HideDialog => {
                orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
                None
            }
            _ => None,
        }
    }
}
