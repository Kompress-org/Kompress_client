pub mod accounting;
pub mod carry;
mod cursor;
mod exchange_rates;
mod preview;
mod profile;
mod server;
mod shared;
mod system_tables;
pub mod theme;

use crate::interaction::action::ResolvedAction;
use crate::interaction::actions;
use crate::navigation::Page;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use common::carry::CarryRuleKind;
use std::collections::BTreeMap;
use tui_pages::{CommandRegistry, CompletionEntry};

pub struct CommandCompletionContext<'a> {
    pub theme_names: &'a [String],
    pub profile_names: &'a [String],
    pub form_columns: &'a [String],
    /// New-row rules for the active form table, so `:carry` can show what each
    /// field is already set to. Owned rather than borrowed: the completion list
    /// is built while the command input is being written to.
    pub carry_rules: BTreeMap<String, CarryRuleKind>,
}

pub struct CommandExecutionContext<'a> {
    pub state: &'a mut AppState,
    pub grpc: &'a mut GrpcClient,
    pub current_page: &'a Page,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandExecutionResult {
    NotHandled,
    Incomplete,
    Handled,
    Action(ResolvedAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandArguments {
    None,
    /// Runs with or without arguments.
    Optional,
    Required,
}

pub trait ContextualCommand: Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn completion_description(&self) -> String {
        self.description().to_string()
    }
    fn arguments(&self) -> CommandArguments;
    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry>;
    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult;
}

static COMMANDS: &[&dyn ContextualCommand] = &[
    &accounting::ACCOUNTING_COMMAND,
    &cursor::CURSOR_COMMAND,
    &cursor::CURSOR_COLUMN_COMMAND,
    &cursor::CURSOR_SAVE_COMMAND,
    &carry::CARRY_COMMAND,
    &carry::CARRY_RESET_COMMAND,
    &exchange_rates::EXCHANGE_RATES_COMMAND,
    &server::MODULES_COMMAND,
    &server::TABLE_SETTINGS_COMMAND,
    &server::ERRORS_COMMAND,
    &server::ERROR_ACCESS_COMMAND,
    &profile::PROFILE_COMMAND,
    &preview::PREVIEW_COMMAND,
    &system_tables::SYSTEM_TABLES_COMMAND,
    &theme::THEME_COMMAND,
];

pub fn completions(
    input: &str,
    action_commands: &CommandRegistry<ResolvedAction>,
    context: &CommandCompletionContext<'_>,
) -> Vec<CompletionEntry> {
    let input = input.trim_start();
    if input.contains(char::is_whitespace) {
        if let Some((command, arguments)) = contextual_command(input) {
            return command.complete(arguments, context);
        }
    }

    let action_registry = actions::action_registry();
    let mut entries = action_commands
        .completions(input)
        .into_iter()
        .map(|hint| {
            let description = action_commands
                .match_action(&hint.alias)
                .and_then(|action| {
                    action_registry
                        .entries()
                        .iter()
                        .find(|entry| entry.action == action)
                        .map(|entry| entry.description.to_string())
                })
                .unwrap_or_else(|| hint.action_name.replace('_', " "));
            CompletionEntry::new(hint.alias, description)
        })
        .collect::<Vec<_>>();

    for command in COMMANDS {
        if input.is_empty() || command.name().starts_with(input) {
            entries.push(CompletionEntry::new(command.name(), command.completion_description()));
        }
    }
    entries.sort_by(|left, right| left.value.cmp(&right.value));
    entries
}

pub fn execute(input: &str, context: &mut CommandExecutionContext<'_>) -> CommandExecutionResult {
    if let Some((command, arguments)) = contextual_command(input.trim()) {
        if command.arguments() == CommandArguments::Required && arguments.is_empty() {
            return CommandExecutionResult::Incomplete;
        }
        return command.execute(arguments, context);
    }
    if let Some(action) = named_version_action(input) {
        return CommandExecutionResult::Action(action);
    }
    if execute_form_row_command(input, context) {
        return CommandExecutionResult::Handled;
    }
    CommandExecutionResult::NotHandled
}

fn contextual_command(input: &str) -> Option<(&'static dyn ContextualCommand, &str)> {
    let command_end = input.find(char::is_whitespace).unwrap_or(input.len());
    let name = &input[..command_end];
    COMMANDS
        .iter()
        .copied()
        .find(|command| command.name() == name)
        .map(|command| (command, input[command_end..].trim_start()))
}

fn single_argument(arguments: &str) -> Option<&str> {
    let mut parts = arguments.split_whitespace();
    let argument = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    Some(argument)
}

