//! Where the cursor lands when a form row changes.

use super::shared::{
    FormPaths, field_completions, field_is_editable, form_paths, parse_arguments,
    parse_single_argument, set_message, value_completions,
};
use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::config::form_navigation::{
    FormCursorColumnKeyword, FormCursorColumnPlacement, FormCursorRowKeyword,
    FormCursorRowPlacement, PersistTableResult,
};
use tui_pages::CompletionEntry;

pub struct CursorCommand;
pub struct CursorColumnCommand;
pub struct CursorSaveCommand;

pub static CURSOR_COMMAND: CursorCommand = CursorCommand;
pub static CURSOR_COLUMN_COMMAND: CursorColumnCommand = CursorColumnCommand;
pub static CURSOR_SAVE_COMMAND: CursorSaveCommand = CursorSaveCommand;

const ROW_PLACEMENTS: [(&str, &str); 5] = [
    ("default", "whatever the form falls back to"),
    ("preserve", "the field the cursor was already on"),
    ("start", "the first editable field"),
    ("end", "the last editable field"),
    ("field", "a field you name"),
];
const COLUMN_PLACEMENTS: [(&str, &str); 4] = [
    ("default", "whatever the form falls back to"),
    ("preserve", "the column the cursor was already on"),
    ("start", "the first character of the field"),
    ("end", "the last character of the field"),
];

/// Cursor commands describe fields by name only; the interesting text is on the
/// placements.
fn editable_field(_field: &str) -> String {
    "Editable form field".to_string()
}

impl ContextualCommand for CursorCommand {
    fn name(&self) -> &'static str {
        "cursor"
    }

    fn description(&self) -> &'static str {
        "Choose the field the cursor lands on when changing form rows"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Required
    }

    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        let tokens = arguments.split_whitespace().collect::<Vec<_>>();
        let at_new_token = arguments.chars().last().is_some_and(char::is_whitespace);
        match tokens.as_slice() {
            [] => value_completions(arguments, "cursor", &ROW_PLACEMENTS),
            [_] if !at_new_token => value_completions(arguments, "cursor", &ROW_PLACEMENTS),
            [keyword] if *keyword == "field" => {
                field_completions("", context, "cursor field ", editable_field)
            }
            [keyword, field] if *keyword == "field" && !at_new_token => {
                field_completions(field, context, "cursor field ", editable_field)
            }
            _ => Vec::new(),
        }
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let Some(paths) = form_paths(context, "cursor") else {
            return CommandExecutionResult::Handled;
        };
        let row = match parse_row(arguments, &context.state.form_navigation.cursor.row) {
            Ok(row) => row,
            Err(message) => {
                set_message(context, message);
                return CommandExecutionResult::Handled;
            }
        };
        if let FormCursorRowPlacement::Field { field } = &row
            && !field_is_editable(context, &paths.raw, field)
        {
            set_message(context, format!("Editable form field not found: {field}"));
            return CommandExecutionResult::Handled;
        }
        context
            .state
            .form_navigation
            .set_row_for_table(&paths.config, row);
        apply_and_report(context, &paths);
        CommandExecutionResult::Handled
    }
}

impl ContextualCommand for CursorColumnCommand {
    fn name(&self) -> &'static str {
        "cursor-column"
    }

    fn description(&self) -> &'static str {
        "Choose the character column within the destination form field"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Required
    }

    fn complete(
        &self,
        arguments: &str,
        _context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        value_completions(arguments, "cursor-column", &COLUMN_PLACEMENTS)
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let Some(paths) = form_paths(context, "cursor-column") else {
            return CommandExecutionResult::Handled;
        };
        let column = match parse_column(arguments, &context.state.form_navigation.cursor.column) {
            Ok(column) => column,
            Err(message) => {
                set_message(context, message);
                return CommandExecutionResult::Handled;
            }
        };
        context
            .state
            .form_navigation
            .set_column_for_table(&paths.config, column);
        apply_and_report(context, &paths);
        CommandExecutionResult::Handled
    }
}

