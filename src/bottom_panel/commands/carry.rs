//! What each form field is filled with when a new row appears.

use super::shared::{
    field_completions, field_is_editable, form_paths, parse_arguments, set_message,
    value_completions, FormPaths,
};
use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::config::form_navigation::{FieldBehaviour, PersistTableResult};
use crate::pages::forms::carry_preview::{CarryDraft, DraftRule};
use crate::state::app::state::AppState;
use tui_pages::CompletionEntry;

/// Keep the carry preview in step with the command bar.
///
/// Called on every keystroke, so the pane opens the moment the user starts a
/// carry command and follows the rule while it is still being typed. Backing
/// the command out again -- down to `carr`, or to nothing -- shuts it, unless a
/// carry command has already been run on this form.
pub fn sync_preview(state: &mut AppState) {
    let text = state
        .interaction
        .command_input
        .text()
        .trim_start()
        .to_string();
    // `carry-save` and `carry-reset` are their own commands and change nothing
    // about the next row on their own.
    let arguments = text
        .strip_prefix("carry")
        .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
    let (Some(arguments), Some(path)) = (arguments, current_form_path(state)) else {
        state.carry_preview.abandon_typing();
        return;
    };
    let draft = parse_draft(arguments);
    state.carry_preview.arm_typing(path);
    state.carry_preview.set_draft(draft);
}

/// The command bar is gone. A preview that was only showing what was being
/// typed goes with it; one a carry command opened stays.
pub fn forget_draft(state: &mut AppState) {
    state.carry_preview.abandon_typing();
}

fn current_form_path(state: &AppState) -> Option<String> {
    let profile = state.current_view_profile_name.as_deref()?;
    let table = state.current_view_table_name.as_deref()?;
    Some(format!("{profile}/{table}"))
}

/// What the arguments typed so far would do, as far as they go. A rule that is
/// not a rule yet -- half a word, or nothing at all -- leaves the field marked
/// and the row unchanged rather than guessing.
fn parse_draft(arguments: &str) -> Option<CarryDraft> {
    let tokens = arguments.split_whitespace().collect::<Vec<_>>();
    let field = tokens.first()?;
    let rule = match tokens.get(1) {
        None => DraftRule::Pending,
        Some(&"default") => DraftRule::Cleared,
        Some(rule) => FieldBehaviour::parse(rule).map_or(DraftRule::Pending, DraftRule::Set),
    };
    Some(CarryDraft {
        field: (*field).to_string(),
        rule,
    })
}

pub struct CarryCommand;
pub struct CarrySaveCommand;
pub struct CarryResetCommand;

pub static CARRY_COMMAND: CarryCommand = CarryCommand;
pub static CARRY_SAVE_COMMAND: CarrySaveCommand = CarrySaveCommand;
pub static CARRY_RESET_COMMAND: CarryResetCommand = CarryResetCommand;

impl ContextualCommand for CarryCommand {
    fn name(&self) -> &'static str {
        "carry"
    }

    fn description(&self) -> &'static str {
        "Choose what a form field is filled with on a new row"
    }

    /// No arguments lists the table's rules rather than complaining, so the
    /// command answers "what does this form do?" as well as changing it.
    fn arguments(&self) -> CommandArguments {
        CommandArguments::Optional
    }

    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        let tokens = arguments.split_whitespace().collect::<Vec<_>>();
        let at_new_token = arguments.chars().last().is_some_and(char::is_whitespace);
        let describe = |field: &str| {
            context
                .carry_rules
                .get(field)
                .map_or_else(|| "not set".to_string(), |rule| rule.as_str().to_string())
        };
        match tokens.as_slice() {
            [] => field_completions("", context, "carry ", describe),
            [field] if !at_new_token => field_completions(field, context, "carry ", describe),
            [field] => value_completions("", &format!("carry {field}"), &rules()),
            [field, rule] if !at_new_token => {
                value_completions(rule, &format!("carry {field}"), &rules())
            }
            _ => Vec::new(),
        }
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let Some(paths) = form_paths(context, "carry") else {
            return CommandExecutionResult::Handled;
        };
        if arguments.trim().is_empty() {
            let listing = list_rules(context, &paths.config);
            set_message(context, listing);
            // Asking what the form does is asking to see it, so the preview
            // stays after the command bar closes.
            context.state.carry_preview.arm_committed(&paths.raw);
            return CommandExecutionResult::Handled;
        }
        let (field, rule) = match parse_carry(arguments) {
            Ok(parsed) => parsed,
            Err(message) => {
                set_message(context, message);
                return CommandExecutionResult::Handled;
            }
        };
        if !field_is_editable(context, &paths.raw, &field) {
            set_message(context, format!("Editable form field not found: {field}"));
            return CommandExecutionResult::Handled;
        }
        context
            .state
            .form_navigation
            .set_field_for_table(&paths.config, &field, rule);
        sync_form_rules(context, &paths);
        // The rule is real now, so the preview stays until it is closed.
        context.state.carry_preview.arm_committed(&paths.raw);
        let description = rule.map_or("nothing", |rule| rule.as_str());
        set_message(
            context,
            format!("New rows fill {field} with: {description}. Use :carry-save to persist it."),
        );
        CommandExecutionResult::Handled
    }
}

