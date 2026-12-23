//! Data-menu rows describing a column, worded from the typed
//! [`ColumnInfo`] that `kompress_app::field_info` builds for both clients.
//! Nothing here classifies a column; it only phrases what is already known.

use super::FormState;
use common::proto::kompress::tables_data::ResolvedTableLinkStatus;
use common::script_operations::LedgerEffectOperation;
use kompress_app::field_info::{
    BooleanLedgerOperator, ColumnCarryRule, ColumnInfo, ColumnLinkMode, ColumnValidationRules,
    FieldEditability, FieldOriginKind, ScriptInputKind, SourceScriptInfo,
};

/// Rows describing `info`, the column shown at `field_index` of `form`.
pub(crate) fn column_info_rows(
    form: &FormState,
    field_index: usize,
    info: &ColumnInfo,
) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    let inactive = form.inactive_script(&info.name);
    if !inactive && let Some(origin) = origin_label(form, info) {
        rows.push(("Origin".to_string(), origin));
    }
    if let Some(editability) = editability_label(if inactive { FieldEditability::ReadOnly } else { info.editability }) {
        rows.push(("Editability".to_string(), editability.to_string()));
    }
    if info.unique {
        rows.push(("Unique".to_string(), "Yes".to_string()));
    }
    if info.rounded {
        rows.push(("Rounded".to_string(), "Yes".to_string()));
    }

    if !inactive && let Some(script) = &info.script {
        if !script.description.is_empty() {
            rows.push(("Description".to_string(), script.description.clone()));
        }
        // An empty preview means the formula does not read cleanly on one
        // line; the Input rows below say what it uses instead.
        if !script.formula_preview.is_empty() {
            rows.push(("Formula".to_string(), script.formula_preview.clone()));
        }
        for input in &script.inputs {
            rows.push(("Input".to_string(), input_label(form, input)));
            match input {
                ScriptInputKind::ThisRow {
                    source_script: Some(source),
                    ..
                } => {
                    rows.push((
                        "Source formula".to_string(),
                        format!("{}: {}", source.column, source_formula_text(source)),
                    ));
                }
                ScriptInputKind::LinkedColumn {
                    source_script: Some(source),
                    ..
                } => {
                    rows.push((
                        "Source formula".to_string(),
                        format!(
                            "{}.{}: {}",
                            source.table,
                            source.column,
                            source_formula_text(source)
                        ),
                    ));
                }
                _ => {}
            }
        }
        if let Some(field) = form.fields.get(field_index)
            && let Some(entry) = form
                .value_overrides
                .get(&field.data_key)
                .filter(|entry| entry.is_manual())
        {
            let calculated = entry
                .live_expected
                .as_deref()
                .or(entry.expected.as_deref())
                .unwrap_or_default();
            let label = if form.is_overridable_copy(&field.data_key) { "Copied" } else { "Calculated" };
            rows.push((label.to_string(), calculated.to_string()));
            rows.push((
                "Current".to_string(),
                form.values.get(field_index).cloned().unwrap_or_default(),
            ));
        }
    }

    if let Some(source) = &info.link_display_script {
        rows.push((
            "Source formula".to_string(),
            format!(
                "{}.{}: {}",
                source.table,
                source.column,
                source_formula_text(source)
            ),
        ));
    }

    if !info.coupled_linked_columns.is_empty() {
        rows.push((
            "Also fills".to_string(),
            info.coupled_linked_columns.join(", "),
        ));
    }

    if let Some(source) = &info.linked_value {
        let target = source.source_table.as_deref().unwrap_or("?");
        rows.push((
            "Source".to_string(),
            format!("{} → {target}.{}", source.link_column, source.source_column),
        ));
        if let Some(mode) = linked_value_mode(form, info) {
            rows.push(("Mode".to_string(), mode_label(mode).to_string()));
            if mode == ColumnLinkMode::Copied
                && form
                    .resolved_links
                    .get(&source.link_column)
                    .is_some_and(|link| {
                        matches!(
                            ResolvedTableLinkStatus::try_from(link.status),
                            Ok(ResolvedTableLinkStatus::Superseded)
                        )
                    })
            {
                rows.push(("Status".to_string(), "Newer version available".to_string()));
            }
        }
        if let Some(script) = &source.source_script {
            rows.push(("Source formula".to_string(), source_formula_text(script)));
        }
    }

    if !info.used_by.is_empty() {
        rows.push(("Used by".to_string(), info.used_by.join(", ")));
    }
    for source in &info.ledger_sources {
        let sign = match source.operation {
            LedgerEffectOperation::Add => "+",
            LedgerEffectOperation::Subtract => "−",
            LedgerEffectOperation::Boolean | LedgerEffectOperation::Enum => "←",
        };
        rows.push((
            "Ledger source".to_string(),
            format!(
                "{sign} {}.{} (via {})",
                source.table, source.column, source.link_column
            ),
        ));
    }
    for target in &info.ledger_targets {
        let sign = match target.operation {
            LedgerEffectOperation::Add => "+",
            LedgerEffectOperation::Subtract => "−",
            LedgerEffectOperation::Boolean | LedgerEffectOperation::Enum => "→",
        };
        rows.push((
            "Updates ledger".to_string(),
            format!(
                "{sign} {}.{} (via {})",
                target.target_table, target.target_column, target.link_column
            ),
        ));
    }
    if let Some(currency) = &info.fixed_currency {
        rows.push(("Fixed currency".to_string(), currency.clone()));
    }
    if !info.conversion_inputs.is_empty() {
        rows.push((
            "Conversion inputs".to_string(),
            info.conversion_inputs.join(", "),
        ));
    }
    if let Some(operator) = info.boolean_ledger {
        let operator = match operator {
            BooleanLedgerOperator::Any => "ANY",
            BooleanLedgerOperator::All => "ALL",
        };
        rows.push(("Boolean ledger".to_string(), operator.to_string()));
    }
    if let Some(child) = &info.child_reference {
        rows.push((
            "Child table".to_string(),
            format!("{}.{}", child.table, child.link_column),
        ));
    }

    if let Some(rules) = &info.validation {
        let rules = validation_labels(rules);
        if !rules.is_empty() {
            rows.push(("Rules".to_string(), rules.join(", ")));
        }
    }
    if let Some(carry) = &info.carry {
        rows.push(("New row".to_string(), carry_label(carry)));
    }
    rows
}

