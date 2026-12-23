mod relationship_tests {
    use super::{
        DirectSourceResolution, PrintPathResolution, PrintState, PrintTarget, array_row_prototype,
        direct_source_for_target, enabled_templates, shortest_print_path, target_table_and_column,
        targets_from_field_paths,
    };
    use common::proto::kompress::document_data::DocumentTemplateVersion;
    use common::proto::kompress::table_definition::{
        ProfileTreeResponse,
        profile_tree_response::{Dependency, Profile, Table},
    };
    use std::collections::HashMap;

    #[test]
    fn enabled_server_templates_populate_the_picker_with_fields_and_version_ids() {
        let enabled = vec![
            DocumentTemplateVersion {
                id: 17,
                template_name: "invoice".to_string(),
                field_paths: vec!["invoice.number".to_string()],
                ..Default::default()
            },
            DocumentTemplateVersion {
                id: 23,
                template_name: "receipt".to_string(),
                ..Default::default()
            },
        ];

        let templates = enabled_templates(&enabled);

        assert_eq!(templates.len(), 2);
        assert_eq!(templates[0].name, "invoice");
        assert_eq!(templates[0].template_version_id, Some(17));
        assert_eq!(templates[0].field_paths, vec!["invoice.number"]);
        assert_eq!(templates[1].name, "receipt");
        assert_eq!(templates[1].template_version_id, Some(23));
    }

    #[test]
    fn typst_contract_paths_become_mapping_targets_without_sample_json() {
        let targets = targets_from_field_paths(&[
            "invoice.number".to_string(),
            "products[].name".to_string(),
            "products[].allocations[].quantity".to_string(),
        ]);

        assert_eq!(
            targets
                .iter()
                .map(|target| (target.path.as_str(), target.value_type.as_str(), target.mappable))
                .collect::<Vec<_>>(),
            vec![
                ("invoice", "object", false),
                ("invoice.number", "string", true),
                ("products[]", "array", false),
                ("products[].name", "string", true),
                ("products[].allocations[]", "array", false),
                ("products[].allocations[].quantity", "string", true),
            ]
        );
    }

    fn table(name: &str, parents: &[&str]) -> Table {
        Table {
            id: 0,
            name: name.to_string(),
            // These fixtures name each link after the table it points at.
            depends_on: parents
                .iter()
                .map(|parent| Dependency {
                    table_name: (*parent).to_string(),
                    column_name: (*parent).to_string(),
                })
                .collect(),
            row_display_columns: vec!["id".to_string()],
            table_kind: common::proto::kompress::table_definition::ManagedTableKind::Dynamic.into(),
            global: false,
            profile_name: "test_profile".to_string(),
            qr_input_config: None,
            group: None,
        }
    }

    fn tree(tables: Vec<Table>) -> ProfileTreeResponse {
        ProfileTreeResponse {
            shared_profile_name: "backend-owned-shared-profile".to_string(),
            enabled_modules: Default::default(),
            profiles: vec![Profile {
                name: "sales".to_string(),
                tables,
            }],
        }
    }

    #[test]
    fn classifies_child_to_parent_as_automatic() {
        let tree = tree(vec![
            table("customer", &[]),
            table("invoice", &["customer"]),
        ]);

        let resolution = direct_source_for_target(&tree, "sales", "invoice", "customer.name");

        let DirectSourceResolution::Unique {
            table,
            column,
            path,
        } = resolution
        else {
            panic!("expected unique parent source");
        };
        assert_eq!(table, "customer");
        assert_eq!(column, "name");
        assert_eq!(path.len(), 1);
        assert!(path[0].to_parent);
        assert_eq!(path[0].fk_column, "customer");
    }

    #[test]
    fn classifies_parent_to_children_as_selection_required() {
        let tree = tree(vec![table("invoice", &[]), table("products", &["invoice"])]);

        let resolution =
            direct_source_for_target(&tree, "sales", "invoice", "products[].description");

        let DirectSourceResolution::Unique {
            table,
            column,
            path,
        } = resolution
        else {
            panic!("expected unique child source");
        };
        assert_eq!(table, "products");
        assert_eq!(column, "description");
        assert_eq!(path.len(), 1);
        assert!(!path[0].to_parent);
        assert_eq!(path[0].fk_column, "invoice");
    }

    #[test]
    fn rejects_equally_short_ambiguous_paths() {
        let links = vec![
            ("invoice".to_string(), "buyer".to_string(), "buyer".to_string()),
            (
                "invoice".to_string(),
                "seller".to_string(),
                "seller".to_string(),
            ),
            (
                "buyer".to_string(),
                "country".to_string(),
                "country".to_string(),
            ),
            (
                "seller".to_string(),
                "country".to_string(),
                "country".to_string(),
            ),
        ];

        assert!(matches!(
            shortest_print_path("invoice", "country", &links),
            PrintPathResolution::Ambiguous
        ));
    }

    #[test]
    fn reports_direct_but_unconnected_source() {
        let tree = tree(vec![table("invoice", &[]), table("warehouse", &[])]);

        assert!(matches!(
            direct_source_for_target(&tree, "sales", "invoice", "warehouse.name"),
            DirectSourceResolution::NotConnected { .. }
        ));
    }

    #[test]
    fn array_picker_uses_table_from_json_path() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![PrintTarget {
            path: "products[].name".to_string(),
            value_type: "string".to_string(),
            depth: 1,
            mappable: true,
        }];
        state.selected_target_index = Some(0);

        assert_eq!(
            state.selected_array_path_and_table(),
            Some(("products[]".to_string(), "products".to_string()))
        );
    }

    #[test]
    fn parses_only_table_column_target_paths() {
        assert_eq!(
            target_table_and_column("invoice.number"),
            Some(("invoice".to_string(), "number".to_string()))
        );
        assert_eq!(
            target_table_and_column("products[].name"),
            Some(("products".to_string(), "name".to_string()))
        );
        assert_eq!(target_table_and_column("invoice.address.street"), None);
        assert_eq!(target_table_and_column("number"), None);
    }

    #[test]
    fn selected_rows_keep_unresolved_sample_fields_for_final_editing() {
        let sample = serde_json::json!({
            "products": [{"name": "", "manual_note": "adjust me"}]
        });

        assert_eq!(
            array_row_prototype(&sample, "products[]"),
            Some(serde_json::json!({"name": "", "manual_note": "adjust me"}))
        );
    }

    #[test]
    fn unresolved_count_only_includes_unmapped_leaf_targets() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![
            PrintTarget {
                path: "invoice".to_string(),
                value_type: "object".to_string(),
                depth: 0,
                mappable: false,
            },
            PrintTarget {
                path: "invoice.number".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
            PrintTarget {
                path: "customer.name".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
        ];
        state.mappings.insert(
            "invoice.number".to_string(),
            super::PrintSource::CurrentField {
                field: "number".to_string(),
            },
        );

        assert_eq!(state.unresolved_target_count(), 1);
    }

    #[test]
    fn only_unmapped_and_unconnected_targets_are_exposed_for_the_data_menu() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![
            PrintTarget {
                path: "invoice.number".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
            PrintTarget {
                path: "manual_note".to_string(),
                value_type: "string".to_string(),
                depth: 0,
                mappable: true,
            },
            PrintTarget {
                path: "items[].name".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
            PrintTarget {
                path: "invoice".to_string(),
                value_type: "object".to_string(),
                depth: 0,
                mappable: false,
            },
        ];
        state.mapping_notes.insert(
            "invoice.number".to_string(),
            "not connected: invoice.number".to_string(),
        );
        state.mapping_notes.insert(
            "items[].name".to_string(),
            "connected to items.name; select child rows".to_string(),
        );
        state.connected_targets.insert("items[].name".to_string());
        assert_eq!(
            state.unresolved_target_data_menu(),
            Some((
                "Unconnected print fields".to_string(),
                vec![
                    (
                        "invoice.number".to_string(),
                        "not connected: invoice.number".to_string()
                    ),
                    ("manual_note".to_string(), "string".to_string())
                ]
            ))
        );

        state
            .mappings
            .insert("invoice.number".to_string(), super::PrintSource::Empty);
        assert_eq!(
            state.unresolved_target_data_menu(),
            Some((
                "Unconnected print fields".to_string(),
                vec![("manual_note".to_string(), "string".to_string())]
            ))
        );

        state
            .mappings
            .insert("manual_note".to_string(), super::PrintSource::Empty);
        assert_eq!(state.unresolved_target_data_menu(), None);
    }

    #[test]
    fn array_target_accepts_multiple_child_rows_for_typst_loops() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![PrintTarget {
            path: "products[].name".to_string(),
            value_type: "string".to_string(),
            depth: 1,
            mappable: true,
        }];
        state.selected_target_index = Some(0);

        for (record_id, name) in [(10, "A"), (11, "B")] {
            state
                .add_selected_array_row(
                    "sales".to_string(),
                    "products".to_string(),
                    record_id,
                    HashMap::from([("name".to_string(), name.to_string())]),
                )
                .unwrap();
        }

        let rows = state.selected_array_rows.get("products[]").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].record_id, 10);
        assert_eq!(rows[1].record_id, 11);
        assert_eq!(state.unresolved_target_count(), 0);
    }
}
