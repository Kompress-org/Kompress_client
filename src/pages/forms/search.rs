use super::FormState;
use crate::buffer::{AppView, BufferState, PaneEditors};
use crate::editor_instance::EditorInstanceId;
use crate::focus_manager::{ClientFocusManager, FocusIntent, FocusManagerExt};
use crate::navigation::{NavigationCoordinator, NavigationEvent, Router};
use crate::picker::{ClientPickerExt, PickerData};
use crate::state::app::state::AppState;
use common::proto::kompress::search::{ChildConstraint, ColumnConstraint, LinkedConstraint};
use tui_pages::canvas::FormEditor;

#[derive(Debug, Clone)]
pub struct FormSearchSession {
    pub origin: AppView,
    pub origin_editor: EditorInstanceId,
    pub view: AppView,
    pub editor: EditorInstanceId,
    pub picker_text: String,
}

pub fn search_form(source: &FormState) -> FormState {
    let mut fields: Vec<_> = source
        .fields
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            !source.is_child_reference(*index) && !source.is_reference_display(*index)
        })
        .map(|(_, field)| field.clone())
        .map(|mut field| {
            field.display_name = field.original_display_name.clone();
            field.is_computed = false;
            field.field_type = common::field_type::FieldType::Text;
            field
        })
        .collect();
    let mut children = source.child_references.iter().collect::<Vec<_>>();
    children.sort_by_key(|(index, _)| **index);
    let mut child_references = Vec::new();
    for (index, child) in children {
        let mut field = source.fields[*index].clone();
        field.is_computed = false;
        field.is_link = false;
        field.link_target_table = None;
        let mut child = child.clone();
        child.field_index = fields.len();
        child_references.push(child);
        fields.push(field);
    }
    let mut form = FormState::new(
        source.profile_name.clone(),
        source.table_name.clone(),
        fields,
    );
    form.is_search = true;
    form.set_child_references(child_references);
    form.child_reference_profile = source.child_reference_profile.clone();
    form.owner_profile = source.owner_profile.clone();
    form.table_column_types = source.table_column_types.clone();
    form
}

#[derive(Debug, Clone, Default)]
pub struct FilterConditions {
    pub must: Vec<ColumnConstraint>,
    pub linked: Vec<LinkedConstraint>,
    pub children: Vec<ChildConstraint>,
}

impl FilterConditions {
    pub fn is_empty(&self) -> bool {
        self.must.is_empty() && self.linked.is_empty() && self.children.is_empty()
    }

    pub fn summary(&self) -> String {
        self.must.iter().map(|filter| format!("{}: {}", filter.column, filter.query))
            .chain(self.linked.iter().map(|filter| format!("{}: {}", filter.link_column, filter.query)))
            .chain(self.children.iter().map(|filter| format!("{}: {}", filter.child_table, filter.query)))
            .collect::<Vec<_>>().join(" · ")
    }
}

pub fn constraints(form: &FormState) -> FilterConditions {
    let mut conditions = FilterConditions::default();
    for (index, (field, value)) in form.fields.iter().zip(&form.values).enumerate() {
        let text = value.trim();
        if text.is_empty() { continue; }
        if let Some(child) = form.child_references.get(&index) {
            conditions.children.push(ChildConstraint {
                child_table: child.child_table.clone(),
                link_column: child.foreign_key.clone(),
                query: text.to_string(),
            });
        } else if field.is_link && !form.link_display_map.contains_key(&index) {
            conditions.linked.push(LinkedConstraint {
                link_column: field.data_key.clone(),
                query: text.to_string(),
            });
        } else if let Some(constraint) = kompress_app::picker_query::search_field_constraint(
            &field.data_key, value, field.is_link && form.link_display_map.contains_key(&index),
        ) {
            conditions.must.push(constraint);
        }
    }
    conditions
}

pub fn repeat_child_slot(form: &mut FormState, index: usize) {
    let Some(child) = form.child_references.get(&index).cloned() else { return; };
    if form.values[index].trim().is_empty() || form.child_references.iter()
        .any(|(other, reference)| *other > index && reference.child_table == child.child_table
            && reference.foreign_key == child.foreign_key)
    {
        return;
    }
    let next = index + 1;
    form.fields.insert(next, form.fields[index].clone());
    form.values.insert(next, String::new());
    form.baseline_values.insert(next, String::new());
    form.field_semantics.insert(next, None);
    #[cfg(feature = "validation")]
    {
        form.field_validations.insert(next, None);
        form.server_validations.insert(next, None);
    }
    form.child_references = form.child_references.drain().map(|(index, mut child)| {
        let index = if index >= next { index + 1 } else { index };
        child.field_index = index;
        (index, child)
    }).collect();
    form.child_references.insert(next, super::ChildReferenceField { field_index: next, ..child });
    form.link_display_map = form.link_display_map.drain()
        .map(|(index, value)| (if index >= next { index + 1 } else { index }, value)).collect();
    form.option_suggestions = form.option_suggestions.drain()
        .map(|(index, value)| (if index >= next { index + 1 } else { index }, value)).collect();
}

