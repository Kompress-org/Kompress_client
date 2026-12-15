use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::focus_manager::{ClientFocusManager, FocusIntent, FocusManagerExt, FocusTarget};
use crate::navigation::{Page, Router};
use crate::pages::add_logic::state::AddLogicPageState;
use crate::pages::print::{PrintPreviewState, PrintState};
use crate::picker::ClientPickerExt;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

enum AdminPickerSelection {
    Row((String, String, i64)),
    Table((String, String)),
}

pub fn refresh_add_logic_picker_after_query_change(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    router: &mut Router,
    picker: &mut crate::picker::PickerData,
) {
    AddLogicPageState::refresh_dependency_picker_entries(picker);

    let selected_table = picker
        .add_logic_mode_ref()
        .and_then(|mode| mode.selected_table.clone());
    let Some(table_name) = selected_table else {
        return;
    };

    let Some((columns, column_types)) = (match &mut router.current {
        Page::AddLogic(page) => {
            if !page.state().table_columns_by_table.contains_key(&table_name) {
                let profile_name = page.state().profile_name.clone();
                match tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::services::ui_service::UiService::fetch_columns_with_types_for_table(
                            grpc,
                            &profile_name,
                            &table_name,
                        ),
                    )
                }) {
                    Ok(columns_with_types) => {
                        page.state_mut()
                            .set_table_columns_with_types(&table_name, columns_with_types);
                        page.sync_script_editor_context_from_state();
                    }
                    Err(error) => {
                        state.interaction.command_message = crate::tr!("status-load-columns-failed", "table" => table_name.to_string(), "error" => error.to_string());
                        return;
                    }
                }
            }

            let columns = page
                .state()
                .table_columns_by_table
                .get(&table_name)
                .cloned()
                .unwrap_or_default();
            let column_types = page
                .state()
                .table_column_types_by_table
                .get(&table_name)
                .cloned()
                .unwrap_or_default();
            Some((columns, column_types))
        }
        _ => None,
    }) else {
        return;
    };

    AddLogicPageState::rebuild_selected_table_picker_entries(
        picker,
        &table_name,
        columns.as_slice(),
        &column_types,
    );
    AddLogicPageState::refresh_dependency_picker_entries(picker);
}

