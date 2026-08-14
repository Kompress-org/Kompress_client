use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand, single_argument,
};
use tui_pages::CompletionEntry;

pub struct ProfileCommand;

pub static PROFILE_COMMAND: ProfileCommand = ProfileCommand;

impl ContextualCommand for ProfileCommand {
    fn name(&self) -> &'static str {
        "profile"
    }

    fn description(&self) -> &'static str {
        "Select profile"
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
            .profile_names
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
        let Some(profile_name) = single_argument(arguments) else {
            return CommandExecutionResult::Incomplete;
        };
        if context
            .state
            .profile_tree
            .profiles
            .iter()
            .any(|profile| profile.name == profile_name)
        {
            if let Err(error) = context
                .state
                .set_selected_profile(Some(profile_name.to_string()))
            {
                tracing::error!("Failed to persist selected profile: {}", error);
            }
            context.state.interaction.pending_command_message =
                Some(format!("Selected profile: {profile_name}"));
        } else {
            context.state.interaction.pending_command_message =
                Some(format!("Profile not found: {profile_name}"));
        }
        CommandExecutionResult::Handled
    }
}
