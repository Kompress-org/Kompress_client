// src/executor/logic.rs

use crate::bottom_panel::handler;
use crate::bottom_panel::handler::CommandHandler;
use crate::buffer::{AppView, BufferState, PrintContext, PrintPreviewData, get_view_layer};
use crate::config::binds::Config;
use crate::dialog::DialogResult;
use crate::dialog::state::DialogData;
use crate::editor_instance::EditorInstanceId;
use crate::executor::action::AppAction;
use crate::executor::canvas_widgets::ActiveCanvasWidgets;
use crate::executor::global_handlers;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::executor::overlay_input;
use crate::focus_manager::{ClientFocusManager, FocusIntent, FocusManagerExt, FocusTarget};
use crate::interaction::action::KeybindDefaults;
use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, KeybindActionPane, ResolvedAction,
};
use crate::interaction::routing::handler::ActionResolution;
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::NavigationCoordinator;
use crate::navigation::NavigationEvent;
use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::normalize_view_for_role;
use crate::tui::terminal::core::TerminalCore;
use anyhow::{Context, Result, bail};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use tracing::debug;
use tui_pages::PaneSplit;
use tui_pages::canvas::CanvasAction;
use tui_pages::canvas::CanvasWidgetState;
use tui_pages::{ActionRouting, CommandResolver, KeyChord, RoutingOutcome};

/// Only routes to handlers, contains no business logic
pub struct ActionExecutor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientActionLayer {
    Canvas,
    CommandBar,
    FindFile,
    Picker,
    Page,
    Intro,
    Focus,
    Application,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ExpandedBufferTarget {
    Real {
        index: usize,
    },
    FormDraft {
        index: usize,
        path: String,
        position: u64,
    },
}

impl ActionExecutor {
    async fn validate_import_targets_empty(
        state: &mut AppState,
        grpc: &mut GrpcClient,
        profile_name: &str,
        table_name: &str,
    ) -> Result<()> {
        if profile_name.trim().is_empty() {
            return Ok(());
        }

        if state.profile_tree.profiles.is_empty() {
            state.profile_tree = grpc.get_profile_tree().await?;
        }

        let tables = Self::import_target_tables(state, profile_name, table_name)?;
        let mut non_empty = Vec::new();
        for table in &tables {
            let count = grpc
                .get_table_data_count(profile_name.to_string(), table.clone())
                .await
                .with_context(|| format!("Failed to count rows in table '{}'", table))?;
            if count > 0 {
                non_empty.push(format!("{} ({})", table, count));
            }
        }

        if !non_empty.is_empty() {
            bail!(
                "Only empty tables can import data. These table(s) already contain data: {}",
                non_empty.join(", ")
            );
        }

        Ok(())
    }

    fn import_target_tables(
        state: &AppState,
        profile_name: &str,
        table_name: &str,
    ) -> Result<Vec<String>> {
        let selected_tables =
            crate::pages::import_export::export::data::parse_target_tables(table_name);
        if !selected_tables.is_empty() {
            return Ok(selected_tables);
        }

        let profile = state
            .profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == profile_name)
            .with_context(|| format!("Selected profile '{}' is not available", profile_name))?;
        Ok(profile
            .tables
            .iter()
            .map(|table| table.name.clone())
            .collect())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn execute_layer(
        layer: ClientActionLayer,
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        buffer: &mut BufferState,
        terminal: &mut TerminalCore,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        action_ticket: tui_pages::ActionTicket,
    ) -> (ActionRouting, tui_pages::ActionExecution) {
        let outcome = match layer {
            ClientActionLayer::Canvas => Self::route_canvas_layer(
                resolution,
                state,
                orchestrator,
                router,
                grpc,
                command_resolver,
                navigation_state,
            ),
            ClientActionLayer::CommandBar => Self::route_command_bar_layer(
                resolution,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            ),
            ClientActionLayer::FindFile => Self::route_find_file_layer(
                resolution,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
                grpc,
                config,
            ),
            ClientActionLayer::Intro => match Self::navigation_for_resolution(resolution) {
                Some(nav) => crate::pages::intro::handle_intro_nav(&nav, orchestrator, router),
                None => RoutingOutcome::continue_routing(),
            },
            ClientActionLayer::Picker => Self::route_picker_layer(
                resolution,
                state,
                orchestrator,
                router,
                terminal,
                grpc,
                command_resolver,
                navigation_state,
                config,
                buffer,
                action_ticket,
            ),
            ClientActionLayer::Page => match resolution {
                ActionResolution::PageLogic { action, .. } => Self::route_page(
                    action.clone(),
                    state,
                    orchestrator,
                    router,
                    grpc,
                    buffer,
                    config,
                    action_ticket,
                ),
                _ => RoutingOutcome::continue_routing(),
            },
            ClientActionLayer::Focus => match Self::navigation_for_resolution(resolution) {
                Some(nav) => Self::route_focus_navigation(
                    &nav,
                    state,
                    orchestrator,
                    router,
                    grpc,
                    config,
                    buffer,
                    action_ticket,
                ),
                None => RoutingOutcome::continue_routing(),
            },
            ClientActionLayer::Application => {
                let action = match resolution {
                    ActionResolution::PageLogic { action, .. }
                    | ActionResolution::GlobalLogic(action) => Some(action.clone()),
                    _ => None,
                };
                match action {
                    Some(action) => Self::route_global(
                        action,
                        state,
                        orchestrator,
                        router,
                        terminal,
                        grpc,
                        command_resolver,
                        navigation_state,
                        config,
                        action_ticket,
                    ),
                    // CanvasLogic / Type / Wait / Unresolved resolutions are
                    // owned by earlier layers; if one reaches the final layer
                    // the application has nothing to do with it, so the action
                    // stays unresolved and the runtime fallback may claim it.
                    None => RoutingOutcome::continue_routing(),
                }
            }
        };

        let execution = outcome.execution;
        for event in outcome.effects {
            Self::apply_action(event, state, buffer, router, orchestrator);
        }
        (outcome.routing, execution)
    }

