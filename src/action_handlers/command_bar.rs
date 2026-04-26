// src/action_handlers/command_bar.rs

use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::command_pipeline::resolver::CommandResolver;
use crate::focus_manager::FocusIntent;
use crate::focus_manager::FocusTarget;
use crate::state::app::state::AppState;

pub struct CommandBarHandler;

impl CommandBarHandler {
    pub fn enter(
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        command_resolver: &mut CommandResolver,
    ) {
        orchestrator.apply_focus_intent(FocusIntent::Open(FocusTarget::CommandBar));
        state.interaction.command_input.clear();
        state.interaction.command_message.clear();
        command_resolver.reset();
    }

    pub fn exit(
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        command_resolver: &mut CommandResolver,
    ) {
        orchestrator.apply_focus_intent(FocusIntent::Close(FocusTarget::CommandBar));
        state.interaction.command_input.clear();
        state.interaction.command_message.clear();
        command_resolver.reset();
    }

    pub fn backspace(state: &mut AppState, command_resolver: &mut CommandResolver) {
        state.interaction.command_input.backspace();
        command_resolver.touch();
    }

    pub fn type_char(state: &mut AppState, c: char, command_resolver: &mut CommandResolver) {
        state.interaction.command_input.push_char(c);
        command_resolver.touch();
    }

    pub fn show_incomplete(state: &mut AppState, hints: &[String]) {
        let hint_str = hints.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
        state.interaction.command_message = format!("[Did you mean: {}?]", hint_str);
    }

    pub fn show_unknown(state: &mut AppState) {
        let cmd = state.interaction.command_input.text().to_string();
        state.interaction.command_message = format!("[Unknown command: {}]", cmd);
    }
}