impl ContextualCommand for CursorSaveCommand {
    fn name(&self) -> &'static str {
        "cursor-save"
    }

    fn description(&self) -> &'static str {
        "Persist the active form table's cursor placement"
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
        let Some(paths) = form_paths(context, "cursor-save") else {
            return CommandExecutionResult::Handled;
        };
        let config_path = context.state.client_paths.form_navigation_file();
        let message = match context
            .state
            .form_navigation
            .persist_table_cursor(&config_path, &paths.config)
        {
            Ok(PersistTableResult::UnchangedDefault) => {
                format!(
                    "Cursor for {} is the global default; nothing was written.",
                    paths.config
                )
            }
            Ok(PersistTableResult::UnchangedOverride) => {
                format!("Cursor for {} is already saved.", paths.config)
            }
            Ok(PersistTableResult::RemovedOverride) => {
                format!(
                    "Removed the cursor override for {}; the global default now applies.",
                    paths.config
                )
            }
            Ok(PersistTableResult::SavedOverride) => {
                format!(
                    "Saved cursor for {} to {}.",
                    paths.config,
                    config_path.display()
                )
            }
            Err(error) => {
                format!("Failed to save cursor for {}: {error:#}", paths.config)
            }
        };
        set_message(context, message);
        CommandExecutionResult::Handled
    }
}

fn parse_row(
    arguments: &str,
    global: &FormCursorRowPlacement,
) -> Result<FormCursorRowPlacement, String> {
    let arguments = parse_arguments(arguments, cursor_usage)?;
    match arguments.as_slice() {
        [keyword] if keyword == "default" => Ok(global.clone()),
        [keyword] if keyword == "preserve" => Ok(FormCursorRowPlacement::Keyword(
            FormCursorRowKeyword::Preserve,
        )),
        [keyword] if keyword == "start" => {
            Ok(FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start))
        }
        [keyword] if keyword == "end" => {
            Ok(FormCursorRowPlacement::Keyword(FormCursorRowKeyword::End))
        }
        [keyword, field] if keyword == "field" && !field.is_empty() => {
            Ok(FormCursorRowPlacement::Field {
                field: field.clone(),
            })
        }
        _ => Err(cursor_usage()),
    }
}

fn parse_column(
    arguments: &str,
    global: &FormCursorColumnPlacement,
) -> Result<FormCursorColumnPlacement, String> {
    match parse_single_argument(arguments, cursor_column_usage)?.as_str() {
        "default" => Ok(global.clone()),
        "preserve" => Ok(FormCursorColumnPlacement::Keyword(
            FormCursorColumnKeyword::Preserve,
        )),
        "start" => Ok(FormCursorColumnPlacement::Keyword(
            FormCursorColumnKeyword::Start,
        )),
        "end" => Ok(FormCursorColumnPlacement::Keyword(
            FormCursorColumnKeyword::End,
        )),
        column => column
            .parse::<usize>()
            .map(FormCursorColumnPlacement::Column)
            .map_err(|_| cursor_column_usage()),
    }
}

fn cursor_usage() -> String {
    "Usage: cursor <default|preserve|start|end|field FIELD>".to_string()
}

fn cursor_column_usage() -> String {
    "Usage: cursor-column <default|preserve|start|end|COLUMN>".to_string()
}

fn apply_and_report(context: &mut CommandExecutionContext<'_>, paths: &FormPaths) {
    let location = crate::pages::forms::cursor::apply_navigation_cursor(context.state, &paths.raw);
    let policy = context
        .state
        .form_navigation
        .cursor_for_table(&paths.config);
    let (row, column) = (policy.row.description(), policy.column.description());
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
            "Cursor for {}: row {row} / column {column}; {suffix}. Use :cursor-save to persist it.",
            paths.config
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_parses_its_keywords_and_a_named_field() {
        assert_eq!(
            parse_row("end", &FormCursorRowPlacement::default()).unwrap(),
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::End)
        );
        assert_eq!(
            parse_row("field document_number", &FormCursorRowPlacement::default()).unwrap(),
            FormCursorRowPlacement::Field {
                field: "document_number".to_string()
            }
        );
        assert!(parse_row("first-empty", &FormCursorRowPlacement::default()).is_err());
    }

    #[test]
    fn default_falls_back_to_the_global_placement() {
        let row = FormCursorRowPlacement::Keyword(FormCursorRowKeyword::End);
        assert_eq!(parse_row("default", &row).unwrap(), row);

        let column = FormCursorColumnPlacement::Column(5);
        assert_eq!(parse_column("default", &column).unwrap(), column);
    }

    #[test]
    fn column_parses_keywords_and_a_number() {
        assert_eq!(
            parse_column("end", &FormCursorColumnPlacement::default()).unwrap(),
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End)
        );
        assert_eq!(
            parse_column("5", &FormCursorColumnPlacement::default()).unwrap(),
            FormCursorColumnPlacement::Column(5)
        );
    }
}