pub fn open(
    state: &mut AppState,
    buffer: &mut BufferState,
    pane_editors: &mut PaneEditors,
    router: &mut Router,
    focus: &mut ClientFocusManager,
    path: &str,
) {
    if let Some(session) = &state.form_search {
        let view = session.view.clone();
        navigate(state, buffer, pane_editors, router, focus, view);
        return;
    }
    let Some(source) = state.form_state_for_path_ref(path) else {
        return;
    };
    if source.has_unsaved_changes() {
        state.interaction.command_message = "Save or revert unsaved changes first".to_string();
        return;
    }
    let form = search_form(source);
    let origin_editor = state.editor_instance_for_path(path);
    let origin = buffer
        .get_active_view()
        .cloned()
        .unwrap_or_else(|| AppView::Form(path.to_string()));
    let (view, editor) = pane_editors.open_form_buffer(buffer, path.to_string());
    state
        .form_editor
        .insert(editor.clone(), FormEditor::new(form));
    state.form_search = Some(FormSearchSession {
        origin,
        origin_editor,
        view: view.clone(),
        editor,
        picker_text: String::new(),
    });
    navigate(state, buffer, pane_editors, router, focus, view);
    state.interaction.command_message =
        "Filter fields → save applies · Ctrl+g cancels".to_string();
}

fn navigate(
    state: &mut AppState,
    buffer: &mut BufferState,
    pane_editors: &mut PaneEditors,
    router: &mut Router,
    focus: &mut ClientFocusManager,
    view: AppView,
) {
    focus.apply_client_focus_intent(FocusIntent::ClearOverlay);
    if let Some(index) = buffer
        .history
        .iter()
        .position(|candidate| candidate == &view)
    {
        buffer.active_index = index;
        pane_editors.sync_editor_pane(buffer);
    }
    let (_, intent) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(view),
        router,
        buffer,
        pane_editors,
        state,
    );
    state.set_active_editor_instance(pane_editors.active(buffer).cloned());
    if let Some(intent) = intent {
        focus.apply_client_focus_intent(intent);
    }
    if state
        .active_editor_instance
        .as_ref()
        .is_some_and(|instance| state.form_editor.contains_key(instance))
    {
        focus.apply_client_focus_intent(crate::focus_manager::register_page(
            router.current.page_spec(state),
        ));
    }
}

pub fn active(state: &AppState) -> bool {
    state
        .form_search
        .as_ref()
        .is_some_and(|session| state.active_editor_instance.as_ref() == Some(&session.editor))
}

pub fn remember_picker(state: &mut AppState, picker: &PickerData) {
    if active(state) && picker.form_mode_ref().is_some() {
        if let Some(session) = state.form_search.as_mut() {
            session.picker_text = picker.input_ref().text().to_string();
        }
    }
}

pub fn finish(
    state: &mut AppState,
    buffer: &mut BufferState,
    pane_editors: &mut PaneEditors,
    router: &mut Router,
    focus: &mut ClientFocusManager,
) {
    let Some(session) = state.form_search.take() else {
        return;
    };
    pane_editors.replace_client_view(buffer, &session.view, session.origin.clone());
    buffer.history.retain(|view| view != &session.view);
    buffer.active_index = buffer
        .active_index
        .min(buffer.history.len().saturating_sub(1));
    state.form_editor.remove(&session.editor);
    state.form_grids.remove(&session.editor);
    navigate(state, buffer, pane_editors, router, focus, session.origin);
    state.interaction.command_input.clear();
    state.interaction.command_message.clear();
}