pub fn select_picker_entry(
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
    router: &mut Router,
) -> Option<AppAction> {
    let add_logic_reference = orchestrator
        .with_picker(AddLogicPageState::selected_dependency_reference)
        .flatten();

    let add_logic_table = orchestrator.with_picker(selected_add_logic_table).flatten();

    if let Some(table_name) = add_logic_table {
        let columns = if let Page::AddLogic(page) = &mut router.current {
            if let Some(columns) = page.state().table_columns_by_table.get(&table_name).cloned() {
                let column_types = page
                    .state()
                    .table_column_types_by_table
                    .get(&table_name)
                    .cloned()
                    .unwrap_or_default();
                Some((columns, column_types))
            } else {
                let profile_name = page.state().profile_name.clone();
                match tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::services::ui_service::UiService::fetch_columns_with_types_for_table(
                            grpc,
                            &profile_name,
                            &table_name,
                        ),
                    )
                }) {
                    Ok(columns_with_types) => {
                        page.state_mut()
                            .set_table_columns_with_types(&table_name, columns_with_types);
                        let columns = page
                            .state()
                            .table_columns_by_table
                            .get(&table_name)
                            .cloned()
                            .unwrap_or_default();
                        let column_types = page
                            .state()
                            .table_column_types_by_table
                            .get(&table_name)
                            .cloned()
                            .unwrap_or_default();
                        page.sync_script_editor_context_from_state();
                        Some((columns, column_types))
                    }
                    Err(error) => {
                        state.interaction.command_message = crate::tr!("status-load-columns-failed", "table" => table_name.to_string(), "error" => error.to_string());
                        None
                    }
                }
            }
        } else {
            None
        };

        orchestrator.with_picker_mut(|picker| {
            picker.input.set_text(format!("%table {} ", table_name));
            if let Some((columns, column_types)) = columns.as_ref() {
                AddLogicPageState::rebuild_selected_table_picker_entries(
                    picker,
                    &table_name,
                    columns.as_slice(),
                    column_types,
                );
            } else {
                if let Some(mode) = picker.add_logic_mode_mut() {
                    mode.selected_table = Some(table_name.clone());
                }
                AddLogicPageState::refresh_dependency_picker_entries(picker);
            }
        });
        return None;
    }

    if let Some(reference) = add_logic_reference {
        if let Page::AddLogic(page) = &mut router.current {
            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
            page.insert_script_reference(&reference);
            orchestrator.apply_client_focus_intent(crate::focus_manager::focus_set(
                page.script_editor_focus_target(),
            ));
            state.interaction.command_message = format!("Inserted logic reference {}", reference);
            return None;
        }
    }

    if let Some(document_id) = orchestrator
        .with_picker(crate::pages::print::logic::selected_document_id)
        .flatten()
    {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        let document = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(grpc.get_document(
                common::proto::kompress::document_data::GetDocumentRequest {
                    document_id,
                    profile_name: state.selected_profile.clone().unwrap_or_default(),
                },
            ))
        });
        match document {
            Ok(response) => {
                let Some(document) = response.document else {
                    state.interaction.command_message =
                        format!("Document {} was not found.", document_id);
                    return None;
                };
                let entry = match crate::pages::print::logic::document_to_archive_entry(document) {
                    Ok(entry) => entry,
                    Err(error) => {
                        state.interaction.command_message =
                            format!("Invalid document snapshot: {error}");
                        return None;
                    }
                };
                let mut data = crate::buffer::PrintPreviewData::document_archive(vec![entry]);
                crate::pages::print::state::load_latest_archive_entry(&mut data);
                return Some(AppAction::Navigate(AppView::PrintPreview { data }));
            }
            Err(error) => {
                state.interaction.command_message =
                    format!("Failed to load selected document: {}", error);
                return None;
            }
        }
    }

    let form_picker = orchestrator.with_picker(|picker| {
        if let Some(form_picker) = picker.form_mode_ref() {
            return Some(Ok(form_picker.clone()));
        }

        if let Some(target) = crate::picker::object::selected_row_target(picker) {
            return Some(Err(AdminPickerSelection::Row(target)));
        }

        if let Some(target) = crate::picker::object::selected_table_target(picker) {
            return Some(Err(AdminPickerSelection::Table(target)));
        }

        None
    })??;

    let form_picker = match form_picker {
        Ok(form_picker) => form_picker,
        Err(AdminPickerSelection::Row((profile_name, table_name, record_id))) => {
            if let Page::Print(page) = &mut router.current {
                orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
                let row = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(grpc.get_table_data(
                        profile_name.clone(),
                        table_name.clone(),
                        record_id,
                    ))
                });
                match row {
                    Ok(response) => match page.add_selected_array_row(
                        profile_name,
                        table_name,
                        record_id,
                        response.data,
                    ) {
                        Ok(message) | Err(message) => {
                            state.interaction.command_message = message;
                        }
                    },
                    Err(error) => {
                        state.interaction.command_message =
                            format!("Failed to load selected print row: {}", error);
                    }
                }
                return None;
            }
            let target_path = format!("{}/{}", profile_name, table_name);
            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
            crate::pages::forms::picker::set_pending_selection(
                state,
                target_path.clone(),
                record_id,
            );
            return Some(AppAction::Navigate(AppView::Form(target_path)));
        }
        Err(AdminPickerSelection::Table((profile_name, table_name))) => {
            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
            return Some(AppAction::Navigate(AppView::Form(format!(
                "{}/{}",
                profile_name, table_name
            ))));
        }
    };
    let current_path = form_picker.path.clone();
    let profile_name = form_picker.profile_name.clone();
    if let Some(order_by) = orchestrator
        .with_picker(crate::pages::forms::picker::selected_order_by_option)
        .flatten()
    {
        orchestrator.with_picker_mut(|picker| {
            let query = crate::pages::forms::picker::complete_order_by_query(
                &picker.input_ref().text(),
                &order_by,
            );
            picker.input_mut().set_text(query);
            picker.refresh_filter();
            crate::pages::forms::picker::schedule_active_form_picker_search(state, grpc, picker);
        });
        return None;
    }
    if let Some(target) = orchestrator
        .with_picker(crate::pages::forms::picker::selected_target_option)
        .flatten()
    {
        orchestrator.with_picker_mut(|picker| {
            picker.input_mut().set_text(format!("%target {} ", target));
            picker.refresh_filter();
            crate::pages::forms::picker::schedule_active_form_picker_search(state, grpc, picker);
        });
        return None;
    }

    if let Some((target, column)) = orchestrator
        .with_picker(crate::pages::forms::picker::selected_target_column_option)
        .flatten()
    {
        orchestrator.with_picker_mut(|picker| {
            picker
                .input_mut()
                .set_text(format!("%target {} %column {} ", target, column));
            picker.refresh_filter();
            crate::pages::forms::picker::schedule_active_form_picker_search(state, grpc, picker);
        });
        return None;
    }

    if let Some((target_column, record_id, display_label, row_display_values)) = orchestrator
        .with_picker(crate::pages::forms::picker::selected_target_row)
        .flatten()
    {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);

        let editor_instance = state.editor_instance_for_path(&current_path);
        if let Some(editor) = state.editor_for_instance(&editor_instance) {
            if let Some(field_index) = editor
                .data_provider()
                .fields
                .iter()
                .position(|field| field.data_key == target_column)
            {
                let form_state = editor.data_provider_mut();
                form_state.set_field_value_with_mode(field_index, record_id.to_string(), true);
                crate::pages::forms::scripts::mark_script_override(form_state, field_index);
                form_state.apply_link_hydration(field_index, &row_display_values, record_id);
                form_state.conversion_preview_pending = true;
                crate::pages::forms::scripts::clear_dependent_script_fields(
                    form_state,
                    field_index,
                );
                let _ = crate::pages::forms::runtime::schedule_full_computed_refresh(
                    grpc,
                    state,
                    &current_path,
                );
                state.interaction.command_message =
                    format!("Set {} to {}", target_column, display_label);
            } else {
                state.interaction.command_message = format!(
                    "Target column '{}' not found in current form.",
                    target_column
                );
            }
        }

        return None;
    }

    let filter = orchestrator
        .with_picker(|picker| {
            crate::pages::forms::picker::active_filter_from_current_table_picker(state, picker).zip(
                crate::pages::forms::picker::selected_hit_filter_offset(picker),
            )
        })
        .flatten();
    let (table_name, record_id) = orchestrator
        .with_picker(crate::pages::forms::picker::selected_hit_target)
        .flatten()?;
    let target_path = if form_picker.table_name == table_name
        && !crate::pages::forms::search::active(state)
    {
        current_path.clone()
    } else {
        format!("{}/{}", profile_name, table_name)
    };

    if form_picker.search_scope == crate::picker::FormPickerSearchScope::CurrentTable {
        if let Some((filter, offset)) = filter {
            state
                .picker_filter_queries
                .insert(current_path.clone(), (filter, record_id, offset));
        } else {
            state.picker_filter_queries.remove(&current_path);
        }
    }

    orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);

    if target_path != current_path {
        crate::pages::forms::picker::set_pending_selection(state, target_path.clone(), record_id);
        return Some(AppAction::Navigate(AppView::Form(target_path)));
    }

    state.cache_form_draft_for_path(&current_path);
    if let Some(form_state) = state.form_state_for_path(&current_path) {
        form_state.filter_position = None;
    }

    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            crate::pages::forms::picker::load_selected_record(
                state,
                grpc,
                &current_path,
                record_id,
            ),
        )
    });
    match result {
        Ok(message) => {
            state.interaction.command_message = message;
            None
        }
        Err(error) => {
            state.interaction.command_message =
                format!("Failed to load picker selection: {}", error);
            None
        }
    }
}

