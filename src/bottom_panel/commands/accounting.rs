use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::{
    interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction},
    pages::accounting::state::{AccountingAction as A, JournalFilter as J, ReportKind as R},
};
use tui_pages::CompletionEntry;

pub struct AccountingCommand;
pub static ACCOUNTING_COMMAND: AccountingCommand = AccountingCommand;

pub fn actions() -> Vec<(&'static str, &'static str, A)> {
    vec![
        ("actions", "Choose an accounting action", A::Menu),
        ("periods", "Select a period", A::Periods),
        ("new-period", "Create an accounting period", A::NewPeriod),
        (
            "journals",
            "Browse this period's journals",
            A::Journals(J::Period),
        ),
        (
            "unbalanced",
            "Browse unbalanced journals",
            A::Journals(J::Unbalanced),
        ),
        (
            "blocking-journals",
            "Browse all open journals through the period end",
            A::Journals(J::Blocking),
        ),
        (
            "trial-balance",
            "Open the trial balance",
            A::Report(R::Trial),
        ),
        ("book-balances", "Open book balances", A::Report(R::Book)),
        (
            "denomination-balances",
            "Open denomination balances",
            A::Report(R::Denomination),
        ),
        (
            "opening-balances",
            "Open opening balances and carry-forward checks",
            A::Report(R::Opening),
        ),
        ("close", "Review period closing", A::Close),
        ("reopen", "Reopen a closed period", A::Reopen),
        ("approve", "Approve the profile permanently", A::Approve),
        ("refresh", "Refresh accounting data", A::Refresh),
    ]
}

fn parse(arguments: &str) -> Result<A, String> {
    if arguments.trim().is_empty() {
        return Ok(A::Open(None));
    }
    let args = super::shared::parse_arguments(arguments, || {
        "Usage: accounting [open PROFILE | actions]".into()
    })?;
    match args.as_slice() {
        [open, profile] if open == "open" => Ok(A::Open(Some(profile.clone()))),
        [name] => actions()
            .into_iter()
            .find(|(candidate, _, _)| candidate == name)
            .map(|(_, _, action)| action)
            .ok_or_else(|| format!("Unknown accounting action: {name}")),
        _ => Err("Usage: accounting [open PROFILE | actions]".into()),
    }
}

impl ContextualCommand for AccountingCommand {
    fn name(&self) -> &'static str {
        "accounting"
    }
    fn description(&self) -> &'static str {
        "Open accounting periods for the current profile"
    }
    fn arguments(&self) -> CommandArguments {
        CommandArguments::Optional
    }
    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        if let Some(query) = arguments.strip_prefix("open ") {
            return context
                .profile_names
                .iter()
                .filter(|name| {
                    name.to_lowercase()
                        .starts_with(&query.trim().trim_matches('"').to_lowercase())
                })
                .map(|name| {
                    CompletionEntry::new(name, "Open profile accounting")
                        .with_insert_text(format!("accounting open {}", quote(name)))
                })
                .collect();
        }
        let query = arguments.trim();
        let mut values = actions()
            .into_iter()
            .map(|(name, description, _)| (name, description))
            .collect::<Vec<_>>();
        values.push(("open", "Open accounting for a named profile"));
        values
            .into_iter()
            .filter(|(name, _)| name.starts_with(query))
            .map(|(name, description)| {
                CompletionEntry::new(name, description)
                    .with_insert_text(format!("accounting {name}"))
            })
            .collect()
    }
    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        match parse(arguments) {
            Ok(action) => CommandExecutionResult::Action(ResolvedAction::Keybind(
                KeybindAction::CommandLine(KeybindActionCommand::Accounting(action)),
            )),
            Err(error) => {
                context.state.interaction.pending_command_message = Some(error);
                CommandExecutionResult::Handled
            }
        }
    }
}

fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accounting_command_preserves_quoted_profile_and_rejects_unknown_actions() {
        assert_eq!(
            parse("open \"Company A\"").unwrap(),
            A::Open(Some("Company A".into()))
        );
        assert_eq!(parse("").unwrap(), A::Open(None));
        assert_eq!(parse("close").unwrap(), A::Close);
        assert!(parse("delete").is_err());
        assert!(parse("open company extra").is_err());
    }
}
