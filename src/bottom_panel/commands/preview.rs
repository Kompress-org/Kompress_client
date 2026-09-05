use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand, single_argument,
};
use crate::interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction};
use tui_pages::CompletionEntry;

pub struct PreviewCommand;

pub static PREVIEW_COMMAND: PreviewCommand = PreviewCommand;

fn action_for_kind(kind: &str) -> Option<ResolvedAction> {
    crate::pages::preview::provider(kind).map(|_| {
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::OpenPreview(kind.to_string()),
        ))
    })
}

impl ContextualCommand for PreviewCommand {
    fn name(&self) -> &'static str {
        "preview"
    }

    fn description(&self) -> &'static str {
        "Open a read-only preview buffer"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Required
    }

    fn complete(
        &self,
        arguments: &str,
        _context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        let query = arguments.trim().to_lowercase();
        crate::pages::preview::providers()
            .iter()
            .filter(|provider| provider.kind().starts_with(&query))
            .map(|provider| {
                CompletionEntry::new(provider.kind(), provider.description())
                    .with_insert_text(format!("{} {}", self.name(), provider.kind()))
            })
            .collect()
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let Some(kind) = single_argument(arguments) else {
            return CommandExecutionResult::Incomplete;
        };
        let Some(action) = action_for_kind(kind) else {
            context.state.interaction.pending_command_message =
                Some(format!("Preview kind not found: {kind}"));
            return CommandExecutionResult::Handled;
        };
        CommandExecutionResult::Action(action)
    }
}

#[cfg(test)]
mod tests {
    use super::action_for_kind;
    use crate::interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction};

    #[test]
    fn registered_kind_resolves_to_generic_preview_action() {
        assert!(matches!(
            action_for_kind("ledger"),
            Some(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::OpenPreview(kind)
            ))) if kind == "ledger"
        ));
    }

    #[test]
    fn unknown_kind_does_not_resolve() {
        assert!(action_for_kind("unknown").is_none());
        assert!(action_for_kind("carry").is_none());
    }
}
