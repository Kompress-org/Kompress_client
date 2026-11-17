//! What each form field is filled with when a new row appears.

use super::shared::{
    FormPaths, field_completions, field_is_editable, form_paths, parse_arguments, set_message,
    value_completions,
};
use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::config::form_navigation::{FieldBehaviour, PersistTableResult};
use tui_pages::CompletionEntry;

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

    /// No arguments opens the mapping picker for the field under the cursor.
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
            match crate::pages::forms::carry_picker::CarryPicker::open(context.state, &paths.raw) {
                Ok(picker) => context.state.carry_picker = Some(picker),
                Err(error) => set_message(context, error),
            }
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
        if let Some(rule) = rule.filter(|rule| {
            !context
                .state
                .form_state_for_path_ref(&paths.raw)
                .and_then(|form| form.fields.iter().find(|definition| definition.data_key == field))
                .is_some_and(|definition| rule.fits(&definition.field_type))
        }) {
            set_message(context, format!("The {} rule does not fit {field}", rule.as_str()));
            return CommandExecutionResult::Handled;
        }
        context
            .state
            .form_navigation
            .set_field_for_table(&paths.config, &field, rule);
        sync_form_rules(context, &paths);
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
    let mappings = context
        .state
        .form_navigation
        .tables
        .get(&paths.config)
        .and_then(|table| table.transfers.get("self"))
        .cloned()
        .unwrap_or_default();
    if let Some(form_state) = context.state.form_state_for_path(&paths.raw) {
        form_state.carry_rules = rules;
        form_state.carry_mappings = mappings;
    }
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
    fn carry_rejects_an_unknown_rule_and_a_missing_one() {
        assert!(parse_carry("line_number bump").is_err());
        assert!(parse_carry("line_number").is_err());
    }
}