fn named_version_action(input: &str) -> Option<ResolvedAction> {
    use crate::interaction::action::KeybindAction;
    let (command, name) = input.trim().split_once(char::is_whitespace)?;
    matches!(command, "save-version" | "save_version")
        .then(|| ResolvedAction::Keybind(KeybindAction::SaveVersion(Some(name.trim().to_owned()))))
}

fn execute_form_row_command(input: &str, context: &mut CommandExecutionContext<'_>) -> bool {
    let Some(record_id) = kompress_app::picker_query::parse_form_row_command(input, true) else {
        return false;
    };
    let Page::Form(path) = context.current_page else {
        return false;
    };

    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            crate::pages::forms::picker::load_selected_record(
                context.state,
                context.grpc,
                path,
                record_id,
            ),
        )
    });
    context.state.interaction.command_message = match result {
        Ok(message) => message,
        Err(error) => format!("Failed to load row {}: {}", record_id, error),
    };
    true
}

#[cfg(test)]
mod tests {
    use super::{BTreeMap, CommandCompletionContext, completions};
    use crate::interaction::command_registry;

    #[test]
    fn named_version_command_keeps_spaces_and_leaves_the_shortcut_to_the_registry() {
        use crate::interaction::action::{KeybindAction, ResolvedAction};
        assert_eq!(super::named_version_action("save-version   Customer approved  "),
            Some(ResolvedAction::Keybind(KeybindAction::SaveVersion(Some("Customer approved".into())))));
        assert_eq!(super::named_version_action("save-version"), None);
        assert_eq!(super::named_version_action("save Customer approved"), None);
    }

    fn context<'a>(themes: &'a [String], profiles: &'a [String]) -> CommandCompletionContext<'a> {
        CommandCompletionContext {
            theme_names: themes,
            profile_names: profiles,
            form_columns: &[],
            carry_rules: BTreeMap::new(),
        }
    }

    #[test]
    fn contextual_and_action_commands_share_the_initial_list() {
        let themes = vec!["gruvbox".to_string()];
        let profiles = vec!["finance".to_string()];
        let entries = completions(
            "",
            &command_registry::system_defaults(),
            &context(&themes, &profiles),
        );

        assert!(entries.iter().any(|entry| entry.value == "bd"));
        assert!(entries.iter().any(|entry| entry.value == "preview"));
        assert!(entries.iter().any(|entry| entry.value == "profile"));
        assert!(entries.iter().any(|entry| entry.value == "theme"));
        assert!(entries.iter().any(|entry| entry.value == "cursor"));
        assert!(entries.iter().any(|entry| entry.value == "cursor-column"));
        assert!(entries.iter().any(|entry| entry.value == "cursor-save"));
        assert!(entries.iter().any(|entry| entry.value == "carry"));
        assert!(entries.iter().any(|entry| entry.value == "carry-reset"));
        assert!(entries.iter().any(|entry| entry.value == "exchange-rates"));
        for name in ["modules", "table-settings", "errors", "error-access"] {
            assert!(entries.iter().any(|entry| entry.value == name));
        }
    }

    #[test]
    fn exact_command_names_keep_command_completions_until_whitespace() {
        let registry = command_registry::system_defaults();
        let context = context(&[], &[]);

        for command in super::COMMANDS {
            let entries = completions(command.name(), &registry, &context);

            assert!(entries.iter().any(|entry| entry.value == command.name()));
            assert!(
                entries
                    .iter()
                    .all(|entry| entry.insert_text.starts_with(command.name()))
            );
        }
    }

    #[test]
    fn whitespace_after_command_name_starts_argument_completions() {
        let themes = vec!["gruvbox".to_string()];
        let columns = vec!["amount".to_string()];
        let mut context = context(&themes, &[]);
        context.form_columns = &columns;
        let registry = command_registry::system_defaults();

        for (input, value, insert_text) in [
            ("theme ", "gruvbox", "theme gruvbox"),
            ("carry ", "amount", "carry amount"),
        ] {
            let entries = completions(input, &registry, &context);

            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].value, value);
            assert_eq!(entries[0].insert_text, insert_text);
        }
    }

    #[test]
    fn contextual_command_owns_its_argument_completions() {
        let themes = vec!["gruvbox".to_string()];
        let profiles = vec!["finance".to_string(), "sales".to_string()];
        let entries = completions(
            "profile fi",
            &command_registry::system_defaults(),
            &context(&themes, &profiles),
        );

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "finance");
        assert_eq!(entries[0].insert_text, "profile finance");
    }

    #[test]
    fn preview_command_completes_registered_provider_kinds() {
        let entries = completions(
            "preview led",
            &command_registry::system_defaults(),
            &context(&[], &[]),
        );

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "ledger");
        assert_eq!(entries[0].insert_text, "preview ledger");
    }
}
