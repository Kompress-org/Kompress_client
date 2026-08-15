use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::config::form_navigation::{
    FormCursorPlacement, FormCursorPolicy, FormCursorStrategy, PersistTableCursorResult,
};
use crate::navigation::Page;
use tui_pages::CompletionEntry;

pub struct CursorCommand;
pub struct CursorSaveCommand;

pub static CURSOR_COMMAND: CursorCommand = CursorCommand;
pub static CURSOR_SAVE_COMMAND: CursorSaveCommand = CursorSaveCommand;

const STRATEGIES: [&str; 5] = [
    "default",
    "preserve_field",
    "first_editable",
    "first_empty_editable",
    "field",
];
const PLACEMENTS: [&str; 3] = ["start", "end", "preserve_column"];

impl ContextualCommand for CursorCommand {
    fn name(&self) -> &'static str {
        "cursor"
    }

    fn description(&self) -> &'static str {
        "Change cursor behavior for the active form table"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Required
    }

    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        cursor_completions(arguments, context)
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let Page::Form(path) = context.current_page else {
            set_message(context, "The cursor command is only available on a form page.");
            return CommandExecutionResult::Handled;
        };
        let current = context.state.form_navigation.cursor_for_table(path);
        let global = &context.state.form_navigation.cursor;
        let policy = match parse_policy(arguments, current, global) {
            Ok(policy) => policy,
            Err(message) => {
                set_message(context, message);
                return CommandExecutionResult::Handled;
            }
        };
        if let Some(column) = policy.column.as_deref() {
            let column_is_editable = context
                .state
                .form_state_for_path_ref(path)
                .is_some_and(|form| {
                    form.fields.iter().enumerate().any(|(index, field)| {
                        field.data_key == column
                            && !field.is_computed
                            && !form.is_filter_locked_field(index)
                    })
                });
            if !column_is_editable {
                set_message(
                    context,
                    format!("Editable form column not found: {column}"),
                );
                return CommandExecutionResult::Handled;
            }
        }

        context
            .state
            .form_navigation
            .set_cursor_for_table(path, policy.clone());
        let location = crate::pages::forms::cursor::apply_navigation_cursor(context.state, path);
        let suffix = location.map_or_else(
            || "no editable field is available".to_string(),
            |location| {
                format!(
                    "cursor moved to field {} column {}",
                    location.field_index + 1,
                    location.column
                )
            },
        );
        set_message(
            context,
            format!(
                "Cursor behavior for {path}: {} / {}; {suffix}. Use :cursor-save to persist it.",
                policy.strategy.as_str(),
                policy.placement.as_str()
            ),
        );
        CommandExecutionResult::Handled
    }
}

impl ContextualCommand for CursorSaveCommand {
    fn name(&self) -> &'static str {
        "cursor-save"
    }

    fn description(&self) -> &'static str {
        "Persist the active form table's cursor behavior"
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
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        if !arguments.trim().is_empty() {
            set_message(context, "Usage: cursor-save");
            return CommandExecutionResult::Handled;
        }
        let Page::Form(path) = context.current_page else {
            set_message(context, "The cursor-save command is only available on a form page.");
            return CommandExecutionResult::Handled;
        };
        let config_path = context.state.client_paths.form_navigation_file();
        let result = context
            .state
            .form_navigation
            .persist_table_cursor(&config_path, path);
        let message = match result {
            Ok(PersistTableCursorResult::UnchangedDefault) => {
                format!("Cursor behavior for {path} is the global default; nothing was written.")
            }
            Ok(PersistTableCursorResult::UnchangedOverride) => {
                format!("Cursor behavior for {path} is already saved.")
            }
            Ok(PersistTableCursorResult::RemovedOverride) => {
                format!("Removed the cursor override for {path}; the global default now applies.")
            }
            Ok(PersistTableCursorResult::SavedOverride) => {
                format!("Saved cursor behavior for {path} to {}.", config_path.display())
            }
            Err(error) => format!("Failed to save cursor behavior for {path}: {error:#}"),
        };
        set_message(context, message);
        CommandExecutionResult::Handled
    }
}

fn parse_policy(
    arguments: &str,
    current: &FormCursorPolicy,
    global: &FormCursorPolicy,
) -> Result<FormCursorPolicy, String> {
    let arguments = tui_pages::canvas::parse_command_args(arguments).map_err(|error| match error {
        tui_pages::canvas::CommandLineParseError::Empty => usage(),
        tui_pages::canvas::CommandLineParseError::UnterminatedQuote { quote } => {
            format!("Cursor command has an unterminated {quote} quote.")
        }
    })?;
    if arguments.first().is_some_and(|value| value == "default") {
        return if arguments.len() == 1 {
            Ok(global.clone())
        } else {
            Err(usage())
        };
    }
    let Some(strategy) = arguments.first().and_then(|value| parse_strategy(value)) else {
        return Err(usage());
    };

    let (column, placement_argument) = if strategy == FormCursorStrategy::Field {
        let Some(column) = arguments.get(1).filter(|column| !column.is_empty()) else {
            return Err(usage());
        };
        if arguments.len() > 3 {
            return Err(usage());
        }
        (Some(column.clone()), arguments.get(2))
    } else {
        if arguments.len() > 2 {
            return Err(usage());
        }
        (None, arguments.get(1))
    };
    let placement = placement_argument
        .map(|value| parse_placement(value).ok_or_else(usage))
        .transpose()?
        .unwrap_or(current.placement);

    Ok(FormCursorPolicy {
        strategy,
        placement,
        column,
    })
}