    fn navigation_for_resolution(resolution: &ActionResolution) -> Option<KeybindDefaults> {
        let action = Self::action_for_resolution(resolution)?;
        match action {
            ResolvedAction::Intent(intent) => Some(match intent {
                tui_pages::InteractionIntent::Move(
                    tui_pages::InteractionMovement::Previous
                    | tui_pages::InteractionMovement::PagePrevious(_)
                    | tui_pages::InteractionMovement::First,
                ) => KeybindDefaults::Prev,
                tui_pages::InteractionIntent::Move(
                    tui_pages::InteractionMovement::Next
                    | tui_pages::InteractionMovement::PageNext(_)
                    | tui_pages::InteractionMovement::Last,
                ) => KeybindDefaults::Next,
                tui_pages::InteractionIntent::Select => KeybindDefaults::Select,
                tui_pages::InteractionIntent::Exit => KeybindDefaults::Escape,
            }),
            ResolvedAction::Keybind(KeybindAction::Navigation(nav)) => Some(nav.clone()),
            _ => None,
        }
    }

    fn action_for_resolution(resolution: &ActionResolution) -> Option<&ResolvedAction> {
        match resolution {
            ActionResolution::PageLogic { action, .. }
            | ActionResolution::GlobalLogic(action)
            | ActionResolution::CanvasLogic { action } => Some(action),
            _ => None,
        }
    }

    fn command_for_resolution(resolution: &ActionResolution) -> Option<&KeybindActionCommand> {
        match Self::action_for_resolution(resolution)? {
            ResolvedAction::Keybind(KeybindAction::CommandLine(command)) => Some(command),
            _ => None,
        }
    }

    fn route_command_bar_layer(
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) -> RoutingOutcome<AppAction> {
        if !matches!(orchestrator.current_target(), Some(FocusTarget::CommandBar)) {
            return RoutingOutcome::continue_routing();
        }

        if let Some(nav) = Self::navigation_for_resolution(resolution) {
            return handler::handle_command_bar_nav(
                &nav,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            );
        }

        match Self::command_for_resolution(resolution) {
            Some(KeybindActionCommand::CommandBackspace) => {
                let target = orchestrator.current_target();
                CommandHandler::backspace(
                    target.as_ref(),
                    state,
                    command_resolver,
                    navigation_state,
                );
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandAutocomplete) => {
                CommandHandler::cycle_completions(state, command_resolver, true);
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandAutocompletePrevious) => {
                CommandHandler::cycle_completions(state, command_resolver, false);
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandIncomplete) => {
                CommandHandler::show_incomplete(state);
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandUnknown) => {
                CommandHandler::show_unknown(state);
                let target = orchestrator.current_target();
                CommandHandler::close(
                    target.as_ref(),
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                );
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::EnterCommandMode) => RoutingOutcome::none(),
            _ => RoutingOutcome::continue_routing(),
        }
    }