pub fn discard(state: &mut AppState) {
    let Some(session) = state.form_search.take() else {
        return;
    };
    state.form_editor.remove(&session.editor);
    state.form_grids.remove(&session.editor);
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::kompress::search::MatchMode;
    use crate::pages::forms::FieldDefinition;
    use tui_pages::canvas::DataProvider;

    fn source() -> FormState {
        let fields = [("amount", false), ("customer_id", true)]
            .into_iter()
            .map(|(name, link)| FieldDefinition {
                original_display_name: name.to_string(),
                display_name: name.to_string(),
                data_key: name.to_string(),
                field_type: common::field_type::FieldType::Int,
                is_link: link,
                is_computed: !link,
                link_target_table: link.then(|| "customer".to_string()),
            })
            .collect();
        let mut form = FormState::new("sales".to_string(), "invoice".to_string(), fields);
        form.values = vec!["150".to_string(), "42".to_string()];
        form.sticky_values
            .insert("amount".to_string(), "150".to_string());
        form
    }

    #[test]
    fn search_fields_start_empty_and_accept_partial_values_without_dirtying_records() {
        let source = source();
        let mut form = search_form(&source);
        assert_eq!(form.values, vec!["", ""]);
        assert!(form.carry_rules.effective().is_empty());
        assert!(form.sticky_values.is_empty());
        assert!(!form.is_computed_field(0));
        assert!(form.field_semantic(0).is_none());
        assert!(form.supports_suggestions(1));
        form.set_field_value(0, "12.".to_string());
        form.recompute_unsaved_changes();
        assert!(!form.has_unsaved_changes());
        assert_eq!(source.values, vec!["150", "42"]);
        let filters = constraints(&form);
        assert_eq!(filters.must.len(), 1);
        assert_eq!(filters.must[0].column, "amount");
        assert_eq!(filters.must[0].query, "12.");
    }

    #[test]
    fn selected_fk_is_exact_and_editing_or_clearing_removes_the_selection() {
        let mut form = search_form(&source());
        form.set_field_value(1, "42".to_string());
        assert_eq!(constraints(&form).linked, vec![LinkedConstraint {
            link_column: "customer_id".to_string(), query: "42".to_string(),
        }]);
        form.link_display_map.insert(1, "Acme:42".to_string());
        assert!(constraints(&form).linked.is_empty());
        assert_eq!(constraints(&form).must[0].mode, MatchMode::Exact as i32);
        form.set_field_value(1, "4".to_string());
        assert!(constraints(&form).must.is_empty());
        assert_eq!(constraints(&form).linked, vec![LinkedConstraint {
            link_column: "customer_id".to_string(), query: "4".to_string(),
        }]);
        form.set_field_value(1, "  ".to_string());
        assert!(constraints(&form).is_empty());
    }

    #[test]
    fn child_text_repeats_last_slot_and_shifts_search_maps() {
        let mut source = source();
        source.child_reference_profile = "warehouse".to_string();
        for (alias, foreign_key) in [("Lines", "invoice_id"), ("Returns", "return_invoice_id")] {
            let index = source.fields.len();
            source.fields.push(FieldDefinition {
                original_display_name: alias.to_string(),
                display_name: format!("{alias} [ch]"),
                data_key: alias.to_string(),
                field_type: common::field_type::FieldType::ChildReference,
                is_link: false,
                is_computed: true,
                link_target_table: None,
            });
            source.child_references.insert(index, super::super::ChildReferenceField {
                field_index: index, child_table: "lines".to_string(), foreign_key: foreign_key.to_string(),
            });
        }
        let mut form = search_form(&source);
        assert_eq!(form.child_reference_profile, "warehouse");
        assert_eq!(form.fields[2].display_name, "Lines [ch]");
        assert!(!form.is_computed_field(2));
        assert!(form.fields[2].field_type.is_child_reference());
        assert!(constraints(&form).is_empty());
        form.link_display_map.insert(1, "Customer".to_string());
        form.link_display_map.insert(3, "later display".to_string());
        form.option_suggestions.insert(3, Vec::new());
        let mut editor = FormEditor::new(form);
        assert!(editor.transition_to_field(2).is_ok());
        editor.set_current_field_value(" widget ".to_string());
        assert_eq!(editor.current_field(), 2);
        let mut form = editor.data_provider().clone();
        assert_eq!(constraints(&form).children, vec![ChildConstraint {
            child_table: "lines".to_string(), link_column: "invoice_id".to_string(), query: "widget".to_string(),
        }]);
        assert!(constraints(&form).must.is_empty());
        assert!(constraints(&form).linked.is_empty());
        assert_eq!(form.values[2], " widget ");
        assert_eq!(form.values[3], "");
        assert_eq!(form.fields.len(), 5);
        assert_eq!(form.child_references[&3].foreign_key, "invoice_id");
        assert_eq!(form.child_references[&4].foreign_key, "return_invoice_id");
        for (index, child) in &form.child_references {
            assert_eq!(*index, child.field_index);
        }
        assert_eq!(form.link_display_map[&1], "Customer");
        assert_eq!(form.link_display_map[&4], "later display");
        assert!(form.option_suggestions.contains_key(&4));
        assert!(!form.option_suggestions.contains_key(&3));
        assert_eq!(form.fields.len(), form.values.len());
        assert_eq!(form.fields.len(), form.baseline_values.len());
        assert_eq!(form.fields.len(), form.field_semantics.len());
        #[cfg(feature = "validation")]
        {
            assert_eq!(form.fields.len(), form.field_validations.len());
            assert_eq!(form.fields.len(), form.server_validations.len());
        }
        form.set_field_value(2, "other".to_string());
        assert_eq!(form.fields.len(), 5);
        form.set_field_value(2, String::new());
        assert_eq!(form.fields.len(), 5);
        assert!(constraints(&form).is_empty());
        form.set_field_value(3, "second".to_string());
        assert_eq!(form.fields.len(), 6);
        assert_eq!(form.child_references[&5].foreign_key, "return_invoice_id");
        assert_eq!(form.child_references[&4].foreign_key, "invoice_id");
    }
}
