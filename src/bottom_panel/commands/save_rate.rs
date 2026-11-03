use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::navigation::Page;
use tui_pages::CompletionEntry;

pub struct SaveRateCommand;

pub static SAVE_RATE_COMMAND: SaveRateCommand = SaveRateCommand;

impl ContextualCommand for SaveRateCommand {
    fn name(&self) -> &'static str {
        "save-rate"
    }

    fn description(&self) -> &'static str {
        "Choose the exchange rate, then save this row"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::None
    }

    fn complete(
        &self,
        _arguments: &str,
        _context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        Vec::new()
    }

    fn execute(
        &self,
        _arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        if !matches!(context.current_page, Page::Form(_)) {
            context.state.interaction.pending_command_message =
                Some(crate::tr!("rate-open-a-form"));
            return CommandExecutionResult::Handled;
        }
        CommandExecutionResult::Action(ResolvedAction::Keybind(KeybindAction::SaveWithRate))
    }
}