    fn route_find_file_layer(
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        grpc: &mut GrpcClient,
        config: &Config,
    ) -> RoutingOutcome<AppAction> {
        if !matches!(
            orchestrator.current_target(),
            Some(FocusTarget::FindFilePalette)
        ) {
            return RoutingOutcome::continue_routing();
        }

        if let Some(nav) = Self::navigation_for_resolution(resolution) {
            return handler::handle_find_file_nav(
                &nav,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
                grpc,
                config,
            );
        }

        match Self::command_for_resolution(resolution) {
            Some(KeybindActionCommand::CommandBackspace) => {
                let target = orchestrator.current_target();
                CommandHandler::backspace(
                    target.as_ref(),
                    state,
                    command_resolver,
                    navigation_state,
                );
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandAutocomplete) => {
                navigation_state.autocomplete_selected();
                state.interaction.command_message.clear();
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::FindFilePaletteToggle) => {
                let target = orchestrator.current_target();
                CommandHandler::close(
                    target.as_ref(),
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                );
                CommandHandler::open_find_file(state, orchestrator, navigation_state);
                RoutingOutcome::none()
            }
            _ => match Self::action_for_resolution(resolution) {
                Some(ResolvedAction::Canvas(CanvasAction::MoveDown | CanvasAction::NextField)) => {
                    navigation_state.select_next();
                    state.interaction.command_message.clear();
                    RoutingOutcome::none()
                }
                Some(ResolvedAction::Canvas(CanvasAction::MoveUp | CanvasAction::PrevField)) => {
                    navigation_state.select_previous();
                    state.interaction.command_message.clear();
                    RoutingOutcome::none()
                }
                _ => RoutingOutcome::continue_routing(),
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn route_canvas_layer(
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) -> RoutingOutcome<AppAction> {
        if let Page::Form(path) = &router.current
            && state.form_grid_for_path_ref(path).is_some()
            && matches!(
                resolution,
                ActionResolution::CanvasLogic { .. } | ActionResolution::Type(_)
            )
        {
            let path = path.clone();
            if let Some(grid) = state.form_grid_for_path(&path) {
                let canvas_action = match Self::action_for_resolution(resolution) {
                    Some(ResolvedAction::Canvas(action)) => Some(action),
                    _ => None,
                };
                if grid.editing {
                    if let Some(action) = canvas_action {
                        grid.dispatch_edit_action(action.clone());
                    }
                } else {
                    match canvas_action {
                        Some(CanvasAction::MoveUp | CanvasAction::PrevField) => grid.move_up(),
                        Some(CanvasAction::MoveDown | CanvasAction::NextField) => grid.move_down(),
                        Some(CanvasAction::MoveLeft) => grid.move_left(),
                        Some(CanvasAction::MoveRight) => grid.move_right(),
                        Some(CanvasAction::EnterEditMode) => {
                            grid.begin_edit(false);
                        }
                        Some(CanvasAction::EnterEditModeAfter) => {
                            grid.begin_edit(true);
                        }
                        _ => {}
                    }
                }
            }
            // Grid input is applied to its in-memory draft and never reaches
            // the hidden form until the user toggles back to it.
            return RoutingOutcome::none();
        }

        match resolution {
            ActionResolution::CanvasLogic { action } => {
                // The canvas layer owns the action only while the focused
                // target has a live canvas editor. A stale canvas focus or a
                // focus the canvas layer cannot resolve declines the action.
                let current_focus = orchestrator.current_target();
                let editor_available = {
                    let widgets = ActiveCanvasWidgets::new(state, router, current_focus.clone());
                    widgets.canvas_form_editor_ref(0).is_some()
                };
                if !editor_available {
                    return RoutingOutcome::continue_routing();
                }
                if let Some(intent) =
                    Self::route_canvas(action.clone(), state, router, orchestrator, grpc)
                {
                    tracing::info!("Applying focus intent from canvas: {:?}", intent);
                    orchestrator.apply_client_focus_intent(intent);
                }
                RoutingOutcome::none()
            }
            ActionResolution::Type(chord) => {
                let intent = Self::route_type(
                    *chord,
                    state,
                    orchestrator,
                    router,
                    grpc,
                    command_resolver,
                    navigation_state,
                );
                if let Some(intent) = intent {
                    orchestrator.apply_client_focus_intent(intent);
                }
                RoutingOutcome::none()
            }
            _ => RoutingOutcome::continue_routing(),
        }
    }

    fn apply_action(
        action: AppAction,
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) {
        let role = state.auth_state.role.clone();
        let role = role.as_ref();

        match action {
            AppAction::Navigate(view) => {
                Self::navigate_to_view(view, role, buffer, router, orchestrator);
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::OpenPreview { kind } => {
                let source_form = match buffer.active_pane_view() {
                    Some(AppView::Form(path) | AppView::FormBuffer { path, .. }) => {
                        Some(path.clone())
                    }
                    _ => None,
                };
                let target = match (&source_form, buffer.active_pane_view()) {
                    (Some(path), _) => state
                        .form_state_for_path_ref(path)
                        .and_then(|form| crate::pages::preview::resolve_form(&kind, form)),
                    (None, Some(AppView::Preview { target })) if target.kind == kind => {
                        Some(target.clone())
                    }
                    _ => None,
                };
                let Some(target) = target else {
                    state.interaction.command_message = crate::tr!(
                        "status-current-row-has-no-preview",
                        "kind" => kind
                    );
                    return;
                };

                state.preview.invalidate(Some(target.clone()));
                // A local preview is built here and now, out of the form the
                // user is looking at, so opening one never depends on something
                // else having kept it warm.
                if let Some(crate::pages::preview::PreviewProvider::Local(local)) =
                    crate::pages::preview::provider(&target.kind)
                {
                    crate::ui::handlers::previews::refresh_local(state, local, &target);
                }
                let view = AppView::Preview {
                    target: target.clone(),
                };

                if state.preview.promote_matching(buffer, &view)
                    || buffer.focus_pane_containing(&view)
                {
                    Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
                } else if let Some(path) = source_form.as_ref().and_then(|path| {
                    state
                        .form_state_for_path_ref(path)
                        .map(crate::pages::preview::PreviewSource::from_form)
                }) {
                    // Beside the form, through the same machinery the automatic
                    // preview uses: the form keeps its pane and its focus, and
                    // the preview follows the row from here on.
                    state.preview.pin_kind(&target.kind);
                    state.preview.request_row_target(path, Some(target));
                    state.preview.apply_pending(buffer);
                } else {
                    state.preview.suspend();
                    state.preview.apply_pending(buffer);
                    Self::navigate_to_view(view, role, buffer, router, orchestrator);
                    Self::sync_active_editor_instance(state, buffer);
                }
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
                let target_view = Self::navigate_to_view(
                    AppView::Export {
                        profile_name: profile_name.clone(),
                        table_name: table_name.clone(),
                    },
                    role,
                    buffer,
                    router,
                    orchestrator,
                );

                if matches!(target_view, AppView::Export { .. }) {
                    if let Page::Export(page) = &mut router.current {
                        page.state.export_directory = state.last_export_path.clone();
                        page.sync_editor_from_state();
                    }
                    state.pending_export_preview_fetch = Some((profile_name, table_name));
                }
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::CloseCurrentBuffer => {
                if Self::active_form_has_unsaved_changes(state, buffer) {
                    Self::show_close_unsaved_buffer_dialog(orchestrator);
                    return;
                }
                if Self::close_active_expanded_form_target(
                    state,
                    role,
                    buffer,
                    router,
                    orchestrator,
                ) {
                    Self::sync_active_editor_instance(state, buffer);
                    return;
                }
                if let Some(instance) = buffer.active_editor_instance().cloned() {
                    state.clear_form_editor_diagnostics(&instance);
                }
                Self::navigate_buffer(
                    NavigationEvent::CloseBuffer,
                    role,
                    buffer,
                    router,
                    orchestrator,
                );
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::DiscardAndCloseCurrentFormRow => {
                if let Some(path) = buffer
                    .get_active_view()
                    .and_then(AppView::form_path)
                    .map(str::to_string)
                {
                    state.discard_form_draft_for_current_row(&path);
                }
                if !Self::close_active_expanded_form_target(
                    state,
                    role,
                    buffer,
                    router,
                    orchestrator,
                ) {
                    if let Some(instance) = buffer.active_editor_instance().cloned() {
                        state.clear_form_editor_diagnostics(&instance);
                    }
                    Self::navigate_buffer(
                        NavigationEvent::CloseBuffer,
                        role,
                        buffer,
                        router,
                        orchestrator,
                    );
                }
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::NextBuffer => {
                if !Self::switch_expanded_buffer(true, state, role, buffer, router, orchestrator) {
                    Self::navigate_buffer(
                        NavigationEvent::NextBuffer,
                        role,
                        buffer,
                        router,
                        orchestrator,
                    );
                }
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::PreviousBuffer => {
                if !Self::switch_expanded_buffer(false, state, role, buffer, router, orchestrator) {
                    Self::navigate_buffer(
                        NavigationEvent::PreviousBuffer,
                        role,
                        buffer,
                        router,
                        orchestrator,
                    );
                }
                Self::sync_active_editor_instance(state, buffer);
            }
            AppAction::SplitVertical => {
                Self::split_pane(PaneSplit::Vertical, state, buffer, router, orchestrator);
            }
            AppAction::SplitHorizontal => {
                Self::split_pane(PaneSplit::Horizontal, state, buffer, router, orchestrator);
            }
            AppAction::ClosePane => {
                // Closing the carry preview is how the user says they are done
                // with it; it must not come straight back on the next frame.
                if buffer
                    .active_pane_view()
                    .is_some_and(|view| matches!(view, AppView::Preview { target }
                        if target.kind == crate::pages::forms::carry_preview::CARRY_PREVIEW_KIND))
                {
                    state.carry_preview.disarm();
                }
                if buffer.close_active_pane() {
                    Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
                } else {
                    state.interaction.command_message = crate::tr!("status-cannot-close-only-pane");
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
            // A dialog arriving as an effect used to fall into the catch-all
            // below and be discarded, so the press that produced it looked like
            // a no-op. Show it, the same as the direct dispatch path does.
            AppAction::ShowDialog {
                title,
                message,
                buttons,
                purpose,
            } => {
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                    DialogData {
                        title,
                        message,
                        buttons,
                        purpose: Some(purpose),
                        is_loading: false,
                    },
                ));
            }
            _ => {}
        }
    }

    fn show_close_unsaved_buffer_dialog(orchestrator: &mut ClientFocusManager) {
        orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
            &crate::tr!("dialog-close-unsaved-buffer-title"),
            &crate::tr!("dialog-close-unsaved-buffer-message"),
            vec![crate::tr!("common-cancel"), crate::tr!("common-discard")],
            crate::ui::handlers::context::DialogPurpose::ConfirmCloseUnsavedBuffer,
        )));
    }

    fn navigate_to_view(
        view: AppView,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) -> AppView {
        let target_view = normalize_view_for_role(&view, role);
        let (_, focus_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(target_view.clone()),
            router,
            buffer,
        );
        buffer.sanitize_for_role(role);
        if let Some(intent) = focus_intent {
            orchestrator.apply_client_focus_intent(intent);
        }
        target_view
    }

    fn navigate_buffer(
        event: NavigationEvent,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) {
        buffer.sanitize_for_role(role);
        let (_, focus_intent) = NavigationCoordinator::navigate(event, router, buffer);
        if let Some(intent) = focus_intent {
            orchestrator.apply_client_focus_intent(intent);
        }
    }

    fn close_active_expanded_form_target(
        state: &mut AppState,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) -> bool {
        let Some(active_path) = buffer
            .get_active_view()
            .and_then(AppView::form_path)
            .map(str::to_string)
        else {
            return false;
        };

        if !state.has_form_drafts_for_path(&active_path) {
            return false;
        }

        Self::switch_expanded_buffer(true, state, role, buffer, router, orchestrator)
    }

    fn switch_expanded_buffer(
        forward: bool,
        state: &mut AppState,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) -> bool {
        buffer.sanitize_for_role(role);
        let targets = Self::expanded_buffer_targets(state, buffer);
        if targets.len() <= 1 {
            return false;
        }

        let Some(current_index) = targets
            .iter()
            .position(|target| matches!(target, ExpandedBufferTarget::Real { index } if *index == buffer.active_index))
        else {
            return false;
        };
        let next_index = if forward {
            (current_index + 1) % targets.len()
        } else {
            (current_index + targets.len() - 1) % targets.len()
        };
        let Some(target) = targets.get(next_index).cloned() else {
            return false;
        };

        let active_form_path = buffer
            .get_active_view()
            .and_then(AppView::form_path)
            .map(str::to_string);
        if let Some(path) = active_form_path {
            state.cache_form_draft_for_path(&path);
        }

        match target {
            ExpandedBufferTarget::Real { index } => {
                if index == buffer.active_index {
                    return false;
                }
                buffer.active_index = index;
                buffer.sync_active_pane_to_active_buffer();
                Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
                true
            }
            ExpandedBufferTarget::FormDraft {
                index,
                path,
                position,
            } => {
                if index != buffer.active_index {
                    buffer.active_index = index;
                    buffer.sync_active_pane_to_active_buffer();
                    Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
                }
                if let Some(form_state) = state.form_state_for_path(&path) {
                    form_state.current_position = position;
                    form_state.has_unsaved_changes = false;
                }
                true
            }
        }
    }

    fn expanded_buffer_targets(
        state: &AppState,
        buffer: &BufferState,
    ) -> Vec<ExpandedBufferTarget> {
        let active_layer = buffer
            .history
            .get(buffer.active_index)
            .map(get_view_layer)
            .unwrap_or(1);
        let mut targets = Vec::new();

        for (index, view) in buffer.history.iter().enumerate() {
            if get_view_layer(view) != active_layer {
                continue;
            }

            let Some(path) = view.form_path() else {
                targets.push(ExpandedBufferTarget::Real { index });
                continue;
            };

            let form_position = Self::form_position_for_view(state, view);
            let mut positions = state.form_draft_positions_for_path(path);
            if let Some(position) = form_position {
                if !positions.contains(&position) {
                    positions.push(position);
                    positions.sort_unstable();
                }
            }

            if positions.is_empty() {
                targets.push(ExpandedBufferTarget::Real { index });
                continue;
            }

            for position in positions {
                if form_position == Some(position) {
                    targets.push(ExpandedBufferTarget::Real { index });
                } else {
                    targets.push(ExpandedBufferTarget::FormDraft {
                        index,
                        path: path.to_string(),
                        position,
                    });
                }
            }
        }

        targets
    }

    fn form_position_for_view(state: &AppState, view: &AppView) -> Option<u64> {
        match view {
            AppView::Form(path) => state
                .form_state_for_instance_ref(&EditorInstanceId::canonical(path.clone()))
                .map(|form| form.current_position),
            AppView::FormBuffer { path, key } => state
                .form_state_for_instance_ref(&EditorInstanceId::for_pane(
                    path.clone(),
                    tui_pages::PaneId(*key),
                ))
                .map(|form| form.current_position),
            _ => None,
        }
    }

    fn active_form_has_unsaved_changes(state: &AppState, buffer: &BufferState) -> bool {
        let Some(active_view) = buffer.get_active_view() else {
            return false;
        };
        if !active_view.is_form() {
            return false;
        }
        buffer
            .active_editor_instance()
            .and_then(|instance| state.form_state_for_instance_ref(instance))
            .is_some_and(|form| form.has_unsaved_changes())
    }

    fn split_pane(
        split: PaneSplit,
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) {
        if !matches!(router.current, Page::Form(_)) {
            state.interaction.command_message = crate::tr!("status-splits-form-buffers-only");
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
                    state.interaction.command_message = crate::tr!("status-split-editor-failed");
                }
            }
            Self::sync_router_to_active_buffer(state, buffer, router, orchestrator);
        }
    }

    fn sync_router_to_active_buffer(
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) {
        Self::sync_active_editor_instance(state, buffer);
        let view = buffer.get_active_view().cloned().unwrap_or(AppView::Intro);
        let (_, focus_intent) =
            NavigationCoordinator::navigate(NavigationEvent::NavigateTo(view), router, buffer);
        if let Some(intent) = focus_intent {
            orchestrator.apply_client_focus_intent(intent);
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
        orchestrator: &ClientFocusManager,
        grpc: &mut GrpcClient,
    ) -> Option<FocusIntent> {
        let ResolvedAction::Canvas(canvas_act) = action else {
            debug!("Unexpected action in CanvasLogic: {:?}", action);
            return None;
        };

        let current_focus = orchestrator.current_target();

        let outcome = {
            let mut widgets = ActiveCanvasWidgets::new(state, router, current_focus.clone());
            let Some(editor) = widgets.canvas_form_editor(0) else {
                return None;
            };
            editor.dispatch_canvas_action(canvas_act.clone())
        };

        crate::pages::forms::logic::handle_canvas_side_effects_for_page(
            state,
            grpc,
            &router.current,
            &canvas_act,
        );

        if let Page::AddLogic(page) = &mut router.current {
            return crate::pages::add_logic::logic::focus_intent_from_canvas_dispatch(
                page,
                current_focus.as_ref(),
                outcome,
            );
        }

        crate::pages::add_logic::logic::default_focus_intent_from_canvas_dispatch(outcome)
    }

    fn route_page(
        action: ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        buffer: &mut BufferState,
        config: &Config,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        let focus = orchestrator.current_target();

        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::ToggleGridView
            ))
        ) {
            let Page::Form(path) = &router.current else {
                return RoutingOutcome::none();
            };
            let path = path.clone();
            match state.toggle_form_grid(&path, grpc) {
                Ok(true) => {
                    state.interaction.command_message =
                        "Grid opened; edit cells with i, then Space+G returns to the form"
                            .to_string();
                }
                Ok(false) => {
                    state.interaction.command_message =
                        "Selected grid row moved to the form; save it there".to_string();
                }
                Err(error) => {
                    state.interaction.command_message =
                        format!("Failed to open table grid: {error:#}");
                }
            }
            return RoutingOutcome::none();
        }

        if let Page::Form(path) = &router.current
            && state.form_grid_for_path_ref(path).is_some()
            && !matches!(
                action,
                ResolvedAction::Keybind(KeybindAction::Buffer(
                    KeybindActionBuffer::CloseBuffer
                ))
            )
        {
            // Buffer and pane actions are routed globally. Everything arriving
            // here is a server-facing form operation and stays disabled in the grid.
            return RoutingOutcome::none();
        }

        // Check if this is a button activation (Select on a focused button)
        if Self::is_button_select(&action, &focus) {
            let button_name = match focus {
                Some(FocusTarget::Button(name)) => name,
                _ => return RoutingOutcome::continue_routing(),
            };

            let result = match &mut router.current {
                Page::Intro(page) => page.handle_button(button_name),
                Page::Auth(page) => page.handle_button(button_name),
                Page::Login(page) => page.handle_button(button_name),
                Page::Register(page) => page.handle_button(button_name),
                Page::ChangePassword(page) => page.handle_button(button_name),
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
                Page::Print(page) => page.handle_button(button_name),
                Page::PrintPreview(page) => page.handle_button(button_name),
                Page::Form(_) | Page::Preview(_) => Ok(PageActionResult::unhandled()),
            };

            return match result {
                Ok(page_result) => Self::apply_page_result(
                    page_result,
                    state,
                    orchestrator,
                    grpc,
                    router,
                    config,
                    buffer,
                    action_ticket,
                ),
                Err(e) => {
                    tracing::error!("Button error: {}", e);
                    RoutingOutcome::none()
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
                crate::picker::logic::toggle_add_logic_dependency_picker(state, orchestrator, page);
                return RoutingOutcome::none();
            }

            if let Page::Form(path) = &router.current {
                crate::picker::logic::toggle_form_picker(
                    state,
                    orchestrator,
                    grpc,
                    path,
                    crate::picker::FormPickerSearchScope::ProfileWide,
                    None,
                );
                return RoutingOutcome::none();
            }

            if let Page::Print(page) = &router.current {
                crate::picker::logic::toggle_print_picker(state, orchestrator, grpc, page);
                return RoutingOutcome::none();
            }

            if let Page::PrintPreview(page) = &router.current {
                crate::picker::logic::toggle_document_picker(
                    state,
                    orchestrator,
                    grpc,
                    page,
                    false,
                );
                return RoutingOutcome::none();
            }
        }

        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggleCurrent
            ))
        ) {
            if let Page::AddLogic(page) = &mut router.current {
                crate::picker::logic::toggle_add_logic_dependency_picker(state, orchestrator, page);
                return RoutingOutcome::none();
            }

            if let Page::Form(path) = &router.current {
                crate::picker::logic::toggle_form_picker(
                    state,
                    orchestrator,
                    grpc,
                    path,
                    crate::picker::FormPickerSearchScope::CurrentTable,
                    Some(config.picker.default_order_by.as_str()),
                );
                return RoutingOutcome::none();
            }

            if let Page::Print(page) = &router.current {
                crate::picker::logic::toggle_print_picker(state, orchestrator, grpc, page);
                return RoutingOutcome::none();
            }

            if let Page::PrintPreview(page) = &router.current {
                crate::picker::logic::toggle_document_picker(state, orchestrator, grpc, page, true);
                return RoutingOutcome::none();
            }
        }

