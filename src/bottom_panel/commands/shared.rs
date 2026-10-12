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

/// Completions for a fixed set of values, each with its own description: the
/// list is where a user learns what the values mean, so no two entries share a
/// line of text.
pub(super) fn value_completions(
    arguments: &str,
    command: &str,
    candidates: &[(&str, &str)],
) -> Vec<CompletionEntry> {
    let query = arguments.trim();
    if query.contains(char::is_whitespace) {
        return Vec::new();
    }
    candidates
        .iter()
        .filter(|(candidate, _)| candidate.starts_with(query))
        .map(|(candidate, description)| {
            CompletionEntry::new(*candidate, *description)
                .with_insert_text(format!("{command} {candidate}"))
        })
        .collect()
}

/// Completions for the active form's editable fields. `describe` says what to
/// show beside each one, so a command can put the field's current setting there
/// rather than repeating its own name.
pub(super) fn field_completions(
    query: &str,
    context: &CommandCompletionContext<'_>,
    prefix: &str,
    describe: impl Fn(&str) -> String,
) -> Vec<CompletionEntry> {
    context
        .form_columns
        .iter()
        .filter(|field| field.starts_with(query))
        .map(|field| {
            CompletionEntry::new(field, describe(field))
                .with_insert_text(format!("{prefix}{field}"))
        })
        .collect()
}

/// The active form page's two spellings. The live form editor is stored under
/// the path the view was opened through; persisted rules are filed under the
/// physical profile, so a global table opened through any profile path shares
/// one rule set.
pub(super) struct FormPaths {
    pub raw: String,
    pub config: String,
}

/// The active form page's paths, or a message saying the command needs one.
pub(super) fn form_paths(
    context: &mut CommandExecutionContext<'_>,
    command: &str,
) -> Option<FormPaths> {
    let raw = match context.current_page {
        Page::Form(path) => path.to_string(),
        _ => {
            set_message(
                context,
                format!("The {command} command is only available on a form page."),
            );
            return None;
        }
    };
    if context
        .state
        .form_state_for_path_ref(&raw)
        .is_some_and(|form| form.is_search)
    {
        set_message(
            context,
            "Record and carry commands are disabled in search buffers.",
        );
        return None;
    }
    let config = context
        .state
        .form_state_for_path_ref(&raw)
        .map_or_else(|| raw.clone(), |form| form.navigation_path());
    Some(FormPaths { raw, config })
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