fn selected_add_logic_table(picker: &crate::picker::PickerData) -> Option<String> {
    let entry = picker.selected_entry()?;
    let kind = entry
        .fields
        .iter()
        .find(|field| field.key == "kind")
        .map(|field| field.value.as_str())?;

    if kind != crate::pages::add_logic::state::ADD_LOGIC_PICKER_TABLE_KIND {
        return None;
    }

    entry
        .fields
        .iter()
        .find(|field| field.key == "table")
        .map(|field| field.value.clone())
}

pub fn toggle_add_logic_dependency_picker(
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    page: &mut AddLogicPageState,
) {
    if matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))
    ) {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        return;
    }

    let picker = page.build_dependency_picker();
    if picker.rows.entries().is_empty() {
        state.interaction.command_message = crate::tr!("picker-no-logic-refs");
        return;
    }

    if !page.is_script_editor_active() {
        page.enter_script_editor();
    }
    orchestrator.apply_client_focus_intent(crate::focus_manager::focus_set(
        page.script_editor_focus_target(),
    ));
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
}

pub fn toggle_form_picker(
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
    path: &str,
    search_scope: crate::picker::FormPickerSearchScope,
    default_order_by: Option<&str>,
) {
    if matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))
    ) {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        return;
    }

    let Some(form_state) = state.form_state_for_path_ref(path).cloned() else {
        state.interaction.command_message =
            format!("Failed to open picker: form '{}' is not loaded.", path);
        return;
    };

    match search_scope {
        crate::picker::FormPickerSearchScope::ProfileWide => {
            let scope = state.browsing_scope();
            let catalog = state
                .table_catalog
                .as_ref()
                .filter(|catalog| catalog.scope == scope)
                .cloned()
                .unwrap_or_else(|| crate::table_scope::TableCatalog {
                    scope: scope.clone(),
                    tables: Vec::new(),
                });
            let picker = crate::picker::object::build_admin_picker_for_catalog(
                state,
                &catalog,
                Some(&form_state.table_name),
                &form_state
                    .fields
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| !form_state.is_child_reference(*index))
                    .map(|(_, field)| field.data_key.clone())
                    .collect::<Vec<_>>(),
            );
            crate::picker::object::schedule_picker_catalog_refresh(state, grpc, scope);
            orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
        }
        crate::picker::FormPickerSearchScope::CurrentTable => {
            let mut picker = crate::pages::forms::picker::build_form_picker(
                path,
                &form_state,
                search_scope,
                default_order_by,
            );
            if form_state.is_search || form_state.active_filter.is_some() {
                let filters = if form_state.is_search {
                    crate::pages::forms::search::constraints(&form_state)
                } else {
                    let filter = form_state.active_filter.as_ref().unwrap();
                    crate::pages::forms::search::FilterConditions {
                        must: filter.constraints.clone(), linked: filter.linked.clone(), children: filter.children.clone(),
                    }
                };
                let summary = filters.summary();
                picker.title = Some(format!(
                    "{}:filter{}",
                    form_state.table_name,
                    if summary.is_empty() {
                        String::new()
                    } else {
                        format!(" · {summary}")
                    }
                ));
                if let Some(mode) = picker.form_mode_mut() {
                    if form_state.is_search && !filters.children.is_empty() {
                        mode.profile_name.clone_from(&form_state.child_reference_profile);
                    } else if let Some(filter) = &form_state.active_filter {
                        mode.profile_name = filter.profile_name(&form_state.profile_name).to_string();
                    }
                    mode.linked = filters.linked;
                    mode.children = filters.children;
                    mode.field_filters = filters.must
                        .into_iter()
                        .map(|filter| (filter.column, filter.query, filter.mode))
                        .collect();
                }
                if let Some(session) = &state.form_search {
                    picker.input_mut().set_text(session.picker_text.clone());
                    picker.refresh_filter();
                }
            }
            if let Some(filter) = &form_state.active_filter {
                picker.input_mut().set_text(filter.free_query.clone());
                picker.refresh_filter();
            }
            orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
            orchestrator.with_picker_mut(|picker| {
                crate::pages::forms::picker::schedule_active_form_picker_search(
                    state, grpc, picker,
                );
            });
        }
    }
}