impl ContextualCommand for CarrySaveCommand {
    fn name(&self) -> &'static str {
        "carry-save"
    }

    fn description(&self) -> &'static str {
        "Persist the active form table's new-row field rules"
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
            set_message(context, "Usage: carry-save");
            return CommandExecutionResult::Handled;
        }
        let Some(paths) = form_paths(context, "carry-save") else {
            return CommandExecutionResult::Handled;
        };
        let config_path = context.state.client_paths.form_navigation_file();
        let message = match context
            .state
            .form_navigation
            .persist_table_fields(&config_path, &paths.config)
        {
            Ok(PersistTableResult::UnchangedDefault) => {
                format!("No field rules for {}; nothing was written.", paths.config)
            }
            Ok(PersistTableResult::UnchangedOverride) => {
                format!("Field rules for {} are already saved.", paths.config)
            }
            Ok(PersistTableResult::RemovedOverride) => {
                format!("Removed the field rules for {}.", paths.config)
            }
            Ok(PersistTableResult::SavedOverride) => {
                format!(
                    "Saved field rules for {} to {}.",
                    paths.config,
                    config_path.display()
                )
            }
            Err(error) => {
                format!("Failed to save field rules for {}: {error:#}", paths.config)
            }
        };
        set_message(context, message);
        CommandExecutionResult::Handled
    }
}

impl ContextualCommand for CarryResetCommand {
    fn name(&self) -> &'static str {
        "carry-reset"
    }

    fn description(&self) -> &'static str {
        "Drop every new-row field rule on the active form table"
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
            set_message(context, "Usage: carry-reset");
            return CommandExecutionResult::Handled;
        }
        let Some(paths) = form_paths(context, "carry-reset") else {
            return CommandExecutionResult::Handled;
        };
        context
            .state
            .form_navigation
            .clear_fields_for_table(&paths.config);
        sync_form_rules(context, &paths);
        set_message(
            context,
            format!(
                "Cleared the field rules for {}. Use :carry-save to persist it.",
                paths.config
            ),
        );
        CommandExecutionResult::Handled
    }
}

/// Hand the edited rules to the live form, so the next new row uses them
/// whether or not they are ever saved.
fn sync_form_rules(context: &mut CommandExecutionContext<'_>, paths: &FormPaths) {
    let rules = context
        .state
        .form_navigation
        .fields_for_table(&paths.config)
        .clone();
    if let Some(form_state) = context.state.form_state_for_path(&paths.raw) {
        form_state.carry_rules = rules;
    }
}

/// What the table fills new rows with, as one line for the message area.
fn list_rules(context: &CommandExecutionContext<'_>, path: &str) -> String {
    let rules = context.state.form_navigation.fields_for_table(path);
    if rules.is_empty() {
        return format!("No new-row field rules for {path}.");
    }
    let listing = rules
        .iter()
        .map(|(field, rule)| format!("{field}: {}", rule.as_str()))
        .collect::<Vec<_>>()
        .join("  ");
    format!("{path} fills new rows — {listing}")
}

fn rules() -> Vec<(&'static str, &'static str)> {
    std::iter::once(("default", "whatever the table falls back to"))
        .chain(
            FieldBehaviour::ALL
                .iter()
                .map(|rule| (rule.as_str(), rule.description())),
        )
        .collect()
}

fn parse_carry(arguments: &str) -> Result<(String, Option<FieldBehaviour>), String> {
    let arguments = parse_arguments(arguments, carry_usage)?;
    let [field, rule] = arguments.as_slice() else {
        return Err(carry_usage());
    };
    if field.is_empty() {
        return Err(carry_usage());
    }
    if rule == "default" {
        return Ok((field.clone(), None));
    }
    let rule = FieldBehaviour::parse(rule).ok_or_else(carry_usage)?;
    Ok((field.clone(), Some(rule)))
}

fn carry_usage() -> String {
    format!(
        "Usage: carry FIELD <default|{}>",
        FieldBehaviour::ALL
            .iter()
            .map(FieldBehaviour::as_str)
            .collect::<Vec<_>>()
            .join("|")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carry_parses_a_field_and_a_rule() {
        assert_eq!(
            parse_carry("line_number +1").unwrap(),
            ("line_number".to_string(), Some(FieldBehaviour::Increment))
        );
        assert_eq!(
            parse_carry("line_number default").unwrap(),
            ("line_number".to_string(), None)
        );
    }

    #[test]
    fn a_draft_marks_the_field_before_a_rule_is_typed() {
        let draft = parse_draft(" line_number").unwrap();
        assert_eq!(draft.field, "line_number");
        assert_eq!(draft.rule, DraftRule::Pending);
    }

    #[test]
    fn a_draft_carries_the_rule_as_soon_as_it_is_a_rule() {
        assert_eq!(
            parse_draft(" line_number +1").unwrap().rule,
            DraftRule::Set(FieldBehaviour::Increment)
        );
        assert_eq!(
            parse_draft(" line_number default").unwrap().rule,
            DraftRule::Cleared
        );
        assert_eq!(
            parse_draft(" line_number cop").unwrap().rule,
            DraftRule::Pending,
            "half a rule is not a rule"
        );
    }

    #[test]
    fn an_empty_carry_command_drafts_nothing() {
        assert!(parse_draft("").is_none());
        assert!(parse_draft("   ").is_none());
    }

    #[test]
    fn carry_rejects_an_unknown_rule_and_a_missing_one() {
        assert!(parse_carry("line_number bump").is_err());
        assert!(parse_carry("line_number").is_err());
    }
}
