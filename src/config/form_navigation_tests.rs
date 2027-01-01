mod tests {
    use super::*;

    fn temporary_config(contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "kompress_form_navigation_{}_{}.toml",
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
    fn carry_sections_are_rejected_by_navigation_config() {
        for section in ["fields", "children", "transfers"] {
            let contents = format!("[tables.\"sales/orders\".{section}]");
            assert!(toml::from_str::<FormNavigationConfig>(&contents).is_err());
        }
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
    fn cursor_persistence_preserves_navigation_overrides_and_comments() {
        let path = temporary_config(
            "# keep this comment\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n\n[tables.\"sales/invoices\"]\nunfiltered_navigation = \"position\" # keep navigation comment\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Field {
                field: "quantity".to_string(),
            },
        );
        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# keep this comment"));
        assert!(saved.contains("# keep navigation comment"));
        let reloaded = FormNavigationConfig::load_from_path(&path).unwrap();
        assert_eq!(
            reloaded.cursor_for_table("sales/invoices"),
            config.cursor_for_table("sales/invoices")
        );
        assert_eq!(
            reloaded.unfiltered_navigation_for_table("sales/invoices"),
            UnfilteredNavigationMode::Position
        );
        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedOverride
        );
        std::fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_cursor_is_saved_through_a_link() {
        let target = temporary_config("# linked\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n");
        let link = target.with_extension("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let mut config = FormNavigationConfig::load_from_path(&link).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::End),
        );
        assert_eq!(
            config
                .persist_table_cursor(&link, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );
        assert!(link.is_symlink());
        let saved = std::fs::read_to_string(&target).unwrap();
        assert!(saved.contains("# linked") && saved.contains("sales/invoices"));
        std::fs::remove_file(link).unwrap();
        std::fs::remove_file(target).unwrap();
    }

    #[test]
    fn clearing_the_only_cursor_override_removes_the_table_from_the_file() {
        let path = temporary_config(
            "# global remains\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n\n[tables.\"sales/invoices\".cursor]\nrow = \"end\"\ncolumn = \"end\"\n",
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

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::RemovedOverride
        );
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# global remains"));
        assert!(!saved.contains("sales/invoices"));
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
        assert_eq!(std::fs::read_to_string(&path).unwrap(), contents);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_table_key_must_name_a_profile_and_a_table() {
        assert!(
            toml::from_str::<FormNavigationConfig>("[tables.invoices.cursor]\nrow = \"end\"\n")
                .unwrap()
                .validate()
                .is_err()
        );
    }
}