fn origin_label(form: &FormState, info: &ColumnInfo) -> Option<String> {
    let target = || info.link_target.as_deref().unwrap_or("?");
    Some(match info.origin {
        FieldOriginKind::LinkLookup => format!("Lookup → {}", target()),
        FieldOriginKind::LinkCopied => format!("Copied → {}", target()),
        FieldOriginKind::LinkedValue => {
            let source = info.linked_value.as_ref()?;
            let mut label = format!("From {} → {}", source.link_column, source.source_column);
            if let Some(mode) = linked_value_mode(form, info) {
                label.push_str(&format!(" ({})", mode_label(mode)));
            }
            label
        }
        FieldOriginKind::ScriptStrict => match &info.script {
            Some(script) if !script.client_evaluable => "Formula (server)".to_string(),
            _ => "Formula (locked)".to_string(),
        },
        FieldOriginKind::ScriptOverridable => "Auto (editable)".to_string(),
        FieldOriginKind::ChildReference => match &info.child_reference {
            Some(child) => format!("Children → {}", child.table),
            None => "Children".to_string(),
        },
        FieldOriginKind::Ledger => "Ledger".to_string(),
        FieldOriginKind::Fx => "FX".to_string(),
        FieldOriginKind::ReadOnly => "Read-only".to_string(),
        FieldOriginKind::Plain => return None,
    })
}

/// The linked value's own mode, or else the mode of the link it reads through.
fn linked_value_mode(form: &FormState, info: &ColumnInfo) -> Option<ColumnLinkMode> {
    let source = info.linked_value.as_ref()?;
    source.mode.or_else(|| {
        form.column_info
            .get(&source.link_column)
            .and_then(|link| link.link_mode)
            .or_else(|| {
                form.link_modes
                    .get(&source.link_column)
                    .map(|mode| (*mode).into())
            })
    })
}

fn mode_label(mode: ColumnLinkMode) -> &'static str {
    match mode {
        ColumnLinkMode::Lookup => "Lookup",
        ColumnLinkMode::Copied => "Copied",
    }
}

