mod tests {
    use crate::executor::handler::tests::PageOutcomeExt as _;
    use super::*;
    use anyhow::Result;

    fn make_state() -> AdminState {
        AdminState {
            profiles: vec!["finance".to_string()],
            current_tables: vec![
                AdminTableEntry {
                    id: 7,
                    name: "invoice".to_string(),
                },
                AdminTableEntry {
                    id: 8,
                    name: "customer".to_string(),
                },
            ],
            current_columns: vec!["total".to_string(), "tax".to_string()],
            selected_profile_index: Some(0),
            selected_table_index: Some(0),
            ..AdminState::default()
        }
    }

    fn make_app_state() -> Result<AppState> {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);

        AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
    }

    #[test]
    fn add_logic_requires_selected_column() {
        let mut state = make_state();

        let result = state.handle_button(AdminButton::AddLogic.into()).unwrap();

        match result.app_action() {
            Some(AppAction::ShowDialog { title, message, .. }) => {
                assert_eq!(title, "No Column Selected");
                assert_eq!(message, "Please select a column first to add logic.");
            }
            other => panic!("expected missing-column dialog, got {:?}", other),
        }
    }

    #[test]
    fn add_logic_uses_selected_column_from_admin_panel() {
        let mut state = make_state();
        state.selected_column_index = Some(1);

        let result = state.handle_button(AdminButton::AddLogic.into()).unwrap();

        match result.app_action() {
            Some(AppAction::OpenAddLogic {
                profile_name,
                table_id,
                table_name,
                target_column,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_id, 7);
                assert_eq!(table_name, "invoice");
                assert_eq!(target_column, "tax");
            }
            other => panic!("expected open-add-logic action, got {:?}", other),
        }
    }

    #[test]
    fn selecting_profile_updates_application_workspace() {
        let mut state = make_state();
        let app_state = make_app_state().expect("app state should build");
        state.selected_profile_index = None;
        state.profile_list_state.select(Some(0));

        let result = state
            .handle_action(
                &app_state,
                &FocusTarget::SectionItem {
                    section: AdminSection::Profiles as usize,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .unwrap();

        assert_eq!(state.selected_profile_index, Some(0));
        assert!(matches!(
            result.app_action(),
            Some(AppAction::SetSelectedProfile {
                profile_name: Some(ref profile_name),
            }) if profile_name == "finance"
        ));
    }

    #[test]
    fn deselecting_profile_restores_global_workspace() {
        let mut state = make_state();
        let app_state = make_app_state().expect("app state should build");
        state.profile_list_state.select(Some(0));

        let result = state
            .handle_action(
                &app_state,
                &FocusTarget::SectionItem {
                    section: AdminSection::Profiles as usize,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .unwrap();

        assert_eq!(state.selected_profile_index, None);
        assert!(matches!(
            result.app_action(),
            Some(AppAction::SetSelectedProfile { profile_name: None })
        ));
    }

    #[test]
    fn selecting_tables_keeps_active_table_single_but_tracks_multiple() {
        let mut state = make_state();
        let app_state = make_app_state().expect("app state should build");

        state.table_list_state.select(Some(0));
        let _ = state
            .handle_action(
                &app_state,
                &FocusTarget::SectionItem {
                    section: AdminSection::Tables as usize,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .unwrap();
        state.table_list_state.select(Some(1));
        let _ = state
            .handle_action(
                &app_state,
                &FocusTarget::SectionItem {
                    section: AdminSection::Tables as usize,
                    item: 1,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .unwrap();

        assert_eq!(state.selected_table_index, Some(1));
        assert_eq!(state.selected_table_indices, vec![0, 1]);
    }

    #[test]
    fn export_uses_all_selected_tables() {
        let mut state = make_state();
        state.selected_table_indices = vec![0, 1];

        let result = state.handle_button(AdminButton::Export.into()).unwrap();

        match result.app_action() {
            Some(AppAction::OpenExport {
                profile_name,
                table_name,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_name, "invoice, customer");
            }
            other => panic!("expected open-export action, got {:?}", other),
        }
    }

    #[test]
    fn import_uses_all_selected_tables() {
        let mut state = make_state();
        state.selected_table_indices = vec![0, 1];

        let result = state.handle_button(AdminButton::Import.into()).unwrap();

        match result.app_action() {
            Some(AppAction::OpenImport {
                profile_name,
                table_name,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_name, "invoice, customer");
            }
            other => panic!("expected open-import action, got {:?}", other),
        }
    }

    #[test]
    fn import_with_profile_only_uses_all_profile_tables() {
        let mut state = make_state();

        let result = state.handle_button(AdminButton::Import.into()).unwrap();

        match result.app_action() {
            Some(AppAction::OpenImport {
                profile_name,
                table_name,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_name, "invoice, customer");
            }
            other => panic!("expected open-import action, got {:?}", other),
        }
    }

    #[test]
    fn add_validation_uses_selected_column_from_admin_panel() {
        let mut state = make_state();
        state.selected_column_index = Some(0);

        let result = state
            .handle_button(AdminButton::AddValidation.into())
            .unwrap();

        match result.app_action() {
            Some(AppAction::OpenAddValidation {
                profile_name,
                table_id,
                table_name,
                target_column,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_id, 7);
                assert_eq!(table_name, "invoice");
                assert_eq!(target_column, "total");
            }
            other => panic!("expected open-add-validation action, got {:?}", other),
        }
    }

    #[test]
    fn add_rule_opens_rules_page_for_selected_profile() {
        let mut state = make_state();

        let result = state.handle_button(AdminButton::AddRule.into()).unwrap();

        match result.app_action() {
            Some(AppAction::OpenAddValidationSet { profile_name }) => {
                assert_eq!(profile_name, "");
            }
            other => panic!("expected open-add-validation-set action, got {:?}", other),
        }
    }

    #[test]
    fn add_rule_opens_rules_page_without_selected_profile() {
        let mut state = make_state();
        state.selected_profile_index = None;

        let result = state.handle_button(AdminButton::AddRule.into()).unwrap();

        match result.app_action() {
            Some(AppAction::OpenAddValidationSet { profile_name }) => {
                assert_eq!(profile_name, "");
            }
            other => panic!("expected open-add-validation-set action, got {:?}", other),
        }
    }

    #[test]
    fn add_table_without_selected_profile_opens_new_profile_flow() {
        let mut state = make_state();
        state.selected_profile_index = None;

        let result = state.handle_button(AdminButton::AddTable.into()).unwrap();

        match result.app_action() {
            Some(AppAction::OpenAddTable { profile_name }) => {
                assert!(profile_name.is_empty());
            }
            other => panic!("expected open-add-table action, got {:?}", other),
        }
    }

    #[test]
    fn picker_toggle_requests_admin_picker_side_effect() {
        let mut state = make_state();
        let app_state = make_app_state().expect("app state should build");

        let result = state
            .handle_action(
                &app_state,
                &FocusTarget::Section(AdminSection::Profiles as usize),
                &ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::PickerToggle,
                )),
            )
            .unwrap();

        assert!(matches!(
            result.app_action(),
            Some(AppAction::OpenAdminPicker)
        ));
        assert!(result.focus_intent().is_none());
    }
}
