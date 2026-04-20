// src/executor/logic.rs

use crate::action_engine::action_decider::handler::ActionResolution;
use crate::action_engine::canvas_action::KeybindDefaults;
use crate::action_engine::canvas_action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::action_handlers::overlay_input;
use crate::action_handlers::{app, command_bar, form, palette};
use crate::bottom_panel::handler;
use crate::bottom_panel::handler::CommandHandler;
use crate::buffer::{AppView, BufferState};
use crate::command_pipeline::resolver::CommandResolver;
use crate::config::binds::Config;
use crate::dialog::state::DialogData;
use crate::dialog::DialogResult;
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::focus_manager::FocusManager;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::NavigationCoordinator;
use crate::navigation::NavigationEvent;
use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::normalize_view_for_role;
use crate::tui::terminal::core::TerminalCore;
use canvas::integration::focus_handoff::{
    execute_action_for_host, handle_key_event_for_host, BoundaryExit, HostActionOutcome,
    HostKeyEventOutcome,
};
use canvas::CanvasAction;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tracing::debug;

/// Only routes to handlers, contains no business logic
pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        grpc: &mut GrpcClient,
        router: &mut Router,
        buffer: &mut BufferState,
        terminal: &mut TerminalCore,
        command_resolver: &mut CommandResolver,
        navigation_state: &mut NavigationState,
        config: &Config,
    ) {
        // Command bar was not closed after a command was executed, but this is the fix
        let is_command_bar_focused = matches!(
            orchestrator.focus().current(),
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
                    orchestrator.focus().current().as_ref(),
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
                if let Some(intent) = Self::route_canvas(action, state, router, orchestrator) {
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
                    &orchestrator,
                    router,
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
    }

    fn apply_action(
        action: AppAction,
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut InputOrchestrator,
    ) {
        let role = state.auth_state.role.as_ref();

        match action {
            AppAction::Navigate(view) => {
                let target_view = normalize_view_for_role(&view, role);
                let (_, focus_intent) = NavigationCoordinator::navigate(
                    NavigationEvent::NavigateTo(target_view),
                    router,
                    buffer,
                );
                buffer.sanitize_for_role(role);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::OpenAddTable2 { profile_name } => {
                let (_, focus_intent) = NavigationCoordinator::navigate(
                    NavigationEvent::NavigateTo(AppView::AddTable2),
                    router,
                    buffer,
                );
                router.go_to_add_table2(profile_name);
                buffer.sanitize_for_role(role);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::OpenAddLogic2 {
                profile_name,
                table_id,
                table_name,
            } => {
                let (_, focus_intent) = NavigationCoordinator::navigate(
                    NavigationEvent::NavigateTo(AppView::AddLogic),
                    router,
                    buffer,
                );
                router.go_to_add_logic2(profile_name.clone(), table_id, table_name.clone());
                state.pending_table_structure_fetch = Some((profile_name, table_name));
                buffer.sanitize_for_role(role);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::CloseCurrentBuffer => {
                buffer.sanitize_for_role(role);
                let (_, focus_intent) =
                    NavigationCoordinator::navigate(NavigationEvent::CloseBuffer, router, buffer);
                buffer.sanitize_for_role(role);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::NextBuffer => {
                buffer.sanitize_for_role(role);
                let (_, focus_intent) =
                    NavigationCoordinator::navigate(NavigationEvent::NextBuffer, router, buffer);
                buffer.sanitize_for_role(role);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::PreviousBuffer => {
                buffer.sanitize_for_role(role);
                let (_, focus_intent) = NavigationCoordinator::navigate(
                    NavigationEvent::PreviousBuffer,
                    router,
                    buffer,
                );
                buffer.sanitize_for_role(role);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            _ => {}
        }
    }

    fn route_canvas(
        action: ResolvedAction,
        state: &mut AppState,
        router: &mut Router,
        orchestrator: &InputOrchestrator,
    ) -> Option<FocusIntent> {
        let ResolvedAction::Canvas(canvas_act) = action else {
            debug!("Unexpected action in CanvasLogic: {:?}", action);
            return None;
        };

        use crate::focus_manager::FocusIntent;

        fn handle_editor<D: canvas::DataProvider>(
            editor: &mut canvas::FormEditor<D>,
            canvas_act: &CanvasAction,
        ) -> Option<FocusIntent> {
            match execute_action_for_host(editor, canvas_act.clone()) {
                HostActionOutcome::ExitCanvas(BoundaryExit::Bottom) => {
                    tracing::info!("Canvas boundary hit: bottom (Next)");
                    Some(FocusIntent::ExitCanvasForward)
                }
                HostActionOutcome::ExitCanvas(BoundaryExit::Top) => {
                    tracing::info!("Canvas boundary hit: top (Prev)");
                    Some(FocusIntent::ExitCanvasBackward)
                }
                HostActionOutcome::Applied(_) => None,
            }
        }

        match &mut router.current {
            Page::Login(p) => handle_editor(&mut p.editor, &canvas_act),
            Page::Register(p) => handle_editor(&mut p.editor, &canvas_act),
            Page::AddTable(p) => handle_editor(&mut p.editor, &canvas_act),
            Page::AddTable2(p) => handle_editor(&mut p.editor, &canvas_act),
            Page::AddLogic(p) => {
                let current_focus = orchestrator.focus().current();
                if p.is_script_preview_focus(current_focus.as_ref()) {
                    p.handle_script_canvas_action(&canvas_act)
                } else {
                    handle_editor(&mut p.editor, &canvas_act)
                }
            }
            Page::Form(path) => {
                if let Some(editor) = state.editor_for_path(path) {
                    handle_editor(editor, &canvas_act)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn route_page(
        action: ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        router: &mut Router,
        grpc: &mut GrpcClient,
        buffer: &mut BufferState,
        config: &Config,
    ) -> Option<AppAction> {
        let focus = orchestrator.focus().current();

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
                Page::AddLogic(page) => page.handle_button(button_name),
                Page::AddTable2(page) => page.handle_button(button_name),
                Page::Admin(page) => page.handle_button(button_name),
                Page::NonAdmin(page) => page.handle_button(button_name),
                Page::Form(_path) => Ok(None),
                _ => Ok(None),
            };

            return match result {
                Ok(Some(app_action)) => {
                    match app_action {
                        // Navigate-related actions
                        AppAction::Navigate(_)
                        | AppAction::OpenAddTable2 { .. }
                        | AppAction::OpenAddLogic2 { .. }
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
                                config,
                            );
                        }
                    }
                }
                Ok(None) => {
                    if !orchestrator.focus().has_overlay() {
                        Self::apply_navigation_fallback(&action, orchestrator);
                    }
                    None
                }
                Err(e) => {
                    tracing::error!("Button error: {}", e);
                    None
                }
            };
        }

        // Normal keybind handling
        let result = match &mut router.current {
            Page::Login(page) => page.handle_action(focus.as_ref().unwrap_or(&FocusTarget::Sidebar), &action),
            Page::Register(page) => page.handle_action(focus.as_ref().unwrap_or(&FocusTarget::Sidebar), &action),
            Page::AddLogic(page) => page.handle_action(focus.as_ref().unwrap_or(&FocusTarget::Sidebar), &action),
            Page::AddTable2(page) => page.handle_action(focus.as_ref().unwrap_or(&FocusTarget::Sidebar), &action),
            Page::Admin(page) => page.handle_action(focus.as_ref().unwrap_or(&FocusTarget::Sidebar), &action),
            Page::NonAdmin(page) => {
                let previous_selection = page.selected_profile_index;
                let result = page.handle_action(
                    focus.as_ref().unwrap_or(&FocusTarget::Sidebar),
                    &action,
                );

                if page.selected_profile_index != previous_selection {
                    state.selected_profile = page
                        .selected_profile_index
                        .and_then(|index| page.profiles.get(index).cloned());
                }

                result
            }
            Page::Form(path) => {
                // Forms still use old Vec<AppAction> API - convert it
                if let Some(form_state) = state.form_state_for_path(path) {
                    let intents =
                        crate::pages::forms::logic::handle_form_action(&action, form_state, path);
                    for intent in intents {
                        match intent {
                            AppAction::Navigate(_)
                            | AppAction::OpenAddTable2 { .. }
                            | AppAction::OpenAddLogic2 { .. }
                            | AppAction::NextBuffer
                            | AppAction::PreviousBuffer
                            | AppAction::CloseCurrentBuffer => {
                                return Some(intent);
                            }
                            _ => {
                                if let Some(event) = Self::handle_app_action(
                                    intent,
                                    state,
                                    orchestrator,
                                    grpc,
                                    config,
                                ) {
                                    return Some(event);
                                }
                            }
                        }
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        };

        match result {
            Ok(Some(app_action)) => match app_action {
                AppAction::Navigate(_)
                | AppAction::OpenAddTable2 { .. }
                | AppAction::OpenAddLogic2 { .. }
                | AppAction::NextBuffer
                | AppAction::PreviousBuffer
                | AppAction::CloseCurrentBuffer => Some(app_action),
                _ => {
                    return Self::handle_app_action(
                        app_action,
                        state,
                        orchestrator,
                        grpc,
                        config,
                    );
                }
            },
            Ok(None) => {
                if !orchestrator.focus().has_overlay() {
                    Self::apply_navigation_fallback(&action, orchestrator);
                }
                None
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

    // Convert AppAction to AppEvent for navigation
    fn app_action_to_event(action: &AppAction) -> Option<AppAction> {
        match action {
            AppAction::Navigate(view) => Some(AppAction::Navigate(view.clone())),
            AppAction::CloseCurrentBuffer => Some(AppAction::CloseCurrentBuffer),
            AppAction::NextBuffer => Some(AppAction::NextBuffer),
            AppAction::PreviousBuffer => Some(AppAction::PreviousBuffer),
            _ => None,
        }
    }
    fn route_type(
        chord: crate::input_pipeline::key_chord::KeyChord,
        state: &mut AppState,
        orchestrator: &InputOrchestrator,
        router: &mut Router,
        command_resolver: &mut CommandResolver,
        navigation_state: &mut NavigationState,
    ) -> Option<FocusIntent> {
        let current_focus = orchestrator.focus().current();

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

        // Otherwise, route to editor
        let ev = KeyEvent {
            code: chord.code,
            modifiers: chord.modifiers,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::empty(),
        };

        let outcome = match &mut router.current {
            Page::Login(s) => handle_key_event_for_host(&mut s.editor, ev),
            Page::Register(s) => {
                let ke_outcome = s.handle_key_event(ev);
                match ke_outcome {
                    canvas::keymap::KeyEventOutcome::Consumed(msg) => {
                        HostKeyEventOutcome::Consumed(msg)
                    }
                    canvas::keymap::KeyEventOutcome::Pending => {
                        HostKeyEventOutcome::PendingSequence
                    }
                    canvas::keymap::KeyEventOutcome::NotMatched => HostKeyEventOutcome::NotHandled,
                    canvas::keymap::KeyEventOutcome::ExitTop => {
                        HostKeyEventOutcome::ExitCanvas(BoundaryExit::Top)
                    }
                    canvas::keymap::KeyEventOutcome::ExitBottom => {
                        HostKeyEventOutcome::ExitCanvas(BoundaryExit::Bottom)
                    }
                }
            }
            Page::AddTable(s) => handle_key_event_for_host(&mut s.editor, ev),
            Page::AddTable2(s) => {
                let ke_outcome = s.handle_key_event(ev);
                match ke_outcome {
                    canvas::keymap::KeyEventOutcome::Consumed(msg) => {
                        HostKeyEventOutcome::Consumed(msg)
                    }
                    canvas::keymap::KeyEventOutcome::Pending => {
                        HostKeyEventOutcome::PendingSequence
                    }
                    canvas::keymap::KeyEventOutcome::NotMatched => HostKeyEventOutcome::NotHandled,
                    canvas::keymap::KeyEventOutcome::ExitTop => {
                        HostKeyEventOutcome::ExitCanvas(BoundaryExit::Top)
                    }
                    canvas::keymap::KeyEventOutcome::ExitBottom => {
                        HostKeyEventOutcome::ExitCanvas(BoundaryExit::Bottom)
                    }
                }
            }
            Page::AddLogic(s) => {
                let current_focus = orchestrator.focus().current();
                if s.is_script_preview_focus(current_focus.as_ref()) {
                    if s.is_script_editor_active() {
                        s.handle_script_key_event(ev);
                        HostKeyEventOutcome::Consumed(None)
                    } else {
                        HostKeyEventOutcome::NotHandled
                    }
                } else {
                    let ke_outcome = s.handle_key_event(ev);
                    match ke_outcome {
                        canvas::keymap::KeyEventOutcome::Consumed(msg) => {
                            HostKeyEventOutcome::Consumed(msg)
                        }
                        canvas::keymap::KeyEventOutcome::Pending => {
                            HostKeyEventOutcome::PendingSequence
                        }
                        canvas::keymap::KeyEventOutcome::NotMatched => HostKeyEventOutcome::NotHandled,
                        canvas::keymap::KeyEventOutcome::ExitTop => {
                            HostKeyEventOutcome::ExitCanvas(BoundaryExit::Top)
                        }
                        canvas::keymap::KeyEventOutcome::ExitBottom => {
                            HostKeyEventOutcome::ExitCanvas(BoundaryExit::Bottom)
                        }
                    }
                }
            }
            Page::Form(path) => {
                if let Some(editor) = state.editor_for_path(path) {
                    handle_key_event_for_host(editor, ev)
                } else {
                    return None;
                }
            }
            _ => return None,
        };

        match outcome {
            HostKeyEventOutcome::ExitCanvas(BoundaryExit::Bottom) => {
                Some(FocusIntent::ExitCanvasForward)
            }
            HostKeyEventOutcome::ExitCanvas(BoundaryExit::Top) => {
                Some(FocusIntent::ExitCanvasBackward)
            }
            _ => None,
        }
    }

    fn route_global(
        action: ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver,
        navigation_state: &mut NavigationState,
        config: &Config,
        buffer: &mut BufferState,
    ) -> Option<AppAction> {
        match action {
            ResolvedAction::Keybind(kb) => match kb {
                // App-level
                KeybindAction::ForceQuit => {
                    app::AppHandler::force_quit(state, terminal);
                    None
                }
                KeybindAction::ToggleSidebar => {
                    app::AppHandler::toggle_sidebar(state);
                    None
                }

                // Form-level
                KeybindAction::Save => {
                    form::FormHandler::save(state, grpc, router);
                    None
                }
                KeybindAction::Revert => {
                    form::FormHandler::revert(state, grpc, router);
                    None
                }
                KeybindAction::SaveAndQuit => {
                    form::FormHandler::save(state, grpc, router);
                    app::AppHandler::force_quit(state, terminal);
                    None
                }

                // Command line actions that may produce events
                KeybindAction::CommandLine(cmd) => {
                    let current = orchestrator.focus().current();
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
                            CommandHandler::backspace(
                                target,
                                state,
                                command_resolver,
                                navigation_state,
                            );
                            None
                        }
                        KeybindActionCommand::CommandAutocomplete => {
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
                            router,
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

                // Navigation in general mode
                KeybindAction::Navigation(nav) => {
                    use crate::action_engine::canvas_action::KeybindDefaults;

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
                        router,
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
                            let current_focus = orchestrator.focus().current();

                            if let Some(FocusTarget::Button(_)) = current_focus {
                                return Self::route_page(
                                    ResolvedAction::Keybind(KeybindAction::Navigation(
                                        KeybindDefaults::Select,
                                    )),
                                    state,
                                    orchestrator,
                                    router,
                                    grpc,
                                    buffer,
                                    config,
                                );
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

                            if let Some(FocusTarget::Section(section_id)) = current_focus {
                                let item_count = match &router.current {
                                    Page::Admin(admin_state) => match section_id {
                                        0 => state.profile_tree.profiles.len(),
                                        1 => admin_state.get_table_count(state),
                                        _ => 0,
                                    },
                                    Page::NonAdmin(non_admin_state) => match section_id {
                                        0 => non_admin_state.profiles.len(),
                                        _ => 0,
                                    },
                                    Page::AddTable2(add_table_state) => match section_id {
                                        0 => add_table_state.column_count(),
                                        1 => add_table_state.index_count(),
                                        2 => add_table_state.link_count(),
                                        _ => 0,
                                    },
                                    _ => 0,
                                };
                                // Don't enter section if there are no items
                                if item_count == 0 {
                                    return None;
                                }
                                orchestrator.apply_focus_intent(FocusIntent::EnterSection { item_count });
                                return None;
                            }

                            if let Some(FocusTarget::SectionItem { section: 0, item }) = current_focus {
                                // Select on a profile item - toggle selection directly
                                if let Page::Admin(admin_state) = &mut router.current {
                                    admin_state.sync_from_focus_query(state, &crate::focus_manager::FocusQuery { current: current_focus.clone() });
                                    if admin_state.selected_profile_index == Some(item) {
                                        admin_state.selected_profile_index = None;
                                    } else {
                                        // Profile changed - clear table selection since tables are profile-specific
                                        admin_state.selected_table_index = None;
                                        admin_state.selected_profile_index = Some(item);
                                    }
                                }
                                return None;
                            }

                            if let Some(FocusTarget::SectionItem { section: 1, item }) = current_focus {
                                // Select on a table item - toggle selection directly
                                if let Page::Admin(admin_state) = &mut router.current {
                                    admin_state.sync_from_focus_query(state, &crate::focus_manager::FocusQuery { current: current_focus.clone() });
                                    if admin_state.selected_profile_index.is_none() {
                                        // No profile selected - show dialog
                                        return Some(AppAction::ShowDialog {
                                            title: "No Profile Selected".to_string(),
                                            message: "Please select a profile first to select a table.".to_string(),
                                            buttons: vec!["OK".to_string()],
                                            purpose: crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
                                        });
                                    }
                                    if admin_state.selected_table_index == Some(item) {
                                        admin_state.selected_table_index = None;
                                    } else {
                                        admin_state.selected_table_index = Some(item);
                                    }
                                }
                                return None;
                            }

                            None
                        }
                        KeybindDefaults::Escape => {
                            if let Page::NonAdmin(non_admin_state) = &router.current {
                                state.selected_profile = non_admin_state
                                    .selected_profile_index
                                    .and_then(|index| non_admin_state.profiles.get(index).cloned());
                                return Some(AppAction::CloseCurrentBuffer);
                            }

                            if orchestrator.focus().is_inside_section() {
                                orchestrator.apply_focus_intent(FocusIntent::LeaveSection);
                            }
                            orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
                            None
                        }
                        _ => {
                            debug!("Unhandled navigation: {:?}", nav);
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
                let current_focus = orchestrator.focus().current();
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

            _ => None,
        }
    }

    fn apply_navigation_fallback(action: &ResolvedAction, orchestrator: &mut InputOrchestrator) {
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

    fn handle_app_action(
        action: AppAction,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        grpc: &mut GrpcClient,
        config: &Config,
    ) -> Option<AppAction> {
        match action {
            AppAction::FormSave { ref path } => {
                crate::pages::forms::logic::handle_side_effect(state, grpc, action);
                None
            }
            AppAction::FormRevert { ref path } => {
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
            AppAction::ContinueSelectedProfile => Some(
                crate::pages::intro::handle_continue_selected_profile(
                    state,
                    grpc,
                    config,
                    orchestrator,
                ),
            ),
            AppAction::OpenAddTable2 { .. } | AppAction::OpenAddLogic2 { .. } => Some(action),
            AppAction::TriggerSaveTable { draft } => {
                crate::pages::admin_panel::add_table2::logic::handle_save_side_effect(
                    draft,
                    state,
                    grpc,
                    orchestrator,
                );
                None
            }
            AppAction::TriggerSaveLogic { draft } => {
                crate::pages::admin_panel::add_logic2::logic::handle_save_side_effect(
                    draft,
                    state,
                    grpc,
                    orchestrator,
                );
                None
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
