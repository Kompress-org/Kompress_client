mod child_carry_tests {
    use super::AppState;
    use crate::pages::forms::{FieldDefinition, FormFilter, FormState};
    use common::carry::{CarryDestination, CarryRule, CarryRuleKind, CarryTransfer, MyCarryRules};
    use std::collections::{BTreeMap, HashMap};
    use tokio::sync::mpsc;

    const PATH: &str = "sales/items";

    fn app() -> AppState {
        AppState::new(
            mpsc::channel(1).0,
            mpsc::channel(1).0,
            mpsc::channel(1).0,
            mpsc::channel(1).0,
            mpsc::channel(1).0,
            mpsc::channel(1).0,
            mpsc::channel(1).0,
            mpsc::channel(1).0,
        ).unwrap()
    }

    fn child(parent: &str, description: &str) -> FormState {
        let fields = ["orders_id", "description"].into_iter().map(|key| FieldDefinition {
            original_display_name: key.to_string(),
            display_name: key.to_string(),
            data_key: key.to_string(),
            field_type: common::field_type::FieldType::Text,
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }).collect();
        let mut form = FormState::new("sales".to_string(), "items".to_string(), fields);
        form.total_count = 2;
        form.active_filter = Some(FormFilter {
            linked: Vec::new(),
            children: Vec::new(),
            child_reference_profile: None,
            free_query: String::new(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::from([("orders_id".to_string(), parent.to_string())]),
        });
        form.begin_new_row();
        form.apply_carry_transfer(
            &BTreeMap::from([("description".to_string(), CarryRuleKind::Copy.rule("name"))]),
            &HashMap::from([("name".to_string(), description.to_string())]),
        ).unwrap();
        form
    }

    #[test]
    fn browsing_existing_children_preserves_the_new_draft_even_if_count_changes() {
        let mut app = app();
        app.replace_form_editor(PATH, child("42", "From parent"));
        app.form_state_for_path(PATH).unwrap()
            .set_field_value_with_mode(1, "User edited".to_string(), true);
        app.cache_form_draft_for_path(PATH);
        app.cache_form_draft_for_path(PATH);
        let form = app.form_state_for_path(PATH).unwrap();
        form.id = 17;
        form.current_position = 1;
        form.values[1] = "Existing child".to_string();
        form.sync_baseline();
        assert!(!app.apply_form_draft_for_current_row(PATH));
        app.cache_form_draft_for_path(PATH);
        let form = app.form_state_for_path(PATH).unwrap();
        form.total_count = 3;
        form.table_row_version = 2;
        let defaults = vec![CarryTransfer {
            destination: CarryDestination::This,
            fields: BTreeMap::from([("description".to_string(), CarryRule::Clear)]),
        }];
        form.carry_rules.defaults = defaults.clone();
        form.carry_rules.mine = Some(MyCarryRules { transfers: Vec::new(), seen_defaults: defaults });
        form.begin_new_row();
        assert!(app.apply_form_draft_for_current_row(PATH));
        let form = app.form_state_for_path_ref(PATH).unwrap();
        assert_eq!(form.id, 0);
        assert_eq!(form.current_position, 4);
        assert_eq!(form.values, vec!["42", "User edited"]);
        assert_eq!(form.table_row_version, 2);
        assert_eq!(form.carry_rules.defaults[0].fields["description"], CarryRule::Clear);
        assert!(form.carry_rules.mine.is_some());
        assert!(form.carry_rules.effective().is_empty());
        assert!(form.has_unsaved_changes());
        assert!(form.is_filter_locked_field(0));
    }

    #[test]
    fn reopening_a_parent_resumes_its_own_draft_and_discard_keeps_other_parents() {
        let mut app = app();
        app.replace_form_editor(PATH, child("42", "Draft A"));
        app.cache_form_draft_for_path(PATH);
        app.replace_form_editor(PATH, child("43", "Draft B"));
        assert!(!app.apply_form_draft_for_current_row(PATH));
        app.cache_form_draft_for_path(PATH);
        app.replace_form_editor(PATH, child("42", "New parent value"));
        assert!(app.apply_form_draft_for_current_row(PATH));
        assert_eq!(app.form_state_for_path_ref(PATH).unwrap().values[1], "Draft A");
        app.clear_form_draft_for_current_row(PATH);
        app.replace_form_editor(PATH, child("43", "New parent value"));
        assert!(app.apply_form_draft_for_current_row(PATH));
        assert_eq!(app.form_state_for_path_ref(PATH).unwrap().values[1], "Draft B");
    }

    #[test]
    fn existing_children_use_record_identity_instead_of_filtered_position() {
        let mut app = app();
        let mut form = child("42", "Edited existing child");
        form.id = 17;
        form.current_position = 1;
        app.replace_form_editor(PATH, form);
        app.cache_form_draft_for_path(PATH);
        let mut other = child("43", "Another parent's existing child");
        other.id = 18;
        other.current_position = 1;
        app.replace_form_editor(PATH, other);
        assert!(!app.apply_form_draft_for_current_row(PATH));
    }

    #[test]
    fn saving_a_child_removes_its_new_entry_draft_without_removing_another_parents() {
        let mut app = app();
        app.replace_form_editor(PATH, child("43", "Other draft"));
        app.cache_form_draft_for_path(PATH);
        app.replace_form_editor(PATH, child("42", "Saved draft"));
        app.cache_form_draft_for_path(PATH);
        let form = app.form_state_for_path_ref(PATH).unwrap().clone();
        let draft_keys = AppState::draft_keys_for_form(PATH, &form);
        crate::pages::forms::event::apply_async_save_result(&mut app,
            crate::pages::forms::logic::AsyncFormSaveResult {
                reload_warning: None,
                field_state_labels: HashMap::new(),
                affected_records: Vec::new(),
                path: PATH.to_string(),
                draft_keys,
                editor_instance: crate::editor_instance::EditorInstanceId::canonical(PATH.to_string()),
                outcome: crate::pages::forms::logic::SaveOutcome::CreatedNew(19),
                edit_version: form.edit_version,
                id: 19,
                row_revision: 1,
                total_count: 3,
                current_position: 3,
                values: form.values,
                stored_row_data: form.stored_row_data,
                related_row_cache: form.related_row_cache,
                value_overrides: form.value_overrides,
                script_dependency_cache: form.script_dependency_cache,
                link_display_map: form.link_display_map,
                resolved_links: form.resolved_links,
                accepted_rate_dates: form.accepted_rate_dates,
                conversion_proofs: form.conversion_proofs,
                changed_rates: form.changed_rates,
                table_column_types: form.table_column_types,
                profile_name: "sales".to_string(),
                previous_journal_id: None,
                journal_id: None,
            });
        app.form_state_for_path(PATH).unwrap().begin_new_row();
        assert!(!app.apply_form_draft_for_current_row(PATH));
        app.replace_form_editor(PATH, child("43", "New value"));
        assert!(app.apply_form_draft_for_current_row(PATH));
        assert_eq!(app.form_state_for_path_ref(PATH).unwrap().values[1], "Other draft");
    }

    #[test]
    fn a_save_brings_back_the_link_labels_it_refreshed() {
        let mut app = app();
        let mut form = child("42", "Saved");
        form.id = 19;
        form.link_display_map.insert(0, "100.00:1".to_string());
        app.replace_form_editor(PATH, form);
        let form = app.form_state_for_path_ref(PATH).unwrap().clone();

        crate::pages::forms::event::apply_async_save_result(&mut app,
            crate::pages::forms::logic::AsyncFormSaveResult {
                reload_warning: None,
                field_state_labels: HashMap::new(),
                affected_records: Vec::new(),
                path: PATH.to_string(),
                draft_keys: Vec::new(),
                editor_instance: crate::editor_instance::EditorInstanceId::canonical(PATH.to_string()),
                outcome: crate::pages::forms::logic::SaveOutcome::UpdatedExisting,
                edit_version: form.edit_version,
                id: 19,
                row_revision: 2,
                total_count: 1,
                current_position: 1,
                values: form.values,
                stored_row_data: form.stored_row_data,
                related_row_cache: form.related_row_cache,
                value_overrides: form.value_overrides,
                script_dependency_cache: form.script_dependency_cache,
                link_display_map: HashMap::from([(0, "100.00:2".to_string())]),
                resolved_links: form.resolved_links,
                accepted_rate_dates: form.accepted_rate_dates,
                conversion_proofs: form.conversion_proofs,
                changed_rates: form.changed_rates,
                table_column_types: form.table_column_types,
                profile_name: "sales".to_string(),
                previous_journal_id: None,
                journal_id: None,
            });

        let form = app.form_state_for_path_ref(PATH).unwrap();
        assert_eq!(form.link_display_map[&0], "100.00:2");
    }

    #[test]
    fn a_saved_row_becomes_the_stored_row_even_when_edited_since() {
        let mut app = app();
        let mut form = child("42", "Saved");
        form.id = 19;
        app.replace_form_editor(PATH, form);
        let form = app.form_state_for_path_ref(PATH).unwrap().clone();
        app.form_state_for_path(PATH).unwrap()
            .set_field_value_with_mode(1, "Edited after save".to_string(), true);
        let saved_row = HashMap::from([
            ("id".to_string(), "19".to_string()),
            ("description".to_string(), "Saved".to_string()),
        ]);
        finish_pending_save(&mut app, form, saved_row.clone());

        let form = app.form_state_for_path_ref(PATH).unwrap();
        assert_eq!(form.stored_row_data, saved_row);
        assert_eq!(form.baseline_values[1], "Saved");
        assert_eq!(form.values[1], "Edited after save");
        assert!(form.has_unsaved_changes());
        assert!(form.baseline_manual.is_empty());
    }

    fn finish_pending_save(app: &mut AppState, form: FormState, saved_row: HashMap<String, String>) {
        use crate::pages::forms::logic::SaveOutcome;
        crate::pages::forms::event::apply_async_save_result(app,
            crate::pages::forms::logic::AsyncFormSaveResult {
                reload_warning: None,
                field_state_labels: HashMap::new(),
                affected_records: Vec::new(),
                path: PATH.to_string(),
                draft_keys: Vec::new(),
                editor_instance: crate::editor_instance::EditorInstanceId::canonical(PATH.to_string()),
                outcome: if form.id == 0 { SaveOutcome::CreatedNew(19) } else { SaveOutcome::UpdatedExisting },
                edit_version: form.edit_version,
                id: 19,
                row_revision: 2,
                total_count: 2,
                current_position: 1,
                values: form.values,
                stored_row_data: saved_row,
                related_row_cache: form.related_row_cache,
                value_overrides: form.value_overrides,
                script_dependency_cache: form.script_dependency_cache,
                link_display_map: form.link_display_map,
                resolved_links: form.resolved_links,
                accepted_rate_dates: form.accepted_rate_dates,
                conversion_proofs: form.conversion_proofs,
                changed_rates: form.changed_rates,
                table_column_types: form.table_column_types,
                profile_name: "sales".to_string(),
                previous_journal_id: None,
                journal_id: None,
            });
    }

    #[test]
    fn a_same_value_reset_during_an_async_save_is_still_pending_after_commit() {
        use crate::pages::forms::scripts::{FormOverride, mark_value_override, reset_value_override};
        for id in [0, 19] {
            let mut app = app();
            let mut form = child("42", "Bolt");
            form.id = id;
            form.linked_value_sources = vec![kompress_app::scripts::LinkedValueSource {
                link_column: "orders_id".into(),
                target_table: "orders".into(),
                columns: vec![kompress_app::scripts::CopiedColumn {
                    output: "description".into(), source: "name".into(), overridable: true,
                }],
            }];
            form.value_overrides.insert("description".into(), FormOverride {
                expected: Some("Bolt".into()), ..Default::default()
            });
            form.sync_baseline();
            mark_value_override(&mut form, 1);
            assert!(form.has_unsaved_changes());
            let pending = form.clone();
            assert!(reset_value_override(&mut form, 1));
            assert!(!form.has_unsaved_changes());
            app.replace_form_editor(PATH, form);
            finish_pending_save(&mut app, pending, HashMap::from([("description".into(), "Bolt".into())]));
            let form = app.form_state_for_path_ref(PATH).unwrap();
            assert_eq!(form.id, 19);
            assert_eq!(form.baseline_manual["description"], "Bolt");
            assert_eq!(form.values, form.baseline_values);
            assert!(form.has_unsaved_changes());
            assert_eq!(form.override_writes().unwrap()["description"], kompress_app::scripts::OverrideWrite::Automatic);
        }
    }
}

mod tests {
    use super::CommandBarState;

    fn command_bar() -> CommandBarState {
        CommandBarState::default()
    }

    #[test]
    fn command_submit_accepts_highlighted_completion() {
        for (input, completion) in [("them", "theme"), ("theme ab", "theme abc")] {
            let mut command_bar = command_bar();
            command_bar.input_mut().set_text(input);
            command_bar.set_completions(vec![
                tui_pages::CompletionEntry::new("abc", "").with_insert_text(completion),
            ]);

            assert_eq!(command_bar.submit(), completion);
            assert_eq!(command_bar.text(), completion);
            command_bar.clear();
            assert!(command_bar.history_previous());
            assert_eq!(command_bar.text(), completion);
        }
    }

    #[test]
    fn command_submit_keeps_the_cycled_completion() {
        let mut command_bar = command_bar();
        command_bar.input_mut().set_text("theme ab");
        command_bar.set_completions(vec![
            tui_pages::CompletionEntry::new("abc", "").with_insert_text("theme abc"),
            tui_pages::CompletionEntry::new("abd", "").with_insert_text("theme abd"),
        ]);
        assert!(command_bar.completion_next());
        assert!(command_bar.completion_next());

        assert_eq!(command_bar.submit(), "theme abd");
    }

    #[test]
    fn command_submit_preserves_unmatched_and_empty_input() {
        let mut command_bar = command_bar();
        command_bar.input_mut().set_text("theme custom");
        assert_eq!(command_bar.submit(), "theme custom");

        command_bar.clear();
        command_bar.set_completions(vec![tui_pages::CompletionEntry::new("save-version", "")]);
        assert_eq!(command_bar.submit(), "");
    }

    #[test]
    fn command_history_restores_the_draft_after_newest_entry() {
        let mut command_bar = command_bar();
        command_bar.input_mut().set_text("write");
        assert_eq!(command_bar.submit(), "write");
        command_bar.input_mut().set_text("theme gruvbox");
        assert_eq!(command_bar.submit(), "theme gruvbox");
        command_bar.input_mut().set_text("draft");

        assert!(command_bar.history_previous());
        assert_eq!(command_bar.text(), "theme gruvbox");
        assert!(command_bar.history_previous());
        assert_eq!(command_bar.text(), "write");
        assert!(command_bar.history_next());
        assert_eq!(command_bar.text(), "theme gruvbox");
        assert!(command_bar.history_next());
        assert_eq!(command_bar.text(), "draft");
    }
}
