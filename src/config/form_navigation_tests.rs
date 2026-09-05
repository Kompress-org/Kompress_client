mod tests {
    use super::*;

    fn temporary_config(contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "komp_ac_form_navigation_{}_{}.toml",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn the_shipped_default_file_parses() {
        let shipped = config(include_str!("../../default_form_navigation.toml"));
        assert_eq!(
            shipped.unfiltered_navigation,
            UnfilteredNavigationMode::Id
        );
        assert_eq!(
            shipped.cursor.row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start)
        );
        assert_eq!(
            shipped.cursor.column,
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start)
        );
    }

    #[test]
    fn a_table_can_override_the_global_unfiltered_navigation_mode() {
        let config = config(
            r#"
                unfiltered_navigation = "position"

                [tables."sales/invoices"]
                unfiltered_navigation = "id"
            "#,
        );

        assert_eq!(
            config.unfiltered_navigation_for_table("sales/customers"),
            UnfilteredNavigationMode::Position
        );
        assert_eq!(
            config.unfiltered_navigation_for_table("sales/invoices"),
            UnfilteredNavigationMode::Id
        );
    }

    fn config(contents: &str) -> FormNavigationConfig {
        let config = toml::from_str::<FormNavigationConfig>(contents).unwrap();
        config.validate().unwrap();
        config
    }

    #[test]
    fn carry_picker_mappings_round_trip_and_require_sources_for_copy() {
        let config = config(r#"
            [tables."sales/orders".transfers.self.description]
            source = "number"
            rule = "copy"
            [tables."sales/orders".transfers."link:customers/customer_id".created]
            rule = "today"
        "#);
        let decoded: FormNavigationConfig = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert_eq!(decoded, config);
        let invalid: FormNavigationConfig = toml::from_str(r#"
            [tables."sales/orders".transfers.self.description]
            rule = "copy"
        "#).unwrap();
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn carry_picker_save_preserves_cursor_other_tables_and_unchanged_rule_comments() {
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
        }
        let original = r#"
            [tables."sales/orders".cursor]
            row = "end" # keep cursor comment
            [tables."sales/orders".fields]
            number = "copy" # keep field comment
            [tables."sales/other".fields]
            amount = "clear" # keep other table
        "#;
        let file = Cleanup(temporary_config(original));
        let mut rules = config(original);
        rules.tables.get_mut("sales/orders").unwrap().transfers.insert("self".to_string(), BTreeMap::from([
            ("description".to_string(), CarryMapping { source: Some("number".to_string()), rule: FieldBehaviour::Copy }),
        ]));
        rules.persist_carry_picker(&file.0, "sales/orders").unwrap();
        let saved = std::fs::read_to_string(&file.0).unwrap();
        assert!(saved.contains("# keep cursor comment"));
        assert!(saved.contains("# keep field comment"));
        assert!(saved.contains("# keep other table"));
        assert_eq!(config(&saved), rules);
        rules.set_field_for_table("sales/orders", "description", None);
        rules.persist_table_fields(&file.0, "sales/orders").unwrap();
        assert_eq!(FormNavigationConfig::load_from_path(&file.0).unwrap(), rules);
    }

    #[test]
    fn child_carry_maps_fields_per_relationship() {
        let config = config(r#"
            [tables."sales/orders".children."items/orders_id"]
            accounting_date = "order_date"
            [tables."sales/orders".children."items/source_order_id"]
            description = "name"
        "#);
        let children = &config.tables["sales/orders"].children;
        assert_eq!(children["items/orders_id"]["accounting_date"], "order_date");
        assert_eq!(children["items/source_order_id"]["description"], "name");
    }

    #[test]
    fn child_carry_rejects_incomplete_relationships_and_blank_fields() {
        for contents in [
            "[tables.\"sales/orders\".children.items]\ndate = \"date\"",
            "[tables.\"sales/orders\".children.\"items/orders_id\"]\ndate = \" \"",
            "[tables.\"sales/orders\".children.\"items/orders_id\"]\n\"\" = \"date\"",
        ] {
            assert!(toml::from_str::<FormNavigationConfig>(contents).unwrap().validate().is_err());
        }
    }

    #[test]
    fn a_table_inherits_the_global_cursor_and_keeps_its_own_fields() {
        let config = config(
            r#"
                [cursor]
                row = "preserve"
                column = "preserve"

                [tables."sales/invoice_lines".fields]
                document_number = "copy"
                line_number = "+1"
            "#,
        );

        assert_eq!(
            config.cursor_for_table("sales/invoice_lines").row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Preserve)
        );
        assert_eq!(
            config.fields_for_table("sales/invoice_lines")["line_number"],
            FieldBehaviour::Increment
        );
        assert!(config.fields_for_table("sales/customers").is_empty());
    }

    #[test]
    fn a_table_cursor_overrides_the_global_one() {
        let config = config(
            r#"
                [cursor]
                row = "start"
                column = "start"

                [tables."sales/invoices".cursor]
                row = { field = "document_number" }
                column = "end"
            "#,
        );

        assert_eq!(
            config.cursor_for_table("sales/invoices").row,
            FormCursorRowPlacement::Field {
                field: "document_number".to_string()
            }
        );
        assert_eq!(
            config.cursor_for_table("sales/invoices").column,
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End)
        );
        assert_eq!(
            config.cursor_for_table("sales/customers").row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start)
        );
    }

    #[test]
    fn start_is_the_default_for_both_axes() {
        let config = FormNavigationConfig::default();
        assert_eq!(
            config.cursor_for_table("p/t").row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start)
        );
        assert_eq!(
            config.cursor_for_table("p/t").column,
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start)
        );
    }

    #[test]
    fn a_numeric_column_round_trips() {
        assert_eq!(
            config("[cursor]\nrow = \"end\"\ncolumn = 12\n")
                .cursor_for_table("p/t")
                .column,
            FormCursorColumnPlacement::Column(12)
        );
    }

    #[test]
    fn setting_a_table_cursor_back_to_the_global_one_stops_overriding_it() {
        let mut config = FormNavigationConfig::default();
        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End),
        );
        assert!(config.tables["sales/invoices"].cursor.is_some());

        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start),
        );
        assert!(config.tables.is_empty());
    }

    #[test]
    fn every_token_round_trips_through_toml() {
        for behaviour in FieldBehaviour::ALL {
            let contents = format!(
                "[tables.\"p/t\".fields]\namount = \"{}\"\n",
                behaviour.as_str()
            );
            assert_eq!(
                config(&contents).fields_for_table("p/t")["amount"],
                behaviour
            );
            assert_eq!(FieldBehaviour::parse(behaviour.as_str()), Some(behaviour));
        }
    }

    #[test]
    fn an_unknown_token_is_rejected() {
        assert!(
            toml::from_str::<FormNavigationConfig>("[tables.\"p/t\".fields]\namount = \"carry\"\n")
                .is_err()
        );
    }

    #[test]
    fn editing_a_table_back_to_nothing_drops_its_override() {
        let mut config = FormNavigationConfig::default();
        config.set_field_for_table(
            "sales/invoices",
            "document_number",
            Some(FieldBehaviour::Copy),
        );
        assert!(config.tables.contains_key("sales/invoices"));

        config.set_field_for_table("sales/invoices", "document_number", None);
        assert!(config.tables.is_empty());
    }

    #[test]
    fn persistence_keeps_comments_and_writes_each_half_on_its_own() {
        let path = temporary_config(
            "# keep this comment\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Field {
                field: "quantity".to_string(),
            },
        );
        config.set_field_for_table(
            "sales/invoices",
            "document_number",
            Some(FieldBehaviour::Copy),
        );
        config.set_field_for_table(
            "sales/invoices",
            "line_number",
            Some(FieldBehaviour::Increment),
        );

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );
        // Saving the cursor leaves the field rules where they were: unwritten.
        assert!(!std::fs::read_to_string(&path).unwrap().contains("fields"));
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );

        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# keep this comment"));
        let reloaded = FormNavigationConfig::load_from_path(&path).unwrap();
        assert_eq!(
            reloaded.cursor_for_table("sales/invoices"),
            config.cursor_for_table("sales/invoices")
        );
        assert_eq!(
            reloaded.fields_for_table("sales/invoices"),
            config.fields_for_table("sales/invoices")
        );
        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedOverride
        );
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedOverride
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn clearing_both_halves_removes_the_table_from_the_file() {
        let path = temporary_config(
            "# global remains\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n\n[tables.\"sales/invoices\".cursor]\nrow = \"end\"\ncolumn = \"end\"\n\n[tables.\"sales/invoices\".fields]\ndocument_number = \"copy\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start),
        );
        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start),
        );
        config.clear_fields_for_table("sales/invoices");

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::RemovedOverride
        );
        // The table survives its cursor being removed, because its rules remain.
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("sales/invoices")
        );
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::RemovedOverride
        );

        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# global remains"));
        assert!(!saved.contains("sales/invoices"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_removed_field_rule_leaves_the_file_without_it() {
        let path = temporary_config(
            "[tables.\"sales/invoices\".fields]\ndocument_number = \"copy\"\nline_number = \"+1\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_field_for_table("sales/invoices", "line_number", None);

        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("document_number"));
        assert!(!saved.contains("line_number"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn an_untouched_table_does_not_rewrite_the_file() {
        let contents = "# untouched\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n";
        let path = temporary_config(contents);
        let config = FormNavigationConfig::load_from_path(&path).unwrap();

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedDefault
        );
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedDefault
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), contents);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_table_key_must_name_a_profile_and_a_table() {
        assert!(
            toml::from_str::<FormNavigationConfig>("[tables.invoices.fields]\namount = \"copy\"\n")
                .unwrap()
                .validate()
                .is_err()
        );
    }
}
