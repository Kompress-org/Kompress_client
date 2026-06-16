// src/executor/logic.rs

use crate::bottom_panel::handler;
use crate::bottom_panel::handler::CommandHandler;
use crate::buffer::{AppView, BufferState};
use crate::config::binds::Config;
use crate::config::storage::persist_selected_profile_for_auth;
use crate::dialog::DialogResult;
use crate::dialog::state::DialogData;
use crate::editor_instance::EditorInstanceId;
use crate::executor::action::AppAction;
use crate::executor::canvas_widgets::ActiveCanvasWidgets;
use crate::executor::global_handlers;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::executor::overlay_input;
use crate::focus_manager::{FocusIntent, FocusManagerExt, FocusTarget, Focusable};
use crate::interaction::action::KeybindDefaults;
use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, KeybindActionPane, ResolvedAction,
};
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::interaction::routing::handler::ActionResolution;
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::NavigationCoordinator;
use crate::navigation::NavigationEvent;
use crate::navigation::{Page, Router};
use crate::pages::add_logic::state::AddLogicPageState;
use crate::pages::add_validation::state::ADD_VALIDATION_LIBRARY_SECTION;
use crate::pages::add_validation_set::state::{
    ADD_VALIDATION_SET_SETS_SECTION, AddValidationSetLibraryEntryKind,
};
use crate::picker::ClientPickerExt;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::normalize_view_for_role;
use crate::tui::terminal::core::TerminalCore;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use tracing::debug;
use tui_pages::PaneSplit;
use tui_pages::canvas::CanvasAction;
use tui_pages::canvas::{BoundaryExit, CanvasDispatchOutcome, CanvasWidgetState};
use tui_pages::{CommandResolver, KeyChord};

enum AdminPickerSelection {
    Row((String, String, i64)),
    Table((String, String)),
}

/// Only routes to handlers, contains no business logic
pub struct ActionExecutor;