fn source_formula_text(source: &SourceScriptInfo) -> String {
    if !source.formula_preview.is_empty() {
        source.formula_preview.clone()
    } else {
        source
            .readable_formula
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn editability_label(editability: FieldEditability) -> Option<&'static str> {
    match editability {
        FieldEditability::Editable => None,
        FieldEditability::AutoEditable => Some("Editable (auto)"),
        FieldEditability::ReadOnly => Some("Read-only"),
        FieldEditability::Locked => Some("Locked"),
    }
}

fn input_label(form: &FormState, input: &ScriptInputKind) -> String {
    match input {
        ScriptInputKind::ThisRow { column, .. } => {
            format!("{column} = {}", live_value(form, column))
        }
        ScriptInputKind::LinkedColumn {
            link_column,
            target_table,
            column,
            ..
        } => {
            let value = form
                .fields
                .iter()
                .position(|field| field.data_key == *link_column)
                .and_then(|index| {
                    let shown = form
                        .link_display_map
                        .get(&index)
                        .or_else(|| form.values.get(index))?;
                    Some(with_modified_marker(form, index, shown))
                })
                .unwrap_or_default();
            format!("{target_table}.{column} via {link_column} = {value}")
        }
        ScriptInputKind::RelatedAggregate {
            operation,
            via_table,
            column,
        } => match column {
            Some(column) => format!("{}({via_table}.{column})", operation.as_str()),
            None => format!("{}({via_table})", operation.as_str()),
        },
        ScriptInputKind::QuantityEffect {
            operation,
            target_table,
            column,
        } => format!("{}({target_table}.{column})", operation.as_str()),
    }
}

/// The value of a column of this row as edited, or as stored when the form
/// does not show it.
fn live_value(form: &FormState, column: &str) -> String {
    match form
        .fields
        .iter()
        .position(|field| field.data_key == column)
    {
        Some(index) => form
            .values
            .get(index)
            .map(|value| with_modified_marker(form, index, value))
            .unwrap_or_default(),
        None => form
            .stored_row_data
            .get(column)
            .cloned()
            .unwrap_or_default(),
    }
}

fn with_modified_marker(form: &FormState, index: usize, shown: &str) -> String {
    if form.values.get(index) != form.baseline_values.get(index) {
        format!("{shown} (modified)")
    } else {
        shown.to_string()
    }
}

fn validation_labels(rules: &ColumnValidationRules) -> Vec<String> {
    let mut labels = Vec::new();
    if rules.required {
        labels.push("Required".to_string());
    }
    if !rules.required_by.is_empty() {
        labels.push(format!("Required by {}", rules.required_by.join(", ")));
    }
    match (rules.min_length, rules.max_length) {
        (Some(min), Some(max)) => labels.push(format!("Length {min}–{max}")),
        (Some(min), None) => labels.push(format!("At least {min} characters")),
        (None, Some(max)) => labels.push(format!("At most {max} characters")),
        (None, None) => {}
    }
    if rules.has_pattern {
        labels.push(match &rules.pattern_description {
            Some(description) => format!("Pattern: {description}"),
            None => "Pattern".to_string(),
        });
    }
    if !rules.allowed_values.is_empty() {
        labels.push(format!("One of {}", rules.allowed_values.join(" | ")));
    }
    if let Some(mask) = &rules.mask_pattern {
        labels.push(format!("Mask {mask}"));
    }
    if rules.external_validation {
        labels.push("External validation".to_string());
    }
    labels
}

fn carry_label(carry: &ColumnCarryRule) -> String {
    match carry {
        ColumnCarryRule::Copy {
            source_column: Some(source),
        } => format!("Copy from {source}"),
        ColumnCarryRule::Copy {
            source_column: None,
        } => "Copy".to_string(),
        ColumnCarryRule::Increment {
            source_column: Some(source),
        } => format!("Increment {source}"),
        ColumnCarryRule::Increment {
            source_column: None,
        } => "Increment".to_string(),
        ColumnCarryRule::Sticky => "Sticky".to_string(),
        ColumnCarryRule::Today => "Today".to_string(),
        ColumnCarryRule::Clear => "Clear".to_string(),
    }
}
