use super::FormState;
use crate::buffer::{AppView, BufferState, PaneEditors};
use crate::editor_instance::EditorInstanceId;
use crate::focus_manager::{ClientFocusManager, FocusIntent, FocusManagerExt};
use crate::navigation::{NavigationCoordinator, NavigationEvent, Router};
use crate::picker::{ClientPickerExt, PickerData};
use crate::state::app::state::AppState;
use common::proto::komp_ac::search::ColumnConstraint;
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
    let fields = source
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
    let mut form = FormState::new(
        source.profile_name.clone(),
        source.table_name.clone(),
        fields,
    );
    form.is_search = true;
    form.owner_profile = source.owner_profile.clone();
    form.table_column_types = source.table_column_types.clone();
    form
}

pub fn constraints(form: &FormState) -> Vec<ColumnConstraint> {
    form.fields
        .iter()
        .zip(&form.values)
        .enumerate()
        .filter_map(|(index, (field, value))| {
            komp_app::picker_query::search_field_constraint(
                &field.data_key,
                value,
                field.is_link && form.link_display_map.contains_key(&index),
            )
        })
        .collect()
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
    let mut form = search_form(source);
    if let Some(filter) = &source.last_filter {
        for (field, value) in form.fields.iter().zip(&mut form.values) {
            if let Some(constraint) = filter.constraints.iter().find(|constraint| constraint.column == field.data_key) {
                *value = constraint.query.clone();
            }
        }
    }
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
    use common::proto::komp_ac::search::MatchMode;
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
        assert!(form.carry_rules.is_empty());
        assert!(form.carry_mappings.is_empty());
        assert!(form.sticky_values.is_empty());
        assert!(!form.is_computed_field(0));
        assert!(form.field_semantic(0).is_none());
        assert!(form.supports_suggestions(1));
        form.set_field_value(0, "12.".to_string());
        form.recompute_unsaved_changes();
        assert!(!form.has_unsaved_changes());
        assert_eq!(source.values, vec!["150", "42"]);
        let filters = constraints(&form);
        assert_eq!(filters.len(), 1);
        assert_eq!(filters[0].column, "amount");
        assert_eq!(filters[0].query, "12.");
    }

    #[test]
    fn selected_fk_is_exact_and_editing_or_clearing_removes_the_selection() {
        let mut form = search_form(&source());
        form.set_field_value(1, "42".to_string());
        form.link_display_map.insert(1, "Acme:42".to_string());
        assert_eq!(constraints(&form)[0].mode, MatchMode::Exact as i32);
        form.set_field_value(1, "4".to_string());
        assert_eq!(constraints(&form)[0].mode, MatchMode::Fuzzy as i32);
        form.set_field_value(1, "  ".to_string());
        assert!(constraints(&form).is_empty());
    }
}
