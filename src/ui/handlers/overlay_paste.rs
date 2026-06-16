use crate::focus_manager::{FocusManagerExt, FocusTarget};
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::modes::general::command_navigation::NavigationState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crossterm::event as crossterm_event;
use tui_pages::canvas::TextInputEventOutcome;

pub fn handle_manual_overlay_paste(
    event: crossterm_event::Event,
    app_state: &mut AppState,
    orchestrator: &mut InputOrchestrator<'_>,
    command_resolver: &mut tui_pages::CommandResolver<crate::interaction::action::ResolvedAction>,
    navigation_state: &mut NavigationState,
    grpc_client: &GrpcClient,
) -> bool {
    match event {
        crossterm_event::Event::Paste(text) => match orchestrator.focus().current_target() {
            Some(FocusTarget::CommandBar) => {
                if matches!(
                    app_state.interaction.command_input.input_mut().paste(&text),
                    TextInputEventOutcome::Handled
                ) {
                    command_resolver.touch();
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
                orchestrator.focus_manager.with_picker_mut(|picker| {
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
