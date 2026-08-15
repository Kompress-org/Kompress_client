use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand, single_argument,
};
use tui_pages::CompletionEntry;

pub mod preview;

pub struct ThemeCommand;

impl ThemeCommand {
    pub const NAME: &'static str = "theme";
}

pub static THEME_COMMAND: ThemeCommand = ThemeCommand;

impl ContextualCommand for ThemeCommand {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn description(&self) -> &'static str {
        "Switch color theme"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Required
    }

    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        let query = arguments.trim().to_lowercase();
        context
            .theme_names
            .iter()
            .filter(|name| name.to_lowercase().starts_with(&query))
            .map(|name| {
                CompletionEntry::new(name, self.description())
                    .with_insert_text(format!("{} {name}", self.name()))
            })
            .collect()
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let Some(theme_ref) = single_argument(arguments) else {
            return CommandExecutionResult::Incomplete;
        };
        // The preview may already have applied this theme; committing keeps it
        // so closing the command bar does not roll it back.
        preview::commit(context.state);
        if let Err(error) = context.state.load_theme(theme_ref) {
            context.state.interaction.pending_theme_message =
                Some(format!("[Theme Error: {error}]"));
        }
        CommandExecutionResult::Handled
    }
}
