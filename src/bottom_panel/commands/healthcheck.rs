use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::interaction::action::ResolvedAction;
use tui_pages::CompletionEntry;

pub struct HealthcheckCommand;
pub static HEALTHCHECK_COMMAND: HealthcheckCommand = HealthcheckCommand;

impl ContextualCommand for HealthcheckCommand {
    fn name(&self) -> &'static str {
        "healthcheck"
    }
    fn description(&self) -> &'static str {
        "healthcheck-description"
    }
    fn completion_description(&self) -> String {
        crate::tr!("healthcheck-description")
    }
    fn arguments(&self) -> CommandArguments {
        CommandArguments::Optional
    }
    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        context
            .profile_names
            .iter()
            .filter(|name| {
                name.to_lowercase()
                    .starts_with(&arguments.trim().to_lowercase())
            })
            .map(|name| {
                CompletionEntry::new(name, crate::tr!("healthcheck-description")).with_insert_text(
                    format!(
                        "healthcheck \"{}\"",
                        name.replace('\\', "\\\\").replace('"', "\\\"")
                    ),
                )
            })
            .collect()
    }
    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let profile = if arguments.trim().is_empty() {
            context.state.selected_profile.clone()
        } else {
            super::shared::parse_single_argument(arguments, || crate::tr!("healthcheck-usage")).ok()
        };
        let Some(profile) = profile.filter(|profile| !profile.is_empty()) else {
            context.state.interaction.pending_command_message =
                Some(crate::tr!("healthcheck-usage"));
            return CommandExecutionResult::Handled;
        };
        match tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current()
                .block_on(context.grpc.list_waiting_conversions(profile.clone()))
        }) {
            Ok(response) => {
                context.state.interaction.data_menu.clear();
                CommandExecutionResult::Action(ResolvedAction::Focus(
                    crate::focus_manager::show_picker(crate::pages::healthcheck::build(&profile, response)),
                ))
            },
            Err(error) => {
                context.state.interaction.pending_command_message =
                    Some(crate::tr!("healthcheck-failed", "error" => error.to_string()));
                CommandExecutionResult::Handled
            }
        }
    }
}
