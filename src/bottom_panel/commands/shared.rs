//! Argument parsing and completion shared by the form behaviour commands.

use super::{CommandCompletionContext, CommandExecutionContext};
use crate::navigation::Page;
use tui_pages::CompletionEntry;

pub(super) fn parse_arguments(
    arguments: &str,
    usage: fn() -> String,
) -> Result<Vec<String>, String> {
    tui_pages::canvas::parse_command_args(arguments).map_err(|error| match error {
        tui_pages::canvas::CommandLineParseError::Empty => usage(),
        tui_pages::canvas::CommandLineParseError::UnterminatedQuote { quote } => {
            format!("Command has an unterminated {quote} quote.")
        }
    })
}

pub(super) fn parse_single_argument(
    arguments: &str,
    usage: fn() -> String,
) -> Result<String, String> {
    let arguments = parse_arguments(arguments, usage)?;
    let [value] = arguments.as_slice() else {
        return Err(usage());
    };
    Ok(value.clone())
}

pub(super) fn value_completions(
    arguments: &str,
    command: &str,
    candidates: &[&str],
    description: &'static str,
) -> Vec<CompletionEntry> {
    let query = arguments.trim();
    if query.contains(char::is_whitespace) {
        return Vec::new();
    }
    candidates
        .iter()
        .copied()
        .filter(|candidate| candidate.starts_with(query))
        .map(|candidate| {
            CompletionEntry::new(candidate, description)
                .with_insert_text(format!("{command} {candidate}"))
        })
        .collect()
}

pub(super) fn field_completions(
    query: &str,
    context: &CommandCompletionContext<'_>,
    prefix: &str,
) -> Vec<CompletionEntry> {
    context
        .form_columns
        .iter()
        .filter(|field| field.starts_with(query))
        .map(|field| {
            CompletionEntry::new(field, "Editable form field")
                .with_insert_text(format!("{prefix}{field}"))
        })
        .collect()
}

/// The active form page's path, or a message saying the command needs one.
pub(super) fn form_path(context: &mut CommandExecutionContext<'_>, command: &str) -> Option<String> {
    match context.current_page {
        Page::Form(path) => Some(path.to_string()),
        _ => {
            set_message(
                context,
                format!("The {command} command is only available on a form page."),
            );
            None
        }
    }
}

pub(super) fn field_is_editable(
    context: &CommandExecutionContext<'_>,
    path: &str,
    field: &str,
) -> bool {
    context
        .state
        .form_state_for_path_ref(path)
        .is_some_and(|form| {
            form.fields.iter().enumerate().any(|(index, definition)| {
                definition.data_key == field
                    && !definition.is_computed
                    && !form.is_filter_locked_field(index)
            })
        })
}

pub(super) fn set_message(context: &mut CommandExecutionContext<'_>, message: impl Into<String>) {
    context.state.interaction.pending_command_message = Some(message.into());
}