        // Normal keybind handling
        let result = match &mut router.current {
            Page::Auth(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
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
            Page::ChangePassword(page) => page.handle_action(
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
            Page::Print(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::PrintPreview(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                &action,
            ),
            Page::Form(path) => {
                if matches!(
                    action,
                    ResolvedAction::Intent(tui_pages::InteractionIntent::Select)
                ) {
                    let applied_suggestion = state.editor_for_path(path).is_some_and(|editor| {
                        if editor.is_suggestions_open() {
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
                            &CanvasAction::Intent(tui_pages::InteractionIntent::Select),
                        );
                        Ok(PageActionResult::none())
                    } else {
                        Ok(crate::pages::forms::logic::handle_form_action(
                            &action, path, state,
                        ))
                    }
                } else {
                    Ok(crate::pages::forms::logic::handle_form_action(
                        &action, path, state,
                    ))
                }
            }
            _ => Ok(PageActionResult::unhandled()),
        };

        match result {
            Ok(page_result) => Self::apply_page_result(
                page_result,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
                action_ticket,
            ),
            Err(e) => {
                tracing::error!("Page action error: {}", e);
                RoutingOutcome::none()
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_page_result(
        page_result: PageActionResult,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        config: &Config,
        buffer: &mut BufferState,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        if let Some(intent) = page_result.focus_intent {
            orchestrator.apply_client_focus_intent(intent);
        }
        let dispatched = page_result
            .app_action
            .map(|app_action| {
                Self::dispatch_app_action(
                    app_action,
                    state,
                    orchestrator,
                    grpc,
                    router,
                    config,
                    buffer,
                    action_ticket,
                )
            })
            .unwrap_or_else(RoutingOutcome::none);
        RoutingOutcome {
            routing: page_result.routing,
            effects: dispatched.effects,
            execution: dispatched.execution,
        }
    }

    fn dispatch_app_action(
        action: AppAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        config: &Config,
        buffer: &mut BufferState,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        match action {
            form_action @ (AppAction::FormSave { .. }
            | AppAction::FormSaveAndChangePosition { .. }
            | AppAction::FormRevert { .. }
            | AppAction::FormRevertAndChangePosition { .. }
            | AppAction::FormChangePosition { .. }
            | AppAction::FormFetchData { .. }
            | AppAction::TriggerDeleteFormRow { .. }
            | AppAction::ArchiveFormRow { .. }) => {
                let execution = crate::pages::forms::logic::handle_side_effect(
                    state,
                    grpc,
                    orchestrator,
                    form_action,
                    action_ticket,
                );
                RoutingOutcome::none().with_execution(execution)
            }
            AppAction::FormGoToDefinition { path } => {
                crate::pages::forms::definition::go_to_definition(state, &path)
            }
            AppAction::Navigate(_)
            | AppAction::OpenAddValidation { .. }
            | AppAction::OpenAddValidationSet { .. }
            | AppAction::OpenAddValidationRule { .. }
            | AppAction::OpenAddValidationRuleForSet { .. }
            | AppAction::OpenAddTable { .. }
            | AppAction::OpenAddLogic { .. }
            | AppAction::OpenExport { .. }
            | AppAction::NextBuffer
            | AppAction::PreviousBuffer
            | AppAction::CloseCurrentBuffer
            | AppAction::DiscardAndCloseCurrentFormRow => RoutingOutcome::effect(action),
            _ => Self::handle_app_action(
                action,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
            )
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none),
        }
    }
    fn is_button_select(action: &ResolvedAction, focus: &Option<FocusTarget>) -> bool {
        matches!(
            action,
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select)
        ) && matches!(focus, Some(FocusTarget::Button(_)))
    }

    fn show_keybindings_picker(
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        config: &Config,
    ) {
        match crate::command_palette::keybindings::build_picker(config) {
            Ok(picker) => {
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker))
            }
            Err(error) => {
                state.interaction.command_message =
                    format!("Failed to open keybindings picker: {}", error);
            }
        }
    }

    fn route_type(
        chord: KeyChord,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) -> Option<FocusIntent> {
        let current_focus = orchestrator.current_target();
        let ev = KeyEvent {
            code: chord.code,
            modifiers: chord.modifiers,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::empty(),
        };

        if matches!(current_focus, Some(FocusTarget::Picker)) {
            orchestrator.with_picker_mut(|picker| {
                let outcome = picker.input_mut().input(ev);
                if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                    picker.refresh_filter();
                    crate::picker::logic::refresh_add_logic_picker_after_query_change(
                        state, grpc, router, picker,
                    );
                    crate::pages::forms::picker::schedule_active_form_picker_search(
                        state, grpc, picker,
                    );
                    crate::picker::object::schedule_admin_object_picker_row_search(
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
                state.interaction.command_input.input_changed();
                command_resolver.touch();
                CommandHandler::refresh_completions(state, command_resolver);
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
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        match action {
            ResolvedAction::Intent(_) => RoutingOutcome::continue_routing(),
            ResolvedAction::Keybind(kb) => match kb {
                // App-level
                KeybindAction::ForceQuit => {
                    global_handlers::force_quit(state, terminal);
                    RoutingOutcome::none()
                }
                KeybindAction::ToggleSidebar => {
                    global_handlers::toggle_sidebar(state);
                    RoutingOutcome::none()
                }

                // Form-level
                KeybindAction::Save => {
                    let execution = global_handlers::save_form(
                        state,
                        grpc,
                        orchestrator,
                        router,
                        action_ticket,
                    );
                    RoutingOutcome::none().with_execution(execution)
                }
                KeybindAction::Revert => {
                    let execution = global_handlers::revert_form(
                        state,
                        grpc,
                        orchestrator,
                        router,
                        action_ticket,
                    );
                    RoutingOutcome::none().with_execution(execution)
                }
                KeybindAction::SaveAndQuit => {
                    if let Page::Form(path) = &router.current {
                        let _ = tokio::task::block_in_place(|| {
                            tokio::runtime::Handle::current()
                                .block_on(crate::pages::forms::event::save_form(state, path, grpc))
                        });
                    }
                    global_handlers::force_quit(state, terminal);
                    RoutingOutcome::none()
                }

                // Command line actions that may produce events
                KeybindAction::CommandLine(cmd) => {
                    let current = orchestrator.current_target();
                    let target = current.as_ref();

                    match cmd {
                        KeybindActionCommand::EnterCommandMode => {
                            crate::bottom_panel::handler::CommandHandler::open(
                                state,
                                orchestrator,
                                command_resolver,
                            );
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::CommandBackspace
                        | KeybindActionCommand::CommandAutocomplete
                        | KeybindActionCommand::CommandAutocompletePrevious
                        | KeybindActionCommand::CommandIncomplete
                        | KeybindActionCommand::CommandUnknown => {
                            RoutingOutcome::continue_routing()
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
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::Print => {
                            let mut context = if let Page::Form(path) = &router.current {
                                state
                                    .form_state_for_path_ref(path)
                                    .map(|form_state| PrintContext {
                                        path: path.clone(),
                                        profile_name: form_state.profile_name.clone(),
                                        table_name: form_state.table_name.clone(),
                                        row_id: form_state.id,
                                        position: form_state.current_position,
                                        enabled_typst_templates: Vec::new(),
                                    })
                            } else {
                                None
                            };
                            if let Some(context) = context.as_mut() {
                                context.enabled_typst_templates =
                                    match crate::pages::print::logic::list_enabled_typst_templates(
                                        grpc,
                                        &context.profile_name,
                                    ) {
                                        Ok(templates) => templates,
                                        Err(message) => {
                                            state.interaction.command_message = message.clone();
                                            CommandHandler::close(
                                                target,
                                                state,
                                                orchestrator,
                                                command_resolver,
                                                navigation_state,
                                            );
                                            orchestrator.apply_client_focus_intent(
                                                crate::focus_manager::show_dialog(DialogData::new(
                                                    "Print templates",
                                                    &message,
                                                    vec![crate::tr!("common-ok")],
                                                    crate::ui::handlers::context::DialogPurpose::
                                                        ServerRequestFailed,
                                                )),
                                            );
                                            return RoutingOutcome::none();
                                        }
                                    };
                                if let Err(message) =
                                    crate::pages::print::logic::hydrate_automatic_parent_sources(
                                        state, grpc, context,
                                    )
                                {
                                    state.interaction.command_message = message;
                                }
                            }
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                command_resolver,
                                navigation_state,
                            );
                            RoutingOutcome::effect(AppAction::Navigate(AppView::Print { context }))
                        }
                        KeybindActionCommand::OpenPreview(kind) => {
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                command_resolver,
                                navigation_state,
                            );
                            RoutingOutcome::effect(AppAction::OpenPreview { kind })
                        }
                        KeybindActionCommand::PickerToggle
                        | KeybindActionCommand::PickerToggleCurrent => {
                            // No page owns a picker to toggle; the command is
                            // recognized and consumed without an effect.
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::ToggleGridView => RoutingOutcome::none(),
                        KeybindActionCommand::KeybindingsPicker => {
                            Self::show_keybindings_picker(state, orchestrator, config);
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::ToggleBufferList => RoutingOutcome::none(),
                    }
                }

                // Buffer actions
                KeybindAction::Buffer(buf) => match buf {
                    KeybindActionBuffer::NextBuffer => {
                        debug!("Buffer: next");
                        RoutingOutcome::effect(AppAction::NextBuffer)
                    }
                    KeybindActionBuffer::PreviousBuffer => {
                        debug!("Buffer: previous");
                        RoutingOutcome::effect(AppAction::PreviousBuffer)
                    }
                    KeybindActionBuffer::CloseBuffer => {
                        debug!("Buffer: close");
                        RoutingOutcome::effect(AppAction::CloseCurrentBuffer)
                    }
                },

                KeybindAction::Pane(pane) => match pane {
                    KeybindActionPane::SplitVertical => {
                        RoutingOutcome::effect(AppAction::SplitVertical)
                    }
                    KeybindActionPane::SplitHorizontal => {
                        RoutingOutcome::effect(AppAction::SplitHorizontal)
                    }
                    KeybindActionPane::ClosePane => RoutingOutcome::effect(AppAction::ClosePane),
                    KeybindActionPane::FocusNextPane => {
                        RoutingOutcome::effect(AppAction::FocusNextPane)
                    }
                    KeybindActionPane::FocusPrevPane => {
                        RoutingOutcome::effect(AppAction::FocusPrevPane)
                    }
                },

                // Navigation in general mode
                KeybindAction::Navigation(_) => RoutingOutcome::continue_routing(),
                _ => {
                    debug!("Unhandled keybind: {:?}", kb);
                    // The application layer has no meaning for this action;
                    // decline so the runtime fallback may claim the key.
                    RoutingOutcome::continue_routing()
                }
            },

            ResolvedAction::Focus(intent) => {
                orchestrator.apply_client_focus_intent(intent);
                RoutingOutcome::none()
            }

            ResolvedAction::Canvas(_) => RoutingOutcome::continue_routing(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn route_picker_layer(
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        buffer: &mut BufferState,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        if !matches!(orchestrator.current_target(), Some(FocusTarget::Picker)) {
            return RoutingOutcome::continue_routing();
        }

        match Self::command_for_resolution(resolution) {
            Some(KeybindActionCommand::CommandBackspace) => {
                let handled = orchestrator
                    .with_picker_mut(|picker| {
                        let outcome = picker.input_mut().input(KeyEvent {
                            code: KeyCode::Backspace,
                            modifiers: crossterm::event::KeyModifiers::empty(),
                            kind: KeyEventKind::Press,
                            state: crossterm::event::KeyEventState::empty(),
                        });
                        if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Ignored) {
                            return false;
                        }
                        picker.refresh_filter();
                        crate::picker::logic::refresh_add_logic_picker_after_query_change(
                            state, grpc, router, picker,
                        );
                        crate::pages::forms::picker::schedule_active_form_picker_search(
                            state, grpc, picker,
                        );
                        crate::picker::object::schedule_admin_object_picker_row_search(
                            state, grpc, picker,
                        );
                        true
                    })
                    .unwrap_or(false);
                return if handled {
                    RoutingOutcome::none()
                } else {
                    RoutingOutcome::continue_routing()
                };
            }
            Some(KeybindActionCommand::CommandAutocomplete) => {
                let handled = orchestrator
                    .with_picker_mut(|picker| {
                        let outcome = picker.autocomplete_selected();
                        if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                            crate::picker::logic::refresh_add_logic_picker_after_query_change(
                                state, grpc, router, picker,
                            );
                            crate::pages::forms::picker::schedule_active_form_picker_search(
                                state, grpc, picker,
                            );
                            crate::picker::object::schedule_admin_object_picker_row_search(
                                state, grpc, picker,
                            );
                        }
                        matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled)
                    })
                    .unwrap_or(false);
                return if handled {
                    RoutingOutcome::none()
                } else {
                    RoutingOutcome::continue_routing()
                };
            }
            Some(_) => return RoutingOutcome::continue_routing(),
            None => {}
        }

        let Some(nav) = Self::navigation_for_resolution(resolution) else {
            return RoutingOutcome::continue_routing();
        };
        let intent = match nav {
            KeybindDefaults::Up | KeybindDefaults::Right | KeybindDefaults::Prev => {
                tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Previous)
            }
            KeybindDefaults::Down | KeybindDefaults::Left | KeybindDefaults::Next => {
                tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Next)
            }
            KeybindDefaults::Select => tui_pages::InteractionIntent::Select,
            KeybindDefaults::Escape => tui_pages::InteractionIntent::Exit,
        };
        let response = orchestrator
            .with_picker_mut(|picker| {
                let response = picker.handle_interaction_intent(intent);
                if matches!(
                    intent,
                    tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Next)
                ) && response
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, tui_pages::PickerEffect::SelectionChanged))
                {
                    crate::pages::forms::picker::schedule_form_picker_fetch_more_if_needed(
                        state, grpc, picker,
                    );
                }
                if response
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, tui_pages::PickerEffect::QueryChanged))
                {
                    crate::picker::logic::refresh_add_logic_picker_after_query_change(
                        state, grpc, router, picker,
                    );
                    crate::pages::forms::picker::schedule_active_form_picker_search(
                        state, grpc, picker,
                    );
                    crate::picker::object::schedule_admin_object_picker_row_search(
                        state, grpc, picker,
                    );
                }
                response
            })
            .unwrap_or_else(RoutingOutcome::continue_routing);

        if response
            .effects
            .iter()
            .any(|effect| matches!(effect, tui_pages::PickerEffect::Activate(_)))
        {
            return Self::activate_picker_selection(
                state,
                orchestrator,
                router,
                terminal,
                grpc,
                command_resolver,
                navigation_state,
                config,
                buffer,
                action_ticket,
            );
        }

        RoutingOutcome {
            routing: response.routing,
            effects: Vec::new(),
            execution: tui_pages::ActionExecution::Completed,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn activate_picker_selection(
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        buffer: &mut BufferState,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        // The keybinding reference answers for its own rows. A reference-only
        // row documents a verb the keymap cannot dispatch: it leaves the
        // overlay open so browsing continues, rather than falling through to
        // the page handling below, which is about entirely different pickers.
        if orchestrator
            .with_picker(crate::picker::ClientPickerExt::is_keybindings_mode)
            .unwrap_or(false)
        {
            let selected = orchestrator
                .with_picker(crate::command_palette::keybindings::selected_action)
                .flatten();
            let Some(selected_action) = selected else {
                return RoutingOutcome::none();
            };
            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
            let outcome = Self::route_global(
                selected_action,
                state,
                orchestrator,
                router,
                terminal,
                grpc,
                command_resolver,
                navigation_state,
                config,
                action_ticket,
            );
            return if outcome.routing == ActionRouting::Continue {
                RoutingOutcome::none()
            } else {
                outcome
            };
        }

        if matches!(router.current, Page::AddValidation(_)) {
            return Self::handle_app_action(
                AppAction::SelectAddValidationLibrarySearchResult,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
            )
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none);
        }
        if matches!(router.current, Page::AddValidationSet(_)) {
            return Self::handle_app_action(
                AppAction::SelectAddValidationSetLibrarySearchResult,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
            )
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none);
        }
        crate::picker::logic::select_picker_entry(state, orchestrator, grpc, router)
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none)
    }

