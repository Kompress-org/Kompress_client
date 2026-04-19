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
                if let Some(intent) = Self::route_canvas(action, state, router) {
                    tracing::info!("Applying focus intent from canvas: {:?}", intent);
                    orchestrator.apply_focus_intent(intent);
                }
                None
            }

            // Page-level actions
            ActionResolution::PageLogic { action, .. } => {
                Self::route_page(action, state, orchestrator, router, grpc, buffer)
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
            Self::apply_action(e, buffer, router, orchestrator);
        }
    }

    fn apply_action(
        action: AppAction,
        buffer: &mut BufferState,
        router: &mut Router,
        orchestrator: &mut InputOrchestrator,
    ) {
        match action {
            AppAction::Navigate(view) => {
                let (_, focus_intent) = NavigationCoordinator::navigate(
                    NavigationEvent::NavigateTo(view),
                    router,
                    buffer,
                );
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::CloseCurrentBuffer => {
                let (_, focus_intent) =
                    NavigationCoordinator::navigate(NavigationEvent::CloseBuffer, router, buffer);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::NextBuffer => {
                let (_, focus_intent) =
                    NavigationCoordinator::navigate(NavigationEvent::NextBuffer, router, buffer);
                if let Some(intent) = focus_intent {
                    orchestrator.apply_focus_intent(intent);
                }
            }
            AppAction::PreviousBuffer => {
                let (_, focus_intent) = NavigationCoordinator::navigate(
                    NavigationEvent::PreviousBuffer,
                    router,
                    buffer,
                );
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
            Page::AddTable2(_) => None,
            Page::AddLogic(p) => handle_editor(&mut p.editor, &canvas_act),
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
                Page::AddTable2(page) => page.handle_button(button_name),
                Page::Admin(_) => {
                    let button_index = button_name;
                    match button_index {
                        0 => {
                            // Add Profile - TODO
                            Ok(Some(AppAction::ShowDialog {
                                title: "Not Implemented".to_string(),
                                message: "Add Profile functionality is not yet implemented.".to_string(),
                                buttons: vec!["OK".to_string()],
                                purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                            }))
                        }
                        1 => {
                            // Add Logic
                            let profile_name = state
                                .selected_profile
                                .clone()
                                .unwrap_or_else(|| "default".to_string());
                            use crate::config::binds::EditorConfig;
                            let page = crate::pages::admin_panel::add_logic::state::AddLogicFormState::new_with_table(
                                &EditorConfig::default(),
                                profile_name,
                                None,
                                "".to_string(),
                            );
                            router.current = Page::AddLogic(page);
                            buffer.update_history(AppView::AddLogic);
                            return None;
                        }
                        2 => {
                            // Add Table
                            if let Page::Admin(admin_state) = &mut router.current {
                                // Use selected_profile_index, or fall back to profile_list_state.selected()
                                let p_idx = admin_state
                                    .selected_profile_index
                                    .or(admin_state.profile_list_state.selected());
                                if let Some(p_idx) = p_idx {
                                    if let Some(profile) = state.profile_tree.profiles.get(p_idx) {
                                        // Update selected_profile_index to match
                                        admin_state.selected_profile_index = Some(p_idx);
                                        let page = crate::pages::admin_panel::add_table2::state::AddTable2State::new(profile.name.clone());
                                        router.current = Page::AddTable2(page);
                                        buffer.update_history(AppView::AddTable2);
                                        return None;
                                    }
                                }
                            }
                            // No profile selected - show dialog
                            Ok(Some(AppAction::ShowDialog {
                                title: "No Profile Selected".to_string(),
                                message: "Please select a profile first to add a table.".to_string(),
                                buttons: vec!["Retry".to_string(), "Intro".to_string()],
                                purpose: crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
                            }))
                        }
                        3 => {
                            // Cancel - Return to Intro
                            Ok(Some(AppAction::Navigate(AppView::Intro)))
                        }
                        _ => Ok(None),
                    }
                }
                Page::Form(_path) => Ok(None),
                _ => Ok(None),
            };

            return match result {
                Ok(Some(app_action)) => {
                    match app_action {
                        // Navigate-related actions
                        AppAction::Navigate(_)
                        | AppAction::NextBuffer
                        | AppAction::PreviousBuffer
                        | AppAction::CloseCurrentBuffer => Some(app_action),

                        // All others trigger side effects directly
                        _ => {
                            Self::handle_app_action(app_action, state, orchestrator, grpc);
                            return None;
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
            Page::Login(page) => page.handle_action(&action),
            Page::Register(page) => page.handle_action(&action),
            Page::AddTable2(page) => page.handle_action(&action),
            Page::Form(path) => {
                // Forms still use old Vec<AppAction> API - convert it
                if let Some(form_state) = state.form_state_for_path(path) {
                    let intents =
                        crate::pages::forms::logic::handle_form_action(&action, form_state, path);
                    for intent in intents {
                        match intent {
                            AppAction::Navigate(_)
                            | AppAction::NextBuffer
                            | AppAction::PreviousBuffer
                            | AppAction::CloseCurrentBuffer => {
                                return Some(intent);
                            }
                            _ => {
                                Self::handle_app_action(intent, state, orchestrator, grpc);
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
                | AppAction::NextBuffer
                | AppAction::PreviousBuffer
                | AppAction::CloseCurrentBuffer => Some(app_action),
                _ => {
                    Self::handle_app_action(app_action, state, orchestrator, grpc);
                    return None;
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
            Page::AddTable2(_) => return None,
            Page::AddLogic(s) => handle_key_event_for_host(&mut s.editor, ev),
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

                    // Admin page internal navigation - ONLY if no dialog overlay is active
                    if !orchestrator.focus().has_overlay() {
                        if let Page::Admin(admin_state) = &mut router.current {
                            use crate::action_engine::canvas_action::KeybindDefaults;
                            use crate::movement::MovementAction;

                            let movement = match nav {
                                KeybindDefaults::Up => Some(MovementAction::Up),
                                KeybindDefaults::Down => Some(MovementAction::Down),
                                KeybindDefaults::Left => Some(MovementAction::Left),
                                KeybindDefaults::Right => Some(MovementAction::Right),
                                KeybindDefaults::Next => Some(MovementAction::Next),
                                KeybindDefaults::Prev => Some(MovementAction::Previous),
                                KeybindDefaults::Select => Some(MovementAction::Select),
                                KeybindDefaults::Escape => Some(MovementAction::Esc),
                                _ => None,
                            };

                            if let Some(movement) = movement {
                                // AdminState.handle_movement returns None to let FocusManager handle navigation.
                                // It may return Some(AppAction) for dialogs.
                                let current_focus = orchestrator.focus().current();
                                if let Some(app_action) = admin_state.handle_movement(&state, movement, &current_focus) {
                                    Self::handle_app_action(app_action, state, orchestrator, grpc);
                                    return None;
                                }
                            }
                        }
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
                                let item_count = if let Page::Admin(admin_state) = &router.current {
                                    match section_id {
                                        0 => state.profile_tree.profiles.len(),
                                        1 => admin_state.get_table_count(&state),
                                        _ => 1,
                                    }
                                } else {
                                    1
                                };
                                // Don't enter section if there are no items
                                if item_count == 0 {
                                    return None;
                                }
                                orchestrator.apply_focus_intent(FocusIntent::EnterSection { item_count });
                                return None;
                            }

                            if let Some(FocusTarget::SectionItem { section: 0, .. }) = current_focus {
                                // Select on a profile item - persist the selection
                                if let Page::Admin(admin_state) = &mut router.current {
                                    let current_item = orchestrator.focus().current();
                                    if let Some(FocusTarget::SectionItem { section: 0, item }) = current_item {
                                        admin_state.selected_profile_index = Some(item);
                                    }
                                }
                                orchestrator.apply_focus_intent(FocusIntent::LeaveSection);
                                return None;
                            }

                            if let Some(FocusTarget::SectionItem { section: 1, .. }) = current_focus {
                                // Select on a table item - handled via handle_movement dialog flow
                                // This case is handled earlier in the navigation flow
                                return None;
                            }

                            None
                        }
                        KeybindDefaults::Escape => {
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
    ) {
        match action {
            AppAction::FormSave { ref path } => {
                crate::pages::forms::logic::handle_side_effect(state, grpc, action);
            }
            AppAction::FormRevert { ref path } => {
                crate::pages::forms::logic::handle_side_effect(state, grpc, action);
            }
            AppAction::TriggerLogin { username, password } => {
                crate::pages::login::logic::handle_login_side_effect(
                    username,
                    password,
                    state,
                    grpc,
                    orchestrator,
                );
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
            }
            AppAction::HideDialog => {
                orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
            }
            _ => {}
        }
    }
}