impl ActionExecutor {
    fn refresh_add_logic_picker_after_query_change(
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
                if !page.state.table_columns_by_table.contains_key(&table_name) {
                    let profile_name = page.state.profile_name.clone();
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
                            page.state
                                .set_table_columns_with_types(&table_name, columns_with_types);
                            page.sync_script_editor_context_from_state();
                        }
                        Err(error) => {
                            state.interaction.command_message =
                                format!("Failed to load columns for '{}': {}", table_name, error);
                            return;
                        }
                    }
                }

                let columns = page
                    .state
                    .table_columns_by_table
                    .get(&table_name)
                    .cloned()
                    .unwrap_or_default();
                let column_types = page
                    .state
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

    #[allow(clippy::too_many_arguments)]
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        grpc: &mut GrpcClient,
        router: &mut Router,
        buffer: &mut BufferState,
        terminal: &mut TerminalCore,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
    ) {
        // Command bar was not closed after a command was executed, but this is the fix
        let is_command_bar_focused = matches!(
            orchestrator.focus().current_target(),
            Some(FocusTarget::CommandBar)
        );
        if is_command_bar_focused {
            let should_close = match &resolution {
                // Resolved keybind from command bar (Save, Quit, etc.) - but NOT CommandLine actions
                ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb)) => {
                    !matches!(kb, KeybindAction::CommandLine(_))
                }
                ActionResolution::PageLogic {
                    action: ResolvedAction::Keybind(kb),
                    ..
                } => !matches!(kb, KeybindAction::CommandLine(_)),
                // Don't close for: Type (characters), Canvas, Wait, etc.
                _ => false,
            };

            if should_close {
                tracing::info!("Closing command bar after resolved command");
                CommandHandler::close(
                    orchestrator.focus().current_target().as_ref(),
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                );
            }
        }

        let event = match resolution {
            // Canvas / Editor actions
            ActionResolution::CanvasLogic { action } => {
                if let Some(intent) = Self::route_canvas(action, state, router, orchestrator, grpc)
                {
                    tracing::info!("Applying focus intent from canvas: {:?}", intent);
                    orchestrator.apply_focus_intent(intent);
                }
                None
            }

            // Page-level actions
            ActionResolution::PageLogic { action, .. } => {
                Self::route_page(action, state, orchestrator, router, grpc, buffer, config)
            }

            // Raw keystroke passthrough
            ActionResolution::Type(chord) => {
                let intent = Self::route_type(
                    chord,
                    state,
                    orchestrator,
                    router,
                    grpc,
                    command_resolver,
                    navigation_state,
                );
                if let Some(i) = intent {
                    orchestrator.apply_focus_intent(i);
                }
                None
            }

            // Global actions (may produce AppEvent)
            ActionResolution::GlobalLogic(action) => Self::route_global(
                action,
                state,
                orchestrator,
                router,
                terminal,
                grpc,
                command_resolver,
                navigation_state,
                config,
                buffer,
            ),

            // Hints or no-op
            ActionResolution::Wait(_) | ActionResolution::Unresolved => None,
        };

        // Single place where buffer is updated
        if let Some(e) = event {
            Self::apply_action(e, state, buffer, router, orchestrator);
        }

        // Lazily load the Export page's data preview once we are on it.
        Self::ensure_export_preview(router, grpc);
    }

    /// Loads the spreadsheet preview for the Export page the first time it is
    /// shown. Subsequent calls are no-ops because the preview is marked loaded.
    fn ensure_export_preview(router: &mut Router, grpc: &mut GrpcClient) {
        let Page::Export(page) = &mut router.current else {
            return;
        };
        if page.preview.loaded {
            return;
        }
        page.sync_from_editor();
        let result = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(
                crate::pages::import_export::export::logic::load_export_preview(
                    &page.state,
                    grpc,
                ),
            )
        });
        page.preview = match result {
            Ok(preview) => preview,
            Err(error) => crate::pages::import_export::export::data::ExportPreview {
                loaded: true,
                error: Some(format!("{:#}", error)),
                ..Default::default()
            },
        };
    }

    fn apply_action(
        action: AppAction,
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut InputOrchestrator<'_>,
    ) {
        let role = state.auth_state.role.as_ref();

        match action {
            AppAction::Navigate(view) => {
                Self::navigate_to_view(view, role, buffer, router, orchestrator);
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenAddTable { profile_name } => {
                Self::navigate_to_view(
                    AppView::AddTable { profile_name },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenAddValidation {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => {
                let target_view = Self::navigate_to_view(
                    AppView::AddValidation {
                        profile_name: profile_name.clone(),
                        table_id,
                        table_name: table_name.clone(),
                        target_column: target_column.clone(),
                    },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );

                if matches!(target_view, AppView::AddValidation { .. }) {
                    state.pending_validation_fetch =
                        Some((profile_name, table_name, target_column));
                }
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenAddValidationSet { profile_name } => {
                Self::navigate_to_view(
                    AppView::AddValidationSet { profile_name },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenAddValidationRule {
                profile_name,
                set_local,
                return_to_set,
            } => {
                Self::navigate_to_view(
                    AppView::AddValidationRule {
                        profile_name,
                        set_local,
                        return_to_set,
                    },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenAddValidationRuleForSet { draft } => {
                let profile_name = draft.profile_name.clone();
                state.pending_validation_set_draft = Some(draft);
                Self::navigate_to_view(
                    AppView::AddValidationRule {
                        profile_name,
                        set_local: true,
                        return_to_set: true,
                    },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenAddLogic {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => {
                let target_view = Self::navigate_to_view(
                    AppView::AddLogic {
                        profile_name: profile_name.clone(),
                        table_id,
                        table_name: table_name.clone(),
                        target_column,
                    },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );

                if matches!(target_view, AppView::AddLogic { .. }) {
                    state.pending_table_structure_fetch = Some((profile_name, table_name));
                }
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenImport {
                profile_name,
                table_name,
            } => {
                Self::navigate_to_view(
                    AppView::Import {
                        profile_name,
                        table_name,
                    },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenExport {
                profile_name,
                table_name,
            } => {
                Self::navigate_to_view(
                    AppView::Export {
                        profile_name,
                        table_name,
                    },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::CloseCurrentBuffer => {
                Self::navigate_buffer(
                    NavigationEvent::CloseBuffer,
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::NextBuffer => {
                Self::navigate_buffer(
                    NavigationEvent::NextBuffer,
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::PreviousBuffer => {
                Self::navigate_buffer(
                    NavigationEvent::PreviousBuffer,
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::SplitVertical => {
                Self::split_pane(PaneSplit::Vertical, state, buffer, router, orchestrator);
            }
            AppAction::SplitHorizontal => {
                Self::split_pane(PaneSplit::Horizontal, state, buffer, router, orchestrator);
            }
            AppAction::ClosePane => {
                if buffer.close_active_pane() {
                    Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
                } else {
                    state.interaction.command_message = "Cannot close the only pane".to_string();
                }
            }
            AppAction::FocusNextPane => {
                if buffer.focus_next_pane() {
                    Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
                }
            }
            AppAction::FocusPrevPane => {
                if buffer.focus_previous_pane() {
                    Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
                }
            }
            _ => {}
        }
    }

    fn navigate_to_view(
        view: AppView,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut InputOrchestrator<'_>,
    ) -> AppView {
        let target_view = normalize_view_for_role(&view, role);
        let (_, focus_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(target_view.clone()),
            router,
            buffer,
        );
        buffer.sanitize_for_role(role);
        if let Some(intent) = focus_intent {
            orchestrator.apply_focus_intent(intent);
        }
        target_view
    }

    fn navigate_buffer(
        event: NavigationEvent,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut InputOrchestrator<'_>,
    ) {
        buffer.sanitize_for_role(role);
        let (_, focus_intent) = NavigationCoordinator::navigate(event, router, buffer);
        if let Some(intent) = focus_intent {
            orchestrator.apply_focus_intent(intent);
        }
    }

    fn split_pane(
        split: PaneSplit,
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut InputOrchestrator<'_>,
    ) {
        if !matches!(router.current, Page::Form(_)) {
            state.interaction.command_message =
                "Splits are currently available for form buffers only".to_string();
            return;
        }

        if buffer.split_active_pane(split) {
            if let Some(active_instance) = buffer.active_editor_instance().cloned() {
                let source_instance =
                    state
                        .active_editor_instance
                        .clone()
                        .unwrap_or_else(|| match &router.current {
                            Page::Form(path) => EditorInstanceId::canonical(path.clone()),
                            _ => active_instance.clone(),
                        });
                if !state.clone_form_editor_instance(&source_instance, &active_instance) {
                    state.interaction.command_message =
                        "Failed to create independent editor for split pane".to_string();
                }
            }
            Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
        }
    }

    fn sync_router_to_active_buffer(
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut InputOrchestrator<'_>,
    ) {
        Self::sync_active_editor_instance(state, buffer);
        let view = buffer.get_active_view().cloned().unwrap_or(AppView::Intro);
        let (_, focus_intent) =
            NavigationCoordinator::navigate(NavigationEvent::NavigateTo(view), router, buffer);
        if let Some(intent) = focus_intent {
            orchestrator.apply_focus_intent(intent);
        }
        Self::sync_active_editor_instance(state, buffer);
    }

    fn sync_active_editor_instance(state: &mut AppState, buffer: &BufferState) {
        state.set_active_editor_instance(buffer.active_editor_instance().cloned());
    }

    fn route_canvas(
        action: ResolvedAction,
        state: &mut AppState,
        router: &mut Router,
        orchestrator: &InputOrchestrator<'_>,
        grpc: &mut GrpcClient,
    ) -> Option<FocusIntent> {
        let ResolvedAction::Canvas(canvas_act) = action else {
            debug!("Unexpected action in CanvasLogic: {:?}", action);
            return None;
        };

        fn focus_intent_from_canvas_dispatch(
            outcome: CanvasDispatchOutcome,
        ) -> Option<FocusIntent> {
            match outcome {
                CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasForward) => {
                    tracing::info!("Canvas boundary hit: bottom (Next)");
                    Some(FocusIntent::ExitCanvasForward)
                }
                CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasBackward) => {
                    tracing::info!("Canvas boundary hit: top (Prev)");
                    Some(FocusIntent::ExitCanvasBackward)
                }
                CanvasDispatchOutcome::Applied(_) | CanvasDispatchOutcome::Focus(_) => None,
            }
        }

        let current_focus = orchestrator.focus().current_target();

        let form_path = match &router.current {
            Page::Form(path) => Some(path.clone()),
            _ => None,
        };
        let add_logic_form = matches!(
            &router.current,
            Page::AddLogic(page) if !page.is_script_editor_focus(current_focus.as_ref())
        );

        let outcome = {
            let mut widgets = ActiveCanvasWidgets::new(state, router, current_focus);
            let Some(editor) = widgets.canvas_form_editor(0) else {
                return None;
            };
            editor.dispatch_canvas_action(canvas_act.clone())
        };

        if let Some(path) = form_path {
            crate::pages::forms::logic::handle_canvas_side_effects(state, grpc, &path, &canvas_act);
        }

        if add_logic_form {
            return match outcome {
                CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasForward) => {
                    if let Page::AddLogic(page) = &mut router.current {
                        Some(page.handle_editor_boundary(BoundaryExit::Bottom))
                    } else {
                        Some(FocusIntent::ExitCanvasForward)
                    }
                }
                CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasBackward) => {
                    if let Page::AddLogic(page) = &mut router.current {
                        Some(page.handle_editor_boundary(BoundaryExit::Top))
                    } else {
                        Some(FocusIntent::ExitCanvasBackward)
                    }
                }
                outcome => focus_intent_from_canvas_dispatch(outcome),
            };
        }

        focus_intent_from_canvas_dispatch(outcome)
    }

    fn route_page(
        action: ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        router: &mut Router,
        grpc: &mut GrpcClient,
        _buffer: &mut BufferState,
        config: &Config,
    ) -> Option<AppAction> {
        let focus = orchestrator.focus().current_target();

        // Check if this is a button activation (Select on a focused button)
        if Self::is_button_select(&action, &focus) {
            let button_name = match focus {
                Some(FocusTarget::Button(name)) => name,
                _ => return None,
            };

            let result = match &mut router.current {
                Page::Intro(page) => page.handle_button(button_name),
                Page::Login(page) => page.handle_button(button_name),
                Page::Register(page) => page.handle_button(button_name),
                Page::AddValidation(page) => page.handle_button(button_name),
                Page::AddValidationSet(page) => page.handle_button(button_name),
                Page::AddValidationRule(page) => page.handle_button(button_name),
                Page::AddValidationRulePicker(page) => page.handle_button(button_name),
                Page::AddLogic(page) => page.handle_button(button_name),
                Page::AddTable(page) => page.handle_button(button_name),
                Page::Import(page) => page.handle_button(button_name),
                Page::Export(page) => page.handle_button(button_name),
                Page::Admin(page) => page.handle_button(button_name),
                Page::NonAdmin(page) => page.handle_button(button_name),
                Page::Form(_path) => Ok(PageActionResult::none()),
            };

            return match result {
                Ok(page_result) => {
                    if let Some(intent) = page_result.focus_intent {
                        orchestrator.apply_focus_intent(intent);
                    }

                    match page_result.app_action {
                        Some(app_action) => match app_action {
                            // Navigate-related actions
                            AppAction::Navigate(_)
                            | AppAction::OpenAddValidation { .. }
                            | AppAction::OpenAddValidationSet { .. }
                            | AppAction::OpenAddValidationRule { .. }
                            | AppAction::OpenAddValidationRuleForSet { .. }
                            | AppAction::OpenAddTable { .. }
                            | AppAction::OpenAddLogic { .. }
                            | AppAction::OpenImport { .. }
                            | AppAction::OpenExport { .. }
                            | AppAction::NextBuffer
                            | AppAction::PreviousBuffer
                            | AppAction::CloseCurrentBuffer => Some(app_action),

                            // All others trigger side effects directly
                            _ => {
                                return Self::handle_app_action(
                                    app_action,
                                    state,
                                    orchestrator,
                                    grpc,
                                    router,
                                    config,
                                );
                            }
                        },
                        None => {
                            if !orchestrator.focus().has_overlay() {
                                Self::apply_navigation_fallback(&action, orchestrator);
                            }
                            None
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Button error: {}", e);
                    None
                }
            };
        }

        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggle
            ))
        ) {
            if let Page::AddLogic(page) = &mut router.current {
                Self::toggle_add_logic_dependency_picker(state, orchestrator, page);
                return None;
            }

            if let Page::Form(path) = &router.current {
                Self::toggle_form_picker(
                    state,
                    orchestrator,
                    grpc,
                    path,
                    crate::picker::FormPickerSearchScope::ProfileWide,
                );
                return None;
            }
        }

        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggleCurrent
            ))
        ) {
            if let Page::AddLogic(page) = &mut router.current {
                Self::toggle_add_logic_dependency_picker(state, orchestrator, page);
                return None;
            }

            if let Page::Form(path) = &router.current {
                Self::toggle_form_picker(
                    state,
                    orchestrator,
                    grpc,
                    path,
                    crate::picker::FormPickerSearchScope::CurrentTable,
                );
                return None;
            }
        }

        // Normal keybind handling
        let result = match &mut router.current {
            Page::Login(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::Register(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::AddValidation(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::AddValidationSet(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::AddValidationRule(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::AddValidationRulePicker(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::AddLogic(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::AddTable(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::Import(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::Export(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::Admin(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::NonAdmin(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::Form(path) => {
                if matches!(
                    action,
                    ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select))
                ) {
                    let applied_suggestion = state.editor_for_path(path).is_some_and(|editor| {
                        if editor.is_suggestions_active() {
                            let _ = editor.apply_suggestion();
                            true
                        } else {
                            false
                        }
                    });

                    if applied_suggestion {
                        crate::pages::forms::logic::handle_canvas_side_effects(
                            state,
                            grpc,
                            path,
                            &CanvasAction::SelectSuggestion,
                        );
                        Ok(PageActionResult::none())
                    } else {
                        Ok(crate::pages::forms::logic::handle_form_action(
                            &action, path,
                        ))
                    }
                } else {
                    Ok(crate::pages::forms::logic::handle_form_action(
                        &action, path,
                    ))
                }
            }
            _ => Ok(PageActionResult::none()),
        };

        match result {
            Ok(page_result) => {
                if let Some(intent) = page_result.focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }

                match page_result.app_action {
                    Some(app_action) => match app_action {
                        AppAction::Navigate(_)
                        | AppAction::OpenAddValidation { .. }
                        | AppAction::OpenAddValidationSet { .. }
                        | AppAction::OpenAddValidationRule { .. }
                        | AppAction::OpenAddValidationRuleForSet { .. }
                        | AppAction::OpenAddTable { .. }
                        | AppAction::OpenAddLogic { .. }
                        | AppAction::OpenImport { .. }
                        | AppAction::OpenExport { .. }
                        | AppAction::NextBuffer
                        | AppAction::PreviousBuffer
                        | AppAction::CloseCurrentBuffer => Some(app_action),
                        _ => Self::handle_app_action(
                            app_action,
                            state,
                            orchestrator,
                            grpc,
                            router,
                            config,
                        ),
                    },
                    None => {
                        if !orchestrator.focus().has_overlay() {
                            Self::apply_navigation_fallback(&action, orchestrator);
                        }
                        None
                    }
                }
            }
            Err(e) => {
                tracing::error!("Page action error: {}", e);
                None
            }
        }
    }

    fn is_button_select(action: &ResolvedAction, focus: &Option<FocusTarget>) -> bool {
        matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select))
        ) && matches!(focus, Some(FocusTarget::Button(_)))
    }

    fn show_keybindings_picker(
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        config: &Config,
    ) {
        match crate::command_palette::keybindings::build_picker(config) {
            Ok(picker) => orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker)),
            Err(error) => {
                state.interaction.command_message =
                    format!("Failed to open keybindings picker: {}", error);
            }
        }
    }

    fn route_type(
        chord: KeyChord,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        router: &mut Router,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) -> Option<FocusIntent> {
        let current_focus = orchestrator.focus().current_target();
        let ev = KeyEvent {
            code: chord.code,
            modifiers: chord.modifiers,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::empty(),
        };

        if matches!(current_focus, Some(FocusTarget::Picker)) {
            orchestrator.focus_manager.with_picker_mut(|picker| {
                let outcome = picker.input_mut().input(ev);
                if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                    picker.refresh_filter();
                    Self::refresh_add_logic_picker_after_query_change(state, grpc, router, picker);
                    crate::pages::forms::picker::schedule_active_form_picker_search(
                        state, grpc, picker,
                    );
                    crate::pages::admin::admin::picker::schedule_admin_object_picker_row_search(
                        state, grpc, picker,
                    );
                }
            });
            return None;
        }

        if matches!(current_focus, Some(FocusTarget::CommandBar)) {
            let before = state.interaction.command_input.text().to_string();
            let _ = state.interaction.command_input.input_mut().input(ev);
            if before != state.interaction.command_input.text() {
                command_resolver.touch();
            }
            return None;
        }

        if matches!(current_focus, Some(FocusTarget::FindFilePalette)) {
            let outcome = navigation_state.handle_input_key(ev);
            if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                state.interaction.command_message.clear();
            }
            return None;
        }

        // Check if overlay input should handle the character
        if let Some(ref target) = current_focus {
            if overlay_input::is_input_overlay(target) {
                if let KeyCode::Char(c) = chord.code {
                    let result = overlay_input::route_char(
                        target,
                        c,
                        state,
                        command_resolver,
                        navigation_state,
                    );
                    if matches!(result, overlay_input::OverlayInputResult::Consumed) {
                        return None;
                    }
                }
            }
        }

        if matches!(
            current_focus,
            Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_))
        ) {
            return None;
        }

        None
    }

    #[allow(clippy::too_many_arguments)]
    fn route_global(
        action: ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        buffer: &mut BufferState,
    ) -> Option<AppAction> {
        match action {
            ResolvedAction::Keybind(kb) => match kb {
                // App-level
                KeybindAction::ForceQuit => {
                    global_handlers::force_quit(state, terminal);
                    None
                }
                KeybindAction::ToggleSidebar => {
                    global_handlers::toggle_sidebar(state);
                    None
                }

                // Form-level
                KeybindAction::Save => {
                    global_handlers::save_form(state, grpc, router);
                    None
                }
                KeybindAction::Revert => {
                    global_handlers::revert_form(state, grpc, router);
                    None
                }
                KeybindAction::SaveAndQuit => {
                    if let Page::Form(path) = &router.current {
                        let _ = tokio::task::block_in_place(|| {
                            tokio::runtime::Handle::current()
                                .block_on(crate::pages::forms::event::save_form(state, path, grpc))
                        });
                    }
                    global_handlers::force_quit(state, terminal);
                    None
                }

                // Command line actions that may produce events
                KeybindAction::CommandLine(cmd) => {
                    let current = orchestrator.focus().current_target();
                    let target = current.as_ref();

                    match cmd {
                        KeybindActionCommand::EnterCommandMode => {
                            crate::bottom_panel::handler::CommandHandler::open(
                                state,
                                orchestrator,
                                command_resolver,
                            );
                            None
                        }
                        KeybindActionCommand::ExitCommandMode => {
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                command_resolver,
                                navigation_state,
                            );
                            None
                        }
                        KeybindActionCommand::CommandBackspace => {
                            if matches!(target, Some(FocusTarget::Picker)) {
                                orchestrator.focus_manager.with_picker_mut(|picker| {
                                    let outcome = picker.input_mut().input(KeyEvent {
                                        code: KeyCode::Backspace,
                                        modifiers: crossterm::event::KeyModifiers::empty(),
                                        kind: KeyEventKind::Press,
                                        state: crossterm::event::KeyEventState::empty(),
                                    });
                                    if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                                        picker.refresh_filter();
                                        crate::pages::forms::picker::schedule_active_form_picker_search(
                                            state, grpc, picker,
                                        );
                                        crate::pages::admin::admin::picker::schedule_admin_object_picker_row_search(
                                            state, grpc, picker,
                                        );
                                    }
                                });
                                return None;
                            }

                            CommandHandler::backspace(
                                target,
                                state,
                                command_resolver,
                                navigation_state,
                            );
                            None
                        }
                        KeybindActionCommand::CommandAutocomplete => {
                            if matches!(target, Some(FocusTarget::Picker)) {
                                orchestrator.focus_manager.with_picker_mut(|picker| {
                                    let _ = picker.autocomplete_selected();
                                    Self::refresh_add_logic_picker_after_query_change(
                                        state, grpc, router, picker,
                                    );
                                    crate::pages::forms::picker::schedule_active_form_picker_search(
                                        state, grpc, picker,
                                    );
                                    crate::pages::admin::admin::picker::schedule_admin_object_picker_row_search(
                                        state, grpc, picker,
                                    );
                                });
                                return None;
                            }

                            if matches!(target, Some(FocusTarget::FindFilePalette)) {
                                navigation_state.autocomplete_selected();
                                state.interaction.command_message.clear();
                            }
                            None
                        }
                        KeybindActionCommand::CommandExecute => CommandHandler::command_execute(
                            target,
                            state,
                            orchestrator,
                            command_resolver,
                            navigation_state,
                            grpc,
                            config,
                        ),
                        KeybindActionCommand::CommandIncomplete => {
                            CommandHandler::show_incomplete(state);
                            None
                        }
                        KeybindActionCommand::CommandUnknown => {
                            CommandHandler::show_unknown(state);
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                command_resolver,
                                navigation_state,
                            );
                            None
                        }
                        KeybindActionCommand::FindFilePaletteToggle => {
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                command_resolver,
                                navigation_state,
                            );
                            CommandHandler::open_find_file(state, orchestrator, navigation_state);
                            None
                        }
                        KeybindActionCommand::PickerToggle => None,
                        KeybindActionCommand::KeybindingsPicker => {
                            Self::show_keybindings_picker(state, orchestrator, config);
                            None
                        }
                        _ => None,
                    }
                }

                // Buffer actions
                KeybindAction::Buffer(buf) => match buf {
                    KeybindActionBuffer::NextBuffer => {
                        debug!("Buffer: next");
                        Some(AppAction::NextBuffer)
                    }
                    KeybindActionBuffer::PreviousBuffer => {
                        debug!("Buffer: previous");
                        Some(AppAction::PreviousBuffer)
                    }
                    KeybindActionBuffer::CloseBuffer => {
                        debug!("Buffer: close");
                        Some(AppAction::CloseCurrentBuffer)
                    }
                },

                KeybindAction::Pane(pane) => match pane {
                    KeybindActionPane::SplitVertical => Some(AppAction::SplitVertical),
                    KeybindActionPane::SplitHorizontal => Some(AppAction::SplitHorizontal),
                    KeybindActionPane::ClosePane => Some(AppAction::ClosePane),
                    KeybindActionPane::FocusNextPane => Some(AppAction::FocusNextPane),
                    KeybindActionPane::FocusPrevPane => Some(AppAction::FocusPrevPane),
                },

                // Navigation in general mode
                KeybindAction::Navigation(nav) => {
                    use crate::interaction::action::KeybindDefaults;

                    // Optional overlay delegation before global handling
                    if let Some(event) = handler::handle_command_bar_nav(
                        &nav,
                        state,
                        orchestrator,
                        command_resolver,
                        navigation_state,
                    ) {
                        return event;
                    }
                    if let Some(event) = handler::handle_find_file_nav(
                        &nav,
                        state,
                        orchestrator,
                        command_resolver,
                        navigation_state,
                        grpc,
                        config,
                    ) {
                        return event;
                    }
                    if let Some(action) =
                        crate::pages::intro::handle_intro_nav(&nav, orchestrator, router)
                    {
                        return action;
                    }

                    // Default navigation fallback
                    match nav {
                        KeybindDefaults::Up | KeybindDefaults::Right | KeybindDefaults::Prev => {
                            orchestrator.apply_focus_intent(FocusIntent::Prev);
                            None
                        }
                        KeybindDefaults::Down | KeybindDefaults::Left | KeybindDefaults::Next => {
                            orchestrator.apply_focus_intent(FocusIntent::Next);
                            None
                        }
                        KeybindDefaults::Select => {
                            let current_focus = orchestrator.focus().current_target();

                            if matches!(current_focus, Some(FocusTarget::Picker)) {
                                let completed_suggestion = orchestrator
                                    .focus_manager
                                    .with_picker_mut(|picker| {
                                        if picker.input_ref().is_suggestions_active() {
                                            let _ = picker.autocomplete_selected();
                                            Self::refresh_add_logic_picker_after_query_change(
                                                state, grpc, router, picker,
                                            );
                                            crate::pages::forms::picker::schedule_active_form_picker_search(
                                                state, grpc, picker,
                                            );
                                            return true;
                                        }
                                        false
                                    })
                                    .unwrap_or(false);

                                if completed_suggestion {
                                    return None;
                                }

                                if let Some(selected_action) = orchestrator
                                    .focus_manager
                                    .with_picker(
                                        crate::command_palette::keybindings::selected_action,
                                    )
                                    .flatten()
                                {
                                    orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                                    return Self::route_global(
                                        selected_action,
                                        state,
                                        orchestrator,
                                        router,
                                        terminal,
                                        grpc,
                                        command_resolver,
                                        navigation_state,
                                        config,
                                        buffer,
                                    );
                                }

                                if matches!(router.current, Page::AddValidation(_)) {
                                    return Self::handle_app_action(
                                        AppAction::SelectAddValidationLibrarySearchResult,
                                        state,
                                        orchestrator,
                                        grpc,
                                        router,
                                        config,
                                    );
                                }
                                if matches!(router.current, Page::AddValidationSet(_)) {
                                    return Self::handle_app_action(
                                        AppAction::SelectAddValidationSetLibrarySearchResult,
                                        state,
                                        orchestrator,
                                        grpc,
                                        router,
                                        config,
                                    );
                                }
                                let selection_action =
                                    Self::select_picker_entry(state, orchestrator, grpc, router);
                                return selection_action;
                            }

                            if let Some(FocusTarget::DialogButton(index)) = current_focus {
                                if let Some(dialog_data) = orchestrator.focus().get_dialog_data() {
                                    if !dialog_data.buttons.is_empty() {
                                        let purpose = orchestrator.focus().get_dialog_purpose();
                                        orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                                        return Self::handle_dialog_result(
                                            DialogResult::Selected { purpose, index },
                                            state,
                                            buffer,
                                            router,
                                            Some(orchestrator),
                                        );
                                    }
                                }
                            }

                            None
                        }
                        KeybindDefaults::Escape => {
                            if matches!(router.current, Page::NonAdmin(_)) {
                                return Some(AppAction::CloseCurrentBuffer);
                            }

                            if orchestrator.focus().is_inside_section() {
                                orchestrator.apply_focus_intent(FocusIntent::LeaveSection);
                            }
                            orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                            None
                        }
                    }
                }
                _ => {
                    debug!("Unhandled keybind: {:?}", kb);
                    None
                }
            },

            ResolvedAction::Focus(intent) => {
                orchestrator.apply_focus_intent(intent);
                None
            }

            ResolvedAction::Canvas(ca) => {
                let current_focus = orchestrator.focus().current_target();
                if matches!(current_focus, Some(FocusTarget::FindFilePalette)) {
                    match ca {
                        CanvasAction::MoveDown | CanvasAction::NextField => {
                            navigation_state.select_next();
                            state.interaction.command_message.clear();
                        }
                        CanvasAction::MoveUp | CanvasAction::PrevField => {
                            navigation_state.select_previous();
                            state.interaction.command_message.clear();
                        }
                        _ => {}
                    }
                }
                None
            }
        }
    }

    fn apply_navigation_fallback(
        action: &ResolvedAction,
        orchestrator: &mut InputOrchestrator<'_>,
    ) {
        if orchestrator.focus().has_overlay() {
            tracing::info!(target: "ui_focus", "Fallback BLOCKED, overlay is active");
            return;
        }
        if let ResolvedAction::Canvas(ca) = action {
            tracing::info!(target: "ui_focus", "Fallback APPLYING: {:?}", ca);
            match ca {
                CanvasAction::MoveDown | CanvasAction::NextField | CanvasAction::MoveRight => {
                    orchestrator.apply_focus_intent(FocusIntent::Next);
                }
                CanvasAction::MoveUp | CanvasAction::PrevField | CanvasAction::MoveLeft => {
                    orchestrator.apply_focus_intent(FocusIntent::Prev);
                }
                _ => {}
            }
        }
    }

    fn select_picker_entry(
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        grpc: &mut GrpcClient,
        router: &mut Router,
    ) -> Option<AppAction> {
        let add_logic_reference = orchestrator
            .focus_manager
            .with_picker(AddLogicPageState::selected_dependency_reference)
            .flatten();

        let add_logic_table = orchestrator
            .focus_manager
            .with_picker(Self::selected_add_logic_table)
            .flatten();

        if let Some(table_name) = add_logic_table {
            let columns = if let Page::AddLogic(page) = &mut router.current {
                if let Some(columns) = page.state.table_columns_by_table.get(&table_name).cloned() {
                    let column_types = page
                        .state
                        .table_column_types_by_table
                        .get(&table_name)
                        .cloned()
                        .unwrap_or_default();
                    Some((columns, column_types))
                } else {
                    let profile_name = page.state.profile_name.clone();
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
                            page.state
                                .set_table_columns_with_types(&table_name, columns_with_types);
                            let columns = page
                                .state
                                .table_columns_by_table
                                .get(&table_name)
                                .cloned()
                                .unwrap_or_default();
                            let column_types = page
                                .state
                                .table_column_types_by_table
                                .get(&table_name)
                                .cloned()
                                .unwrap_or_default();
                            page.sync_script_editor_context_from_state();
                            Some((columns, column_types))
                        }
                        Err(error) => {
                            state.interaction.command_message =
                                format!("Failed to load columns for '{}': {}", table_name, error);
                            None
                        }
                    }
                }
            } else {
                None
            };

            orchestrator.focus_manager.with_picker_mut(|picker| {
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
                orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                page.insert_script_reference(&reference);
                orchestrator
                    .apply_focus_intent(FocusIntent::Set(page.script_editor_focus_target()));
                state.interaction.command_message =
                    format!("Inserted logic reference {}", reference);
                return None;
            }
        }

        let form_picker = orchestrator.focus_manager.with_picker(|picker| {
            if let Some(form_picker) = picker.form_mode_ref() {
                return Some(Ok(form_picker.clone()));
            }

            if let Some(target) = crate::pages::admin::admin::picker::selected_row_target(picker) {
                return Some(Err(AdminPickerSelection::Row(target)));
            }

            if let Some(target) = crate::pages::admin::admin::picker::selected_table_target(picker)
            {
                return Some(Err(AdminPickerSelection::Table(target)));
            }

            None
        })??;

        let form_picker = match form_picker {
            Ok(form_picker) => form_picker,
            Err(AdminPickerSelection::Row((profile_name, table_name, record_id))) => {
                let target_path = format!("{}/{}", profile_name, table_name);
                orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                crate::pages::forms::picker::set_pending_selection(
                    state,
                    target_path.clone(),
                    record_id,
                );
                return Some(AppAction::Navigate(crate::buffer::AppView::Form(
                    target_path,
                )));
            }
            Err(AdminPickerSelection::Table((profile_name, table_name))) => {
                orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                return Some(AppAction::Navigate(crate::buffer::AppView::Form(format!(
                    "{}/{}",
                    profile_name, table_name
                ))));
            }
        };
        let current_path = form_picker.path.clone();
        let profile_name = form_picker.profile_name.clone();
        if let Some(target) = orchestrator
            .focus_manager
            .with_picker(crate::pages::forms::picker::selected_target_option)
            .flatten()
        {
            orchestrator.focus_manager.with_picker_mut(|picker| {
                picker.input_mut().set_text(format!("%target {} ", target));
                picker.refresh_filter();
                crate::pages::forms::picker::schedule_active_form_picker_search(
                    state, grpc, picker,
                );
            });
            return None;
        }

        if let Some((target, column)) = orchestrator
            .focus_manager
            .with_picker(crate::pages::forms::picker::selected_target_column_option)
            .flatten()
        {
            orchestrator.focus_manager.with_picker_mut(|picker| {
                picker
                    .input_mut()
                    .set_text(format!("%target {} %column {} ", target, column));
                picker.refresh_filter();
                crate::pages::forms::picker::schedule_active_form_picker_search(
                    state, grpc, picker,
                );
            });
            return None;
        }

        if let Some((target_column, record_id, display_label)) = orchestrator
            .focus_manager
            .with_picker(crate::pages::forms::picker::selected_target_row)
            .flatten()
        {
            orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);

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
                    form_state
                        .link_display_map
                        .insert(field_index, display_label.clone());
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

        let (table_name, record_id) = orchestrator
            .focus_manager
            .with_picker(crate::pages::forms::picker::selected_hit_target)
            .flatten()?;
        let target_path = format!("{}/{}", profile_name, table_name);

        orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);

        if target_path != current_path {
            crate::pages::forms::picker::set_pending_selection(
                state,
                target_path.clone(),
                record_id,
            );
            return Some(AppAction::Navigate(crate::buffer::AppView::Form(
                target_path,
            )));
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

    fn toggle_add_logic_dependency_picker(
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        page: &mut AddLogicPageState,
    ) {
        if matches!(
            orchestrator.focus().current_target(),
            Some(FocusTarget::Picker)
        ) {
            orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
            return;
        }

        let picker = page.build_dependency_picker();
        if picker.source_entries.is_empty() {
            state.interaction.command_message =
                "No logic references are loaded for this table yet.".to_string();
            return;
        }

        if !page.is_script_editor_active() {
            page.enter_script_editor();
        }
        orchestrator.apply_focus_intent(FocusIntent::Set(page.script_editor_focus_target()));
        orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker));
    }

    fn toggle_form_picker(
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        grpc: &mut GrpcClient,
        path: &str,
        search_scope: crate::picker::FormPickerSearchScope,
    ) {
        if matches!(
            orchestrator.focus().current_target(),
            Some(FocusTarget::Picker)
        ) {
            orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
            return;
        }

        let Some(form_state) = state.form_state_for_path_ref(path).cloned() else {
            state.interaction.command_message =
                format!("Failed to open picker: form '{}' is not loaded.", path);
            return;
        };

        match search_scope {
            crate::picker::FormPickerSearchScope::ProfileWide => {
                let picker_result = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::pages::admin::admin::loader::build_profile_object_picker_with_server_data(
                            grpc,
                            state,
                            &form_state.profile_name,
                            Some(&form_state.table_name),
                            form_state
                                .fields
                                .iter()
                                .map(|field| field.data_key.clone())
                                .collect(),
                        ),
                    )
                });

                match picker_result {
                    Ok(picker) => orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker)),
                    Err(error) => {
                        state.interaction.command_message =
                            format!("Failed to open picker: {}", error);
                    }
                }
            }
            crate::picker::FormPickerSearchScope::CurrentTable => {
                let picker =
                    crate::pages::forms::picker::build_form_picker(path, &form_state, search_scope);
                orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker));
                orchestrator.focus_manager.with_picker_mut(|picker| {
                    crate::pages::forms::picker::schedule_active_form_picker_search(
                        state, grpc, picker,
                    );
                });
            }
        }
    }

    fn handle_app_action(
        action: AppAction,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator<'_>,
        grpc: &mut GrpcClient,
        router: &mut Router,
        config: &Config,
    ) -> Option<AppAction> {
        match action {
            AppAction::FormSave { path: _ }
            | AppAction::FormRevert { path: _ }
            | AppAction::FormChangePosition { path: _, delta: _ }
            | AppAction::FormFetchData { path: _ } => {
                crate::pages::forms::logic::handle_side_effect(state, grpc, action);
                None
            }
            AppAction::TriggerLogin { username, password } => {
                crate::pages::login::logic::handle_login_side_effect(
                    username,
                    password,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerRegister {
                username,
                email,
                password,
                password_confirmation,
                role,
            } => {
                crate::pages::register::logic::handle_register_side_effect(
                    username,
                    email,
                    password,
                    password_confirmation,
                    role,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::ContinueSelectedProfile => {
                Some(crate::pages::intro::handle_continue_selected_profile(
                    state,
                    grpc,
                    config,
                    orchestrator,
                ))
            }
            AppAction::SetSelectedProfile { profile_name } => {
                state.selected_profile = profile_name.clone();
                if let Err(e) = persist_selected_profile_for_auth(&state.auth_state, profile_name) {
                    tracing::error!("Failed to persist selected profile: {}", e);
                }
                None
            }
            AppAction::OpenAdminPicker => {
                let Page::Admin(admin_state) = &mut router.current else {
                    return None;
                };

                let picker_result = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::pages::admin::admin::loader::build_admin_picker_with_server_data(
                            grpc,
                            state,
                            admin_state,
                        ),
                    )
                });

                match picker_result {
                    Ok(picker) => orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker)),
                    Err(error) => {
                        tracing::error!("Failed to prepare admin picker data: {}", error);
                        state.interaction.command_message =
                            format!("Failed to prepare picker data: {}", error);
                    }
                }

                None
            }
            AppAction::OpenAddValidation { .. }
            | AppAction::OpenAddValidationSet { .. }
            | AppAction::OpenAddValidationRule { .. }
            | AppAction::OpenAddValidationRuleForSet { .. }
            | AppAction::OpenAddTable { .. }
            | AppAction::OpenAddLogic { .. }
            | AppAction::OpenImport { .. }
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
            AppAction::PreviewCsvImport => {
                let Page::Import(page) = &mut router.current else {
                    return None;
                };
                page.sync_from_editor();
                let result = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::pages::import_export::import::logic::preview_csv(
                            &mut page.state,
                            grpc,
                        ),
                    )
                });
                match result {
                    Ok(message) => state.interaction.command_message = message,
                    Err(error) => {
                        page.state.status_message = format!("Preview failed: {}", error);
                        state.interaction.command_message = page.state.status_message.clone();
                    }
                }
                page.sync_editor_from_state();
                None
            }
            AppAction::RunCsvImport => {
                let Page::Import(page) = &mut router.current else {
                    return None;
                };
                page.sync_from_editor();
                let result = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::pages::import_export::import::logic::import_csv(
                            &mut page.state,
                            grpc,
                        ),
                    )
                });
                match result {
                    Ok(message) => state.interaction.command_message = message,
                    Err(error) => {
                        page.state.status_message = format!("Import failed: {}", error);
                        state.interaction.command_message = page.state.status_message.clone();
                    }
                }
                page.sync_editor_from_state();
                None
            }
            AppAction::RunCsvExport => {
                crate::utils::debug_logger::export_log("RunCsvExport: button pressed");
                let Page::Export(page) = &mut router.current else {
                    crate::utils::debug_logger::export_log(
                        "RunCsvExport: not on Export page, ignoring",
                    );
                    return None;
                };
                page.sync_from_editor();
                crate::utils::debug_logger::export_log("RunCsvExport: synced editor, entering export_csv");
                let result = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::pages::import_export::export::logic::export_csv(
                            &mut page.state,
                            grpc,
                        ),
                    )
                });
                match result {
                    Ok(message) => {
                        crate::utils::debug_logger::export_log(&format!(
                            "RunCsvExport: success — {}",
                            message
                        ));
                        state.interaction.command_message = message;
                    }
                    Err(error) => {
                        crate::utils::debug_logger::export_log(&format!(
                            "RunCsvExport: error — {:#}",
                            error
                        ));
                        page.state.status_message = format!("Export failed: {}", error);
                        state.interaction.command_message = page.state.status_message.clone();
                    }
                }
                page.sync_editor_from_state();
                crate::utils::debug_logger::export_log("RunCsvExport: handler returning");
                None
            }
            AppAction::ToggleAddValidationLibrarySearch => {
                let Page::AddValidation(page) = &mut router.current else {
                    return None;
                };

                if matches!(
                    orchestrator.focus().current_target(),
                    Some(FocusTarget::Picker)
                ) {
                    orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                    return None;
                }

                let picker = page.build_library_picker();
                orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker));
                None
            }
            AppAction::SelectAddValidationLibrarySearchResult => {
                let selected_entry = orchestrator
                    .focus_manager
                    .with_picker(
                        crate::pages::add_validation::state::selected_library_entry_from_picker,
                    )
                    .flatten();

                let Page::AddValidation(page) = &mut router.current else {
                    return None;
                };

                let Some(entry) = selected_entry else {
                    state.interaction.command_message =
                        "Nothing selected in the validation assignment search.".to_string();
                    return None;
                };

                let applied = page.apply_library_entry(entry);
                let item = page.focus_library_entry(entry).unwrap_or(0);
                orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                orchestrator.apply_focus_intent(FocusIntent::RegisterPageAndEnterSection {
                    targets: page.focus_targets(),
                    section: ADD_VALIDATION_LIBRARY_SECTION,
                    item_count: page.library_item_count(),
                    item,
                });
                if !applied {
                    state.interaction.command_message = if page
                        .selected_column_has_stored_validation()
                    {
                        "Remove the stored validation before assigning a different set or rule."
                            .to_string()
                    } else {
                        "Select a column before assigning a validation library item.".to_string()
                    };
                }
                None
            }
            AppAction::ToggleAddValidationSetLibrarySearch => {
                let Page::AddValidationSet(page) = &mut router.current else {
                    return None;
                };

                if matches!(
                    orchestrator.focus().current_target(),
                    Some(FocusTarget::Picker)
                ) {
                    orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                    return None;
                }

                let picker = page.build_library_picker();
                orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker));
                None
            }
            AppAction::SelectAddValidationSetLibrarySearchResult => {
                let selected_entry = orchestrator
                    .focus_manager
                    .with_picker(
                        crate::pages::add_validation_set::state::selected_library_entry_from_picker,
                    )
                    .flatten();

                let Page::AddValidationSet(page) = &mut router.current else {
                    return None;
                };

                let Some(entry) = selected_entry else {
                    state.interaction.command_message =
                        "Nothing selected in the validation set library search.".to_string();
                    return None;
                };

                if page.new_set_draft_active {
                    if matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
                        let item = page.focus_draft_global_rule_entry(entry).unwrap_or(0);
                        orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                        orchestrator.apply_focus_intent(FocusIntent::RegisterPageAndEnterSection {
                            targets: page.focus_targets(),
                            section: ADD_VALIDATION_SET_SETS_SECTION,
                            item_count: page.draft_rule_item_count(),
                            item,
                        });
                    }
                } else {
                    page.toggle_library_entry(entry);
                    let item = page.focus_library_entry(entry).unwrap_or(0);
                    orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                    orchestrator.apply_focus_intent(FocusIntent::RegisterPageAndEnterSection {
                        targets: page.focus_targets(),
                        section: ADD_VALIDATION_SET_SETS_SECTION,
                        item_count: page.library_item_count(),
                        item,
                    });
                }
                None
            }
            AppAction::ReturnInlineValidationRuleToSet { draft } => {
                let Some(mut set_draft) = state.pending_validation_set_draft.take() else {
                    state.interaction.command_message =
                        "No validation set draft is waiting for this private rule.".to_string();
                    return None;
                };

                match crate::pages::add_validation_rule::logic::build_inline_rule_item(
                    &draft,
                    set_draft.rule_items.len(),
                ) {
                    Ok(item) => {
                        set_draft.append_rule_item(item);
                        let profile_name = set_draft.profile_name.clone();
                        state.pending_validation_set_draft = Some(set_draft);
                        Some(AppAction::Navigate(AppView::AddValidationSet {
                            profile_name,
                        }))
                    }
                    Err(error) => {
                        state.interaction.command_message =
                            format!("Failed to add private rule: {}", error);
                        None
                    }
                }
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
                orchestrator.apply_focus_intent(FocusIntent::ShowDialog(data));
                None
            }
            AppAction::HideDialog => {
                orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                None
            }
            _ => None,
        }
    }
}
