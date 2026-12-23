mod tests {
    use super::*;
    use crate::table_scope::TableScope;
    use common::proto::kompress::table_definition::ProfileTreeResponse;
    use common::proto::kompress::table_definition::profile_tree_response::{Dependency, Profile, Table};
    use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
    use std::sync::Arc;

    fn build_app_state() -> AppState {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);
        let mut app_state = AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
        .expect("app state should build");

        app_state.profile_tree = ProfileTreeResponse {
            shared_profile_name: "backend-owned-shared-profile".to_string(),
            enabled_modules: Default::default(),
            profiles: vec![
                Profile {
                    name: "finance".to_string(),
                    tables: vec![
                        Table {
                            id: 1,
                            name: "invoice".to_string(),
                            depends_on: ["customer", "department"]
                                .into_iter()
                                .map(|table_name| Dependency {
                                    table_name: table_name.to_string(),
                                    column_name: table_name.to_string(),
                                })
                                .collect(),
                            row_display_columns: vec!["id".to_string()],
                            table_kind: common::proto::kompress::table_definition::ManagedTableKind::Dynamic.into(),
                            global: false,
                            profile_name: "finance".to_string(),
                            qr_input_config: None,
                            group: None,
                        },
                        Table {
                            id: 2,
                            name: "customer".to_string(),
                            depends_on: vec![],
                            row_display_columns: vec!["id".to_string()],
                            table_kind: common::proto::kompress::table_definition::ManagedTableKind::Dynamic.into(),
                            global: false,
                            profile_name: "finance".to_string(),
                            qr_input_config: None,
                            group: None,
                        },
                    ],
                },
                Profile {
                    name: "ops".to_string(),
                    tables: vec![Table {
                        id: 3,
                        name: "shipment".to_string(),
                        depends_on: vec![],
                        row_display_columns: vec!["id".to_string()],
                        table_kind: common::proto::kompress::table_definition::ManagedTableKind::Dynamic.into(),
                        global: false,
                        profile_name: "ops".to_string(),
                        qr_input_config: None,
                        group: None,
                    }],
                },
            ],
        };

        app_state.schema_cache.insert(
            "finance.invoice".to_string(),
            Arc::new(TableStructureResponse {
                columns: vec![
                    TableColumn {
                        column_id: 1,
                        name: "id".to_string(),
                        data_type: "int8".to_string(),
                        is_primary_key: true,
                        ..TableColumn::default()
                    },
                    TableColumn {
                        column_id: 2,
                        name: "amount".to_string(),
                        data_type: "numeric".to_string(),
                        ..TableColumn::default()
                    },
                ],
                ..TableStructureResponse::default()
            }),
        );

        app_state
    }

    #[test]
    fn admin_picker_includes_profile_table_dependency_and_column_entries() {
        let app_state = build_app_state();
        let admin_state = AdminState {
            selected_profile_index: Some(0),
            selected_table_index: Some(0),
            ..AdminState::default()
        };

        let picker = build_admin_picker(&app_state, &admin_state);

        assert_eq!(picker.title.as_deref(), Some("admin objects"));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "profile" && f.value == "finance")
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "table" && f.value == "invoice")
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "dependency" && f.value.contains("customer"))
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "column" && f.value.contains("amount"))
        }));
    }

    #[test]
    fn profile_catalog_picker_preserves_global_table_ownership() {
        let app_state = build_app_state();
        let catalog = TableCatalog {
            scope: TableScope::from_path_component("finance"),
            tables: vec![
                Table {
                    id: 1,
                    name: "invoice".to_string(),
                    global: false,
                    profile_name: "finance".to_string(),
                    ..Table::default()
                },
                Table {
                    id: 4,
                    name: "currency".to_string(),
                    global: true,
                    profile_name: app_state.profile_tree.shared_profile_name.clone(),
                    ..Table::default()
                },
            ],
        };

        let picker = build_admin_picker_for_catalog(&app_state, &catalog, None, &[]);

        let currency = picker
            .rows
            .entries()
            .iter()
            .find(|entry| {
                entry
                    .fields
                    .iter()
                    .any(|field| field.key == "table" && field.value == "currency")
            })
            .expect("global table should remain visible in the profile catalog picker");
        assert!(currency.fields.iter().any(|field| {
            field.key == "profile"
                && field.value == app_state.profile_tree.shared_profile_name.as_str()
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry.fields.iter().any(|field| {
                field.key == "profile" && field.value == "finance"
            })
        }));
    }

    #[test]
    fn profile_object_picker_contains_only_the_server_scoped_profile() {
        let app_state = build_app_state();

        let picker =
            build_admin_picker_for_profile(&app_state, "finance", Some("invoice"), &[]);

        assert!(picker.rows.entries().iter().all(|entry| {
            entry
                .fields
                .iter()
                .any(|field| field.key == "profile" && field.value == "finance")
        }));
        assert!(!picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|field| field.key == "table" && field.value == "shipment")
        }));
        assert!(picker.admin_object_mode_ref().is_some_and(|mode| {
            mode.table_entries.iter().all(|entry| {
                entry
                    .fields
                    .iter()
                    .any(|field| field.key == "profile" && field.value == "finance")
            })
        }));
    }
}
