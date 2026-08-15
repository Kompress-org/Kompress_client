use crate::config::form_navigation::{
    FormCursorColumnKeyword, FormCursorColumnPlacement, FormCursorPolicy, FormCursorRowKeyword,
    FormCursorRowPlacement,
};
use crate::pages::forms::FormState;
use crate::state::app::state::AppState;
use tui_pages::canvas::{CursorColumnPlacement, CursorLocation, FormEditor, place_form_cursor};

/// Apply the configured cursor policy after the destination row and its draft
/// have both been installed in the form editor.
pub fn apply_navigation_cursor(app_state: &mut AppState, path: &str) -> Option<CursorLocation> {
    let policy = app_state.form_navigation.cursor_for_table(path).clone();
    let editor = app_state.editor_for_path(path)?;
    let target = resolve_target_field(editor, &policy)?;
    let placement = match policy.column {
        FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start) => {
            CursorColumnPlacement::Start
        }
        FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End) => {
            CursorColumnPlacement::End
        }
        FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Preserve) => {
            CursorColumnPlacement::Preserve
        }
        FormCursorColumnPlacement::Column(column) => CursorColumnPlacement::Column(column),
    };
    place_form_cursor(editor, target, placement)
}

fn resolve_target_field(
    editor: &FormEditor<FormState>,
    policy: &FormCursorPolicy,
) -> Option<usize> {
    let navigable = editor.navigable_field_indices();
    let editable = navigable
        .iter()
        .copied()
        .filter(|field| !editor.data_provider().is_filter_locked_field(*field))
        .collect::<Vec<_>>();
    let fallback = editable.first().copied().or_else(|| navigable.first().copied());

    match &policy.row {
        FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Preserve) => editable
            .contains(&editor.current_field())
            .then_some(editor.current_field())
            .or(fallback),
        FormCursorRowPlacement::Keyword(FormCursorRowKeyword::FirstEditable) => fallback,
        FormCursorRowPlacement::Keyword(FormCursorRowKeyword::FirstEmpty) => editable
            .iter()
            .copied()
            .find(|field| {
                editor
                    .data_provider()
                    .values
                    .get(*field)
                    .is_some_and(|value| value.is_empty())
            })
            .or(fallback),
        FormCursorRowPlacement::Field { field } => editor
            .data_provider()
            .fields
            .iter()
            .position(|definition| definition.data_key == *field)
            .filter(|field| editable.contains(field))
            .or(fallback),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::forms::FieldDefinition;

    fn editor(values: [&str; 3]) -> FormEditor<FormState> {
        let mut state = FormState::new(
            "sales".to_string(),
            "invoices".to_string(),
            ["customer", "document_number", "description"]
                .into_iter()
                .map(|name| FieldDefinition {
                    original_display_name: name.to_string(),
                    display_name: name.to_string(),
                    data_key: name.to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                })
                .collect(),
        );
        state.values = values.into_iter().map(str::to_string).collect();
        FormEditor::new(state)
    }

    #[test]
    fn first_empty_editable_selects_the_first_blank_value() {
        let editor = editor(["ACME", "INV-1", ""]);
        let policy = FormCursorPolicy {
            row: FormCursorRowPlacement::Keyword(FormCursorRowKeyword::FirstEmpty),
            column: FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start),
        };

        assert_eq!(resolve_target_field(&editor, &policy), Some(2));
    }

    #[test]
    fn named_field_uses_data_key() {
        let editor = editor(["ACME", "INV-1", "memo"]);
        let policy = FormCursorPolicy {
            row: FormCursorRowPlacement::Field {
                field: "document_number".to_string(),
            },
            column: FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End),
        };

        assert_eq!(resolve_target_field(&editor, &policy), Some(1));
    }
}