pub fn toggle_print_picker(
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
    page: &PrintState,
) {
    if matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))
    ) {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        return;
    }

    let Some(context) = page.context.as_ref() else {
        state.interaction.command_message =
            "Open print from a form row before selecting print rows.".to_string();
        return;
    };
    let Some((_array_path, table_name)) = page.selected_array_path_and_table() else {
        state.interaction.command_message =
            "Select an array target like products[] before opening the picker.".to_string();
        return;
    };

    let current_columns = state
        .form_state_for_path_ref(&context.path)
        .map(|form| {
            form.fields
                .iter()
                .map(|field| field.data_key.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let picker_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            crate::pages::admin::admin::loader::build_object_picker_with_server_data(
                grpc,
                state,
                crate::table_scope::TableScope::from_path_component(&context.profile_name),
                Some(&table_name),
                current_columns,
            ),
        )
    });

    match picker_result {
        Ok(picker) => {
            orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
        }
        Err(error) => {
            state.interaction.command_message = format!("Failed to open picker: {}", error);
        }
    }
}

pub fn toggle_document_picker(
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
    page: &PrintPreviewState,
    current_category_only: bool,
) {
    if matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))
    ) {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        return;
    }

    let (schema_id, template_name) = if current_category_only {
        (page.data.schema_id, page.data.template_name.clone())
    } else {
        (None, None)
    };
    let response = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            grpc.get_documents(common::proto::kompress::document_data::GetDocumentsRequest {
                profile_name: page
                    .data
                    .source_records
                    .first()
                    .map(|source| source.profile_name.clone())
                    .or_else(|| state.selected_profile.clone())
                    .unwrap_or_default(),
                schema_id,
                limit: 200,
                template_name: template_name.clone(),
                source_profile_name: None,
                source_table_name: None,
                source_record_id: None,
            }),
        )
    });

    match response.and_then(|response| {
        crate::pages::print::logic::build_document_picker(
            response.documents,
            schema_id,
            template_name,
        )
    }) {
        Ok(picker) => {
            if picker.rows.entries().is_empty() {
                state.interaction.command_message = "No documents found.".to_string();
                return;
            }
            orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
        }
        Err(error) => {
            state.interaction.command_message =
                format!("Failed to open document picker: {}", error);
        }
    }
}
