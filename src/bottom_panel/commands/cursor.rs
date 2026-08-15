use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::config::form_navigation::{
    FormCursorColumnKeyword, FormCursorColumnPlacement, FormCursorRowKeyword,
    FormCursorRowPlacement, PersistTableCursorResult,
};
use crate::navigation::Page;
use tui_pages::CompletionEntry;

pub struct CursorCommand;
pub struct CursorColumnCommand;
pub struct CursorSaveCommand;

pub static CURSOR_COMMAND: CursorCommand = CursorCommand;
pub static CURSOR_COLUMN_COMMAND: CursorColumnCommand = CursorColumnCommand;
pub static CURSOR_SAVE_COMMAND: CursorSaveCommand = CursorSaveCommand;

const ROW_PLACEMENTS: [&str; 5] = [
    "default",
    "preserve",
    "first-editable",
    "first-empty",
    "field",
];
const COLUMN_PLACEMENTS: [&str; 4] = ["default", "preserve", "start", "end"];

impl ContextualCommand for CursorCommand {
    fn name(&self) -> &'static str {
        "cursor"
    }

    fn description(&self) -> &'static str {
        "Choose the destination field when changing form rows"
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
        let row = match parse_row(arguments, &context.state.form_navigation.cursor.row) {
            Ok(row) => row,
            Err(message) => {
                set_message(context, message);
                return CommandExecutionResult::Handled;
            }
        };
        if let FormCursorRowPlacement::Field { field } = &row {
            let field_is_editable = context
                .state
                .form_state_for_path_ref(path)
                .is_some_and(|form| {
                    form.fields.iter().enumerate().any(|(index, definition)| {
                        definition.data_key == *field
                            && !definition.is_computed
                            && !form.is_filter_locked_field(index)
                    })
                });
            if !field_is_editable {
                set_message(context, format!("Editable form field not found: {field}"));
                return CommandExecutionResult::Handled;
            }
        }

        context
            .state
            .form_navigation
            .set_row_for_table(path, row);
        apply_and_report(context, path);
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
        let Page::Form(path) = context.current_page else {
            set_message(
                context,
                "The cursor-column command is only available on a form page.",
            );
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
            .set_column_for_table(path, column);
        apply_and_report(context, path);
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

fn parse_row(
    arguments: &str,
    global: &FormCursorRowPlacement,
) -> Result<FormCursorRowPlacement, String> {
    let arguments = parse_arguments(arguments, cursor_usage)?;
    match arguments.as_slice() {
        [value] if value == "default" => Ok(global.clone()),
        [value] if value == "preserve" => Ok(FormCursorRowPlacement::Keyword(
            FormCursorRowKeyword::Preserve,
        )),
        [value] if value == "first-editable" => Ok(FormCursorRowPlacement::Keyword(
            FormCursorRowKeyword::FirstEditable,
        )),
        [value] if value == "first-empty" => Ok(FormCursorRowPlacement::Keyword(
            FormCursorRowKeyword::FirstEmpty,
        )),
        [value, field] if value == "field" && !field.is_empty() => {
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
    let arguments = parse_arguments(arguments, cursor_column_usage)?;
    let [value] = arguments.as_slice() else {
        return Err(cursor_column_usage());
    };
    match value.as_str() {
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
        value => value
            .parse::<usize>()
            .map(FormCursorColumnPlacement::Column)
            .map_err(|_| cursor_column_usage()),
    }
}

fn parse_arguments(
    arguments: &str,
    usage: fn() -> String,
) -> Result<Vec<String>, String> {
    tui_pages::canvas::parse_command_args(arguments).map_err(|error| match error {
        tui_pages::canvas::CommandLineParseError::Empty => usage(),
        tui_pages::canvas::CommandLineParseError::UnterminatedQuote { quote } => {
            format!("Cursor command has an unterminated {quote} quote.")
        }
    })
}

fn cursor_usage() -> String {
    "Usage: cursor <default|preserve|first-editable|first-empty|field FIELD>".to_string()
}

fn cursor_column_usage() -> String {
    "Usage: cursor-column <default|preserve|start|end|COLUMN>".to_string()
}

fn cursor_completions(
    arguments: &str,
    context: &CommandCompletionContext<'_>,
) -> Vec<CompletionEntry> {
    let tokens = arguments.split_whitespace().collect::<Vec<_>>();
    let at_new_token = arguments.chars().last().is_some_and(char::is_whitespace);
    match tokens.as_slice() {
        [] => value_completions(arguments, "cursor", &ROW_PLACEMENTS),
        [_] if !at_new_token => value_completions(arguments, "cursor", &ROW_PLACEMENTS),
        [value] if *value == "field" && at_new_token => {
            field_completions("", context, "cursor field ")
        }
        [value, field] if *value == "field" && !at_new_token => {
            field_completions(field, context, "cursor field ")
        }
        _ => Vec::new(),
    }
}

fn value_completions(
    arguments: &str,
    command: &str,
    candidates: &[&str],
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
            CompletionEntry::new(candidate, "Form cursor behavior")
                .with_insert_text(format!("{command} {candidate}"))
        })
        .collect()
}

fn field_completions(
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

fn apply_and_report(context: &mut CommandExecutionContext<'_>, path: &str) {
    let location = crate::pages::forms::cursor::apply_navigation_cursor(context.state, path);
    let policy = context.state.form_navigation.cursor_for_table(path);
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
            "Cursor behavior for {path}: row {} / column {}; {suffix}. Use :cursor-save to persist it.",
            policy.row.description(),
            policy.column.description()
        ),
    );
}

fn set_message(context: &mut CommandExecutionContext<'_>, message: impl Into<String>) {
    context.state.interaction.pending_command_message = Some(message.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_field() {
        assert_eq!(
            parse_row("field document_number", &FormCursorRowPlacement::default()).unwrap(),
            FormCursorRowPlacement::Field {
                field: "document_number".to_string()
            }
        );
    }

    #[test]
    fn row_default_uses_the_global_row_placement() {
        let global = FormCursorRowPlacement::Keyword(FormCursorRowKeyword::FirstEditable);
        assert_eq!(parse_row("default", &global).unwrap(), global);
    }

    #[test]
    fn parses_numeric_column() {
        assert_eq!(
            parse_column("5", &FormCursorColumnPlacement::default()).unwrap(),
            FormCursorColumnPlacement::Column(5)
        );
    }

    #[test]
    fn column_default_uses_the_global_column_placement() {
        let global = FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End);
        assert_eq!(parse_column("default", &global).unwrap(), global);
    }
}
