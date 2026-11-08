use crate::modes::handlers::event::EventHandler;
use crate::navigation::{Page, Router};
use crate::pages::forms::ReferenceSuggestionResult;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crossterm::event as crossterm_event;
use tokio::sync::mpsc;
use tracing::error;
use tui_pages::canvas::DataProvider;

pub fn process_autocomplete_results(
    router: &Router,
    event_handler: &mut EventHandler,
    app_state: &mut AppState,
) -> bool {
    match event_handler.autocomplete_result_receiver.try_recv() {
        Ok(result) => {
            if let Page::Form(path) = &router.current {
                if path != &result.path {
                    return true;
                }

                if let Some(editor) = app_state.editor_for_path(path) {
                    if editor.current_field() != result.field_index {
                        return true;
                    }

                    let current_query = editor.data_provider().field_value(result.field_index);
                    if current_query != result.query {
                        return true;
                    }
                    if let Some((generation, version)) = &result.company_generation {
                        if !std::sync::Arc::ptr_eq(
                            generation,
                            &editor.data_provider().company_autocomplete.generation,
                        ) || generation.load(std::sync::atomic::Ordering::Relaxed) != *version
                        {
                            return true;
                        }
                    }

                    match result.result {
                        Ok(hits) => {
                            let suggestions = {
                                let form_state = editor.data_provider_mut();
                                form_state.autocomplete_suggestions = hits.into_iter()
                                    .filter(|hit| form_state.rate_hit_allowed(result.field_index, hit)).collect();
                                form_state.autocomplete_loading = false;
                                if let Some(companies) = result.companies {
                                    form_state.company_autocomplete.suggestions = companies;
                                    form_state.company_autocomplete.suggestion_field =
                                        Some(result.field_index);
                                    let suggestions = form_state
                                        .company_autocomplete
                                        .suggestion_items(result.field_index, &result.query);
                                    if suggestions.is_empty() {
                                        editor.dismiss_suggestions();
                                        app_state.interaction.command_message = "No company suggestions. Retry, or use gd on this field to create a manual company.".into();
                                    } else {
                                        editor.apply_suggestions(suggestions);
                                    }
                                    return true;
                                }
                                form_state.selected_suggestion_index =
                                    if form_state.autocomplete_suggestions.is_empty() {
                                        None
                                    } else {
                                        Some(0)
                                    };
                                form_state.suggestion_items_for_hits(
                                    &form_state.autocomplete_suggestions,
                                    &result.query,
                                )
                            };

                            if suggestions.is_empty() {
                                editor.dismiss_suggestions();
                            } else {
                                editor.apply_suggestions(suggestions);
                            }
                        }
                        Err(error) => {
                            editor.data_provider_mut().autocomplete_loading = false;
                            editor.dismiss_suggestions();
                            app_state.interaction.command_message =
                                format!("Reference suggestions failed: {}", error);
                        }
                    }
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Autocomplete result channel disconnected!");
            false
        }
    }
}

pub fn schedule_form_reference_suggestions(
    key_event: crossterm_event::KeyEvent,
    router: &Router,
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    sender: &mpsc::UnboundedSender<ReferenceSuggestionResult>,
) {
    let changes_query = match key_event.code {
        crossterm_event::KeyCode::Char(_) => !key_event
            .modifiers
            .contains(crossterm_event::KeyModifiers::CONTROL),
        crossterm_event::KeyCode::Backspace | crossterm_event::KeyCode::Delete => true,
        _ => false,
    };
    if !changes_query {
        if let Page::Form(path) = &router.current
            && let Some(editor) = app_state.editor_for_path(path)
            && editor.mode() == tui_pages::canvas::AppMode::Ins
            && crate::pages::forms::companies::is_company_field(editor.data_provider(), editor.current_field())
            && crate::pages::forms::companies::field_directory(editor.data_provider(), editor.current_field()).is_none()
        {
            app_state.interaction.command_message = "Choose the source first".into();
        }
        return;
    }

    let Page::Form(path) = &router.current else {
        return;
    };

    let Some(editor) = app_state.editor_for_path(path) else {
        return;
    };

    if editor.mode() != tui_pages::canvas::AppMode::Ins {
        return;
    }

    let field_index = editor.current_field();
    let (profile_name, table_name, query) = {
        let form_state = editor.data_provider_mut();
        let Some(field) = form_state.fields.get(field_index) else {
            return;
        };
        if !field.is_link {
            return;
        }
        let Some(target_table) = field.link_target_table.clone() else {
            return;
        };

        form_state.autocomplete_active = true;
        form_state.autocomplete_loading = true;
        form_state.selected_suggestion_index = None;

        (
            form_state.profile_name.clone(),
            target_table,
            form_state
                .values
                .get(field_index)
                .cloned()
                .unwrap_or_default(),
        )
    };

    let _ = editor.trigger_suggestions();

    if table_name == common::company_registry::DIRECTORY_TABLE {
        let Some(directory) = crate::pages::forms::companies::field_directory(editor.data_provider(), field_index) else {
            editor.data_provider_mut().autocomplete_loading = false;
            editor.dismiss_suggestions();
            app_state.interaction.command_message = "Choose the source first".into();
            return;
        };
        let company = &mut editor.data_provider_mut().company_autocomplete;
        let version = company.invalidate();
        company.unaccepted.insert(field_index);
        if query.trim().chars().count() < 2 {
            editor.data_provider_mut().autocomplete_loading = false;
            editor.dismiss_suggestions();
            return;
        }
        let generation = company.generation.clone();
        // Companies are saved in the directory of the profile that owns the table.
        let owner_profile = editor.data_provider().owner_profile.clone();
        let mut client = grpc_client.clone();
        let sender = sender.clone();
        let path = path.clone();
        let task = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            if generation.load(std::sync::atomic::Ordering::Relaxed) != version {
                return;
            }
            let response = crate::pages::forms::companies::lookup(
                &mut client,
                owner_profile,
                directory,
                query.clone(),
            )
            .await;
            let (result, companies) = match response {
                Ok(companies) => (Ok(Vec::new()), Some(companies)),
                Err(error) => (Err(error), None),
            };
            let _ = sender.send(ReferenceSuggestionResult {
                path,
                field_index,
                query,
                result,
                companies,
                company_generation: Some((generation, version)),
            });
        });
        editor.data_provider_mut().company_autocomplete.task =
            Some(std::sync::Arc::new(task.abort_handle()));
        return;
    }

    let constraints = editor.data_provider().rate_picker_constraints(field_index);
    let mut grpc_client = grpc_client.clone();
    let sender = sender.clone();
    let path = path.clone();
    tokio::spawn(async move {
        let result = grpc_client
            .search(
                profile_name,
                Some(table_name),
                query.clone(),
                constraints,
                Some(25),
                None,
                None,
            )
            .await
            .map(|response| response.hits)
            .map_err(|error| error.to_string());

        let _ = sender.send(ReferenceSuggestionResult {
            path,
            field_index,
            query,
            result,
            companies: None,
            company_generation: None,
        });
    });
}
