use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand, single_argument,
};
use tui_pages::CompletionEntry;

pub struct SystemTablesCommand;

pub static SYSTEM_TABLES_COMMAND: SystemTablesCommand = SystemTablesCommand;

impl ContextualCommand for SystemTablesCommand {
    fn name(&self) -> &'static str {
        "systemtables"
    }

    fn description(&self) -> &'static str {
        "Show or hide locked system tables in the sidebar and table picker"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Optional
    }

    fn complete(
        &self,
        arguments: &str,
        _context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        let query = arguments.trim().to_lowercase();
        [("on", "Show locked system tables"), ("off", "Hide locked system tables")]
            .into_iter()
            .filter(|(value, _)| value.starts_with(&query))
            .map(|(value, description)| {
                CompletionEntry::new(value, description)
                    .with_insert_text(format!("{} {value}", self.name()))
            })
            .collect()
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let show = match arguments.trim() {
            "" => !context.state.ui.show_system_tables,
            _ => match single_argument(arguments) {
                Some("on") => true,
                Some("off") => false,
                _ => return CommandExecutionResult::Incomplete,
            },
        };
        context.state.ui.show_system_tables = show;
        context.state.interaction.pending_command_message = Some(
            if show {
                "Locked system tables shown"
            } else {
                "Locked system tables hidden"
            }
            .to_string(),
        );
        CommandExecutionResult::Handled
    }
}