    #[allow(clippy::too_many_arguments)]
    fn route_focus_navigation(
        nav: &KeybindDefaults,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        config: &Config,
        buffer: &mut BufferState,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        match nav {
            KeybindDefaults::Up | KeybindDefaults::Right | KeybindDefaults::Prev => {
                orchestrator.apply_client_focus_intent(FocusIntent::Prev);
                RoutingOutcome::none()
            }
            KeybindDefaults::Down | KeybindDefaults::Left | KeybindDefaults::Next => {
                orchestrator.apply_client_focus_intent(FocusIntent::Next);
                orchestrator.with_picker_mut(|picker| {
                    crate::pages::forms::picker::schedule_form_picker_fetch_more_if_needed(
                        state, grpc, picker,
                    );
                });
                RoutingOutcome::none()
            }
            KeybindDefaults::Select => {
                let current_focus = orchestrator.current_target();

                if let Some(FocusTarget::DialogButton(index)) = current_focus {
                    if let Some(dialog_data) = orchestrator.get_dialog_data() {
                        if !dialog_data.buttons.is_empty() {
                            let purpose = orchestrator.get_dialog_purpose();
                            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
                            return Self::handle_dialog_result(
                                DialogResult::Selected { purpose, index },
                                state,
                                buffer,
                                router,
                                Some(orchestrator),
                            )
                            .map(|app_action| {
                                Self::dispatch_app_action(
                                    app_action,
                                    state,
                                    orchestrator,
                                    grpc,
                                    router,
                                    config,
                                    buffer,
                                    action_ticket,
                                )
                            })
                            .unwrap_or_else(RoutingOutcome::none);
                        }
                    }
                }

                orchestrator.apply_client_focus_intent(FocusIntent::Activate);
                RoutingOutcome::none()
            }
            KeybindDefaults::Escape => {
                if orchestrator.is_inside_section() {
                    orchestrator.apply_client_focus_intent(FocusIntent::LeaveSection);
                }
                orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
                RoutingOutcome::none()
            }
        }
    }

    fn handle_app_action(
        action: AppAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        config: &Config,
        buffer: &mut BufferState,
    ) -> Option<AppAction> {
        match action {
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
            AppAction::OpenDocumentArchive => {
                let response = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(grpc.get_documents(
                        common::proto::komp_ac::document_data::GetDocumentsRequest {
                            schema_id: None,
                            limit: 200,
                            template_name: None,
                            source_profile_name: None,
                            source_table_name: None,
                        },
                    ))
                });
                match response {
                    Ok(response) => {
                        let entries = response
                            .documents
                            .into_iter()
                            .map(crate::pages::print::logic::document_to_archive_entry)
                            .collect::<Vec<_>>();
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
                    if let Some(active_view) = buffer.history.get_mut(buffer.active_index) {
                        *active_view = AppView::PrintPreview {
                            data: page.data.clone(),
                        };
                        buffer.sync_active_pane_to_active_buffer();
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
