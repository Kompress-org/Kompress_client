//! What each form field is filled with when a new row appears.

use super::shared::{
    field_completions, field_is_editable, form_paths, parse_arguments, set_message,
    value_completions,
};
use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::pages::forms::behaviour::{carry_fields, set_carry_fields};
use common::carry::{CarryDestination, CarryRule, CarryRuleKind};
use std::collections::BTreeMap;
use tui_pages::CompletionEntry;

pub struct CarryCommand;
pub struct CarryResetCommand;

pub static CARRY_COMMAND: CarryCommand = CarryCommand;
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
        let tokens = match tui_pages::canvas::parse_command_args(arguments) {
            Ok(tokens) => tokens,
            Err(_) if arguments.trim().is_empty() => Vec::new(),
            Err(_) => return Vec::new(),
        };
        let at_new_token = arguments.chars().last().is_some_and(char::is_whitespace);
        let describe = |field: &str| {
            context
                .carry_rules
                .get(field)
                .map_or_else(|| "not set".to_string(), |rule| rule.as_str().to_string())
        };
        let field_entries = |query: &str| {
            let mut entries = field_completions(query, context, "carry ", describe);
            for entry in &mut entries {
                entry.insert_text = carry_field_command(&entry.value);
            }
            entries
        };
        match tokens.as_slice() {
            [] => field_entries(""),
            [field] if !at_new_token => field_entries(field),
            [field] => value_completions("", &carry_field_command(field), &rules()),
            [field, rule] if !at_new_token => {
                value_completions(rule, &carry_field_command(field), &rules())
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
        save_this_rules(context, &paths.raw, |fields| {
            if let Some(rule) = rule {
                let rule = rule.rule(field.as_str());
                fields.insert(field, rule);
            } else {
                fields.remove(&field);
            }
        })
    }
}

impl ContextualCommand for CarryResetCommand {
    fn name(&self) -> &'static str {
        "carry-reset"
    }

    fn description(&self) -> &'static str {
        "Restore the active table's default carry rules"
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
        let result = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(
                context.state.reset_my_carry_rules(context.grpc, &paths.raw)
            )
        });
        let message = match result {
            Ok(()) => "Default carry rules restored.".to_string(),
            Err(error) => format!("Failed to restore default carry rules: {error:#}"),
        };
        set_message(context, message);
        CommandExecutionResult::Handled
    }
}

fn save_this_rules(
    context: &mut CommandExecutionContext<'_>,
    path: &str,
    edit: impl FnOnce(&mut BTreeMap<String, CarryRule>),
) -> CommandExecutionResult {
    let Some(form) = context.state.form_state_for_path_ref(path) else {
        set_message(context, "Carry needs a loaded form");
        return CommandExecutionResult::Handled;
    };
    let profile = form.owner_profile.clone();
    let table = form.table_name.clone();
    let row_version = form.table_row_version;
    let scope = context.state.carry_edit_scope();
    let mut transfers = scope.rules(&form.carry_rules).to_vec();
    let mut fields = carry_fields(&transfers, &CarryDestination::This)
        .cloned()
        .unwrap_or_default();
    edit(&mut fields);
    set_carry_fields(&mut transfers, CarryDestination::This, fields);
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            context.state.save_carry_rules(context.grpc, path, scope, row_version, &transfers)
        )
    });
    let message = match result {
        Ok(_) => "Carry rules saved.".to_string(),
        Err(error) => format!("Failed to save carry rules for {profile}/{table}: {error:#}"),
    };
    set_message(context, message);
    CommandExecutionResult::Handled
}

fn carry_field_command(field: &str) -> String {
    if field.chars().any(|ch| ch.is_whitespace() || matches!(ch, '\'' | '"' | '`' | '\\')) {
        format!("carry \"{}\"", field.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        format!("carry {field}")
    }
}

fn rules() -> Vec<(&'static str, &'static str)> {
    std::iter::once(("default", "remove this field's carry rule"))
        .chain(
            CarryRuleKind::ALL
                .iter()
                .map(|rule| (rule.as_str(), rule.description())),
        )
        .collect()
}

fn parse_carry(arguments: &str) -> Result<(String, Option<CarryRuleKind>), String> {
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
    let rule = CarryRuleKind::parse(rule).ok_or_else(carry_usage)?;
    Ok((field.clone(), Some(rule)))
}

fn carry_usage() -> String {
    format!(
        "Usage: carry FIELD <default|{}>",
        CarryRuleKind::ALL
            .iter()
            .map(|rule| rule.as_str())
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
            parse_carry("line_number increment").unwrap(),
            ("line_number".to_string(), Some(CarryRuleKind::Increment))
        );
        assert_eq!(
            parse_carry("line_number default").unwrap(),
            ("line_number".to_string(), None)
        );
    }

    #[test]
    fn carry_completes_typed_rule_names() {
        let columns = ["Line Number".to_string()];
        let context = CommandCompletionContext {
            theme_names: &[],
            profile_names: &[],
            form_columns: &columns,
            rate_columns: &[],
            carry_rules: BTreeMap::new(),
        };
        let fields = CarryCommand.complete("Line", &context);
        assert_eq!(fields[0].insert_text, "carry \"Line Number\"");
        let entries = CarryCommand.complete("\"Line Number\" inc", &context);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "increment");
        assert_eq!(entries[0].insert_text, "carry \"Line Number\" increment");
    }

    #[test]
    fn carry_rejects_an_unknown_rule_and_a_missing_one() {
        assert!(parse_carry("line_number bump").is_err());
        assert!(parse_carry("line_number").is_err());
    }
}
