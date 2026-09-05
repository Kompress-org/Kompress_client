use crate::focus_manager::{ClientFocusManager, FocusManagerExt, FocusTarget};
use crate::modes::general::command_navigation::NavigationState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crossterm::event as crossterm_event;
use tui_pages::canvas::TextInputEventOutcome;

pub fn handle_manual_overlay_paste(
    event: crossterm_event::Event,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    command_resolver: &mut tui_pages::CommandResolver<crate::interaction::action::ResolvedAction>,
    navigation_state: &mut NavigationState,
    grpc_client: &GrpcClient,
) -> bool {
    match event {
        crossterm_event::Event::Paste(text) => match orchestrator.current_target() {
            Some(FocusTarget::CommandBar) => {
                if matches!(
                    app_state.interaction.command_input.input_mut().paste(&text),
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
            Some(FocusTarget::FindFilePalette) => {
                if matches!(
                    navigation_state.paste(&text),
                    TextInputEventOutcome::Handled
                ) {
                    app_state.interaction.command_message.clear();
                }
                true
            }
            Some(FocusTarget::Picker) => {
                if app_state.carry_picker.as_ref().is_some_and(|carry| !carry.accepts_query()) { return true; }
                orchestrator.with_picker_mut(|picker| {
                    let _ = picker.paste(&text);
                    crate::pages::forms::picker::schedule_active_form_picker_search(
                        app_state,
                        grpc_client,
                        picker,
                    );
                });
                true
            }
            _ => false,
        },
        _ => false,
    }
}
