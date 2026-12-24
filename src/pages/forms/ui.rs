// src/pages/forms/ui.rs
use common::field_type::{AccountingField, FieldType};
use crate::config::colors::themes::Theme;
use crate::pages::forms::FormState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    widgets::{Paragraph, Wrap},
};
use tui_pages::canvas::{
    CanvasDisplayOptions, FormEditor, render_canvas_with_options,
    render_canvas_with_options_without_cursor,
};

pub fn render_form_page(
    f: &mut Frame,
    area: Rect,
    editor: &FormEditor<FormState>,
    table_name: &str,
    theme: &Theme,
    total_count: u64,
    current_position: u64,
    focused: bool,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let form = editor.data_provider();
    let index = editor.current_field();
    let override_help = form.fields.get(index)
        .and_then(|field| Some((field, form.value_overrides.get(&field.data_key)?)))
        .filter(|(_, entry)| !form.is_search && entry.is_manual())
        .map(|(field, entry)| {
            let actual = form.get_display_value_for_field(index);
            let expected = entry.live_expected.as_deref().or(entry.expected.as_deref()).unwrap_or_default();
            if let Some(review) = &entry.ledger {
                use common::iso_money::money_text;
                let currency = review.balance.currency().iso_alpha_code;
                let position = |id: Option<i64>| id.map(|id| format!("#{id}")).unwrap_or_else(|| crate::tr!("forms-ledger-empty"));
                let current = format!("{} {} {currency}", position(review.reference.entry_id), money_text(&review.balance));
                let automatic = crate::tr!("forms-ledger-automatic", "balance" => current);
                if let Some((original, balance)) = &review.original
                    && review.moved() && form.values.get(index) == form.baseline_values.get(index)
                {
                    let before = format!("{} {} {currency}", position(original.entry_id), money_text(balance));
                    let changed = crate::tr!("forms-ledger-changed", "before" => before);
                    let carry = review.carry.as_ref().map(|value| format!(" · :keep_difference {} {currency}", money_text(value))).unwrap_or_default();
                    return format!("{changed} · :keep_amount {actual}{carry} · {automatic}");
                }
                return format!("{actual} · {automatic}");
            }
            if form.is_overridable_copy(&field.data_key) {
                crate::tr!("forms-copied-override", "actual" => actual, "expected" => expected)
            } else {
                crate::tr!("forms-script-override", "actual" => actual, "expected" => expected)
            }
        });
    let help = override_help.or_else(|| super::revaluation::help(form, index));
    #[cfg(feature = "validation")]
    let help = {
        let requirement = editor.data_provider().server_validation(editor.current_field())
            .and_then(requirement_reason);
        match (help, requirement) {
            (Some(help), Some(reason)) => Some(format!("{help} · {reason}")),
            (help, reason) => help.or(reason),
        }
    };
    let help_height = if help.is_some() && area.height > 5 {
        3
    } else {
        0
    };
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(help_height),
        ])
        .split(area);

    let is_search = editor.data_provider().is_search;
    let position_text = if is_search {
        "Filter fields → save applies · Ctrl+g cancels".to_string()
    } else if editor.data_provider().active_filter.is_some() && editor.data_provider().filter_position.is_none() {
        format!("—/{total_count}")
    } else {
        form_position_text(total_count, current_position)
    };

    let display_table_name = if table_name == super::revaluation::TABLE {
        crate::tr!("forms-fx-title")
    } else {
        table_name.to_string()
    };
    let table_title = if is_search {
        format!("{}:search", table_name)
    } else if editor.data_provider().active_filter.is_some() {
        format!("{} [filtered]", display_table_name)
    } else {
        display_table_name
    };
    let name_para = Paragraph::new(table_title)
        .style(theme.text)
        .alignment(Alignment::Left);
    f.render_widget(name_para, main_layout[0]);

    let position_para = Paragraph::new(position_text)
        .style(theme.text)
        .alignment(Alignment::Right);
    f.render_widget(position_para, main_layout[0]);

    if let Some(help) = help {
        f.render_widget(
            Paragraph::new(help)
                .style(theme.text)
                .wrap(Wrap { trim: true }),
            main_layout[2],
        );
    }

    // --- FORM RENDERING (Using persistent FormEditor) ---
    let parent_color = theme
        .raw
        .style_from_scopes(&["markup.link.url", "type", "ui.text"])
        .fg;
    let child_color = theme
        .raw
        .style_from_scopes(&["constructor", "string", "ui.text"])
        .fg;
    let form = editor.data_provider();
    let label_styles: Vec<_> = (0..form.fields.len())
        .map(|index| {
            let color = if !form.is_search && form.value_overrides.get(&form.fields[index].data_key)
                .is_some_and(super::scripts::FormOverride::is_manual)
            {
                theme.warning.fg
            } else if form.is_child_reference(index) {
                child_color
            } else if form.is_link_field(index) || form.is_reference_display(index) {
                parent_color
            } else {
                let data_type = &form.fields[index].field_type;
                column_label_color(data_type, theme)
            };
            color.map(|color| ratatui::style::Style::default().fg(color))
        })
        .collect();
    let canvas_options = CanvasDisplayOptions {
        label_styles: &label_styles,
        max_input_width: None,
        wrap_active_field: true,
        ..Default::default()
    };
    let active_field_rect = if focused {
        render_canvas_with_options(f, main_layout[1], editor, &theme.styles, canvas_options)
    } else {
        render_canvas_with_options_without_cursor(
            f,
            main_layout[1],
            editor,
            &theme.styles,
            canvas_options,
        )
    };
    if editor.mode() == tui_pages::canvas::AppMode::Ins {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: main_layout[1],
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}