fn parse_strategy(value: &str) -> Option<FormCursorStrategy> {
    match value {
        "preserve_field" => Some(FormCursorStrategy::PreserveField),
        "first_editable" => Some(FormCursorStrategy::FirstEditable),
        "first_empty_editable" => Some(FormCursorStrategy::FirstEmptyEditable),
        "field" => Some(FormCursorStrategy::Field),
        _ => None,
    }
}

fn parse_placement(value: &str) -> Option<FormCursorPlacement> {
    match value {
        "start" => Some(FormCursorPlacement::Start),
        "end" => Some(FormCursorPlacement::End),
        "preserve_column" => Some(FormCursorPlacement::PreserveColumn),
        _ => None,
    }
}

fn usage() -> String {
    concat!(
        "Usage: cursor default, cursor ",
        "<preserve_field|first_editable|first_empty_editable> ",
        "[start|end|preserve_column], or cursor field <column> [placement]"
    )
    .to_string()
}

fn cursor_completions(
    arguments: &str,
    context: &CommandCompletionContext<'_>,
) -> Vec<CompletionEntry> {
    let tokens = arguments.split_whitespace().collect::<Vec<_>>();
    let at_new_token = arguments.chars().last().is_some_and(char::is_whitespace);
    let (candidates, query, prefix): (Vec<&str>, &str, String) = match tokens.as_slice() {
        [] => (STRATEGIES.to_vec(), "", "cursor ".to_string()),
        [strategy] if !at_new_token => (STRATEGIES.to_vec(), strategy, "cursor ".to_string()),
        ["field"] if at_new_token => (
            context.form_columns.iter().map(String::as_str).collect(),
            "",
            "cursor field ".to_string(),
        ),
        ["field", column] if !at_new_token => (
            context.form_columns.iter().map(String::as_str).collect(),
            column,
            "cursor field ".to_string(),
        ),
        ["field", column] if at_new_token => (
            PLACEMENTS.to_vec(),
            "",
            format!("cursor field {column} "),
        ),
        ["field", column, placement] if !at_new_token => (
            PLACEMENTS.to_vec(),
            placement,
            format!("cursor field {column} "),
        ),
        [strategy]
            if at_new_token
                && parse_strategy(strategy).is_some()
                && parse_strategy(strategy) != Some(FormCursorStrategy::Field) =>
        {
            (PLACEMENTS.to_vec(), "", format!("cursor {strategy} "))
        }
        [strategy, placement]
            if !at_new_token
                && parse_strategy(strategy).is_some()
                && parse_strategy(strategy) != Some(FormCursorStrategy::Field) =>
        {
            (PLACEMENTS.to_vec(), placement, format!("cursor {strategy} "))
        }
        _ => return Vec::new(),
    };

    candidates
        .into_iter()
        .filter(|candidate| candidate.starts_with(query))
        .map(|candidate| {
            CompletionEntry::new(candidate, "Form cursor behavior")
                .with_insert_text(format!("{prefix}{candidate}"))
        })
        .collect()
}

fn set_message(context: &mut CommandExecutionContext<'_>, message: impl Into<String>) {
    context.state.interaction.pending_command_message = Some(message.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_field_with_end_placement() {
        let default = FormCursorPolicy::default();
        let policy = parse_policy("field document_number end", &default, &default).unwrap();
        assert_eq!(policy.strategy, FormCursorStrategy::Field);
        assert_eq!(policy.column.as_deref(), Some("document_number"));
        assert_eq!(policy.placement, FormCursorPlacement::End);
    }

    #[test]
    fn changing_only_strategy_preserves_current_placement() {
        let current = FormCursorPolicy {
            placement: FormCursorPlacement::End,
            ..FormCursorPolicy::default()
        };
        let policy = parse_policy(
            "first_empty_editable",
            &current,
            &FormCursorPolicy::default(),
        )
        .unwrap();
        assert_eq!(policy.strategy, FormCursorStrategy::FirstEmptyEditable);
        assert_eq!(policy.placement, FormCursorPlacement::End);
    }

    #[test]
    fn default_uses_the_global_policy() {
        let global = FormCursorPolicy {
            strategy: FormCursorStrategy::FirstEditable,
            placement: FormCursorPlacement::Start,
            column: None,
        };
        assert_eq!(
            parse_policy("default", &FormCursorPolicy::default(), &global).unwrap(),
            global
        );
    }
}
