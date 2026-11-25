use crate::focus_manager::FocusTarget;
use crate::interaction::action::ResolvedAction;
use crate::modes::general::command_navigation::NavigationState;
use crate::state::app::state::AppState;
use tui_pages::CommandResolver;

#[derive(Debug, Clone)]
pub enum OverlayInputResult {
    Consumed,
    Close,
    Submit(OverlaySubmission),
    NotHandled,
}

#[derive(Debug, Clone)]
pub enum OverlaySubmission {
    Command(String),
    NavigateToPath(String),
    Search(String),
}

pub fn route_char(
    target: &FocusTarget,
    c: char,
    state: &mut AppState,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::Overlay(crate::focus_manager::Control::CommandBar) => {
            state.interaction.command_input.push_char(c);
            command_resolver.touch();
            crate::bottom_panel::handler::CommandHandler::refresh_completions(
                state,
                command_resolver,
            );
            OverlayInputResult::Consumed
        }
        FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) => {
            navigation_state.type_char(c);
            state.interaction.command_message.clear();
            OverlayInputResult::Consumed
        }
        FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette) => {
            OverlayInputResult::Consumed
        }
        _ => OverlayInputResult::NotHandled,
    }
}

pub fn route_backspace(
    target: &FocusTarget,
    state: &mut AppState,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::Overlay(crate::focus_manager::Control::CommandBar) => {
            state.interaction.command_input.backspace();
            command_resolver.touch();
            crate::bottom_panel::handler::CommandHandler::refresh_completions(
                state,
                command_resolver,
            );
            OverlayInputResult::Consumed
        }
        FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) => {
            navigation_state.backspace();
            OverlayInputResult::Consumed
        }
        FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette) => {
            OverlayInputResult::Consumed
        }
        _ => OverlayInputResult::NotHandled,
    }
}

pub fn route_submit(
    target: &FocusTarget,
    state: &mut AppState,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::Overlay(crate::focus_manager::Control::CommandBar) => {
            let cmd = state.interaction.command_input.submit();
            OverlayInputResult::Submit(OverlaySubmission::Command(cmd))
        }
        FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) => {
            if let Some(path) = navigation_state.get_selected_path() {
                OverlayInputResult::Submit(OverlaySubmission::NavigateToPath(path))
            } else {
                OverlayInputResult::Close
            }
        }
        FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette) => {
            OverlayInputResult::Close
        }
        _ => OverlayInputResult::NotHandled,
    }
}

pub fn route_navigation(
    target: &FocusTarget,
    direction: NavigationDirection,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) => {
            match direction {
                NavigationDirection::Up => navigation_state.select_previous(),
                NavigationDirection::Down => navigation_state.select_next(),
            }
            OverlayInputResult::Consumed
        }
        FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette) => {
            OverlayInputResult::Consumed
        }
        _ => OverlayInputResult::NotHandled,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum NavigationDirection {
    Up,
    Down,
}

pub fn is_input_overlay(target: &FocusTarget) -> bool {
    matches!(
        target,
        FocusTarget::Overlay(crate::focus_manager::Control::CommandBar)
            | FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette)
            | FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette)
    )
}

/// Runs the domain refreshes every picker query change needs, whether the
/// text changed by typing, Backspace, autocomplete or paste.
pub(crate) fn refresh_picker_after_query_change(
    state: &mut AppState,
    grpc: &mut crate::services::grpc_client::GrpcClient,
    router: &mut crate::navigation::Router,
    picker: &mut crate::picker::PickerData,
) {
    crate::picker::logic::refresh_add_logic_picker_after_query_change(state, grpc, router, picker);
    crate::pages::forms::picker::schedule_active_form_picker_search(state, grpc, picker);
    crate::picker::object::schedule_admin_object_picker_row_search(state, grpc, picker);
}

pub fn handle_paste(
    text: &str,
    app_state: &mut AppState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
    command_resolver: &mut tui_pages::CommandResolver<crate::interaction::action::ResolvedAction>,
    navigation_state: &mut NavigationState,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
    router: &mut crate::navigation::Router,
) -> bool {
    use crate::focus_manager::FocusManagerExt;
    use tui_pages::canvas::TextInputEventOutcome;
    match orchestrator.current_target() {
        Some(FocusTarget::Overlay(crate::focus_manager::Control::CommandBar)) => {
            if matches!(
                app_state.interaction.command_input.input_mut().paste(text),
                TextInputEventOutcome::Handled
            ) {
                app_state.interaction.command_input.input_changed();
                command_resolver.touch();
                crate::bottom_panel::handler::CommandHandler::refresh_completions(
                    app_state,
                    command_resolver,
                );
            }
            true
        }
        Some(FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette)) => {
            if matches!(navigation_state.paste(text), TextInputEventOutcome::Handled) {
                app_state.interaction.command_message.clear();
            }
            true
        }
        Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker)) => {
            if app_state
                .carry_picker
                .as_ref()
                .is_some_and(|carry| !carry.accepts_query())
            {
                return true;
            }
            orchestrator.with_picker_mut(|picker| {
                let before = picker.input_ref().text();
                let _ = picker.paste(text);
                if before != picker.input_ref().text() {
                    picker.set_selected_filtered_index(Some(0));
                    refresh_picker_after_query_change(app_state, grpc_client, router, picker);
                }
            });
            true
        }
        _ => false,
    }
}