fn column_label_color(data_type: &FieldType, theme: &Theme) -> Option<ratatui::style::Color> {
    let scope = match data_type {
        FieldType::Text => "string",
        FieldType::Boolean => "constant.builtin.boolean",
        FieldType::Int => "constant.numeric.integer",
        FieldType::BigInt => "constant.numeric.integer",
        FieldType::Numeric => "constant.numeric.float",
        FieldType::Money => "function.macro",
        FieldType::Date => "keyword",
        FieldType::Time(_) => "keyword.control",
        FieldType::Instant(_) => "constant.builtin",
        FieldType::RawDateTime(_) => "string.special",
        FieldType::Duration(_) => "constant.numeric",
        FieldType::Period => "type",
        FieldType::EmailAddress => "markup.link.url",
        FieldType::CreditCard => "string.special",
        FieldType::Gtin8 | FieldType::Gtin12 | FieldType::Gtin13 | FieldType::Gtin14 => "constant",
        FieldType::Accounting(AccountingField::Account) => "type",
        FieldType::Accounting(AccountingField::AccountGroup) => "namespace",
        FieldType::Accounting(AccountingField::BalanceSide) => "constant.builtin",
        FieldType::Accounting(AccountingField::AccountCurrency) => "constant",
        FieldType::Accounting(AccountingField::RevaluationMode)
        | FieldType::Accounting(AccountingField::RevaluationPolicy)
        | FieldType::Accounting(AccountingField::RevaluationPeriod) => "type.enum.variant",
        FieldType::Accounting(AccountingField::StatementClass) => "type.enum.variant",
        FieldType::Accounting(AccountingField::Accounting) => "function",
        FieldType::Phone => "string.special",
        FieldType::PhoneExtension => "constant.numeric.integer",
        FieldType::PhoneType => "type.enum.variant",
        FieldType::PhoneCountry => "constant",
        FieldType::Currency => "constant",
        FieldType::PhoneCallingCode => "constant.numeric.integer",
        FieldType::Iban => "type",
        FieldType::IbanCountry => "constant",
        FieldType::IbanBban => "string.special",
        FieldType::IbanBankIdentifier => "namespace",
        FieldType::IbanBranchIdentifier => "variable.other.member",
        _ => "variable",
    };
    theme
        .raw
        .style_from_scopes(&[scope, "ui.text"])
        .fg
        .or(theme.text.fg)
}

fn form_position_text(total_count: u64, current_position: u64) -> String {
    if total_count == 0 && current_position == 1 {
        "New Entry".to_string()
    } else if current_position > total_count && total_count > 0 {
        format!("New Entry ({})", current_position)
    } else if total_count == 0 && current_position > 1 {
        format!("New Entry ({})", current_position)
    } else {
        format!("{}/{}", current_position, total_count)
    }
}

#[cfg(test)]
mod tests {
    use super::form_position_text;

    #[test]
    fn existing_rows_always_render_current_over_total() {
        assert_eq!(form_position_text(10, 4), "4/10");
        assert_eq!(form_position_text(4, 2), "2/4");
    }

    #[test]
    fn new_row_slots_remain_distinct_from_saved_rows() {
        assert_eq!(form_position_text(0, 1), "New Entry");
        assert_eq!(form_position_text(10, 11), "New Entry (11)");
    }
}


#[cfg(feature = "validation")]
fn requirement_reason(rule: &common::proto::kompress::table_validation::FieldValidation) -> Option<String> {
    (!rule.required_by.is_empty())
        .then(|| crate::tr!("column-required-by", "columns" => rule.required_by.join(", ")))
}

#[cfg(all(test, feature = "validation"))]
mod requirement_tests {
    use super::*;

    #[test]
    fn effective_requirement_reason_uses_server_display_names() {
        let mut rule = common::proto::kompress::table_validation::FieldValidation {
            required: true, required_by: vec!["Total".into(), "Tax".into()], ..Default::default()
        };
        assert_eq!(requirement_reason(&rule), Some(crate::tr!("column-required-by", "columns" => "Total, Tax")));
        rule.required_by.clear();
        assert_eq!(requirement_reason(&rule), None);
        rule.required = false;
        rule.required_by.push("Total".into());
        assert_eq!(requirement_reason(&rule), Some(crate::tr!("column-required-by", "columns" => "Total")));
    }
}
