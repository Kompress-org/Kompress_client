use crate::pages::admin::admin::state::AdminState;
use crate::picker::{PickerData, PickerEntry};
use crate::state::app::state::AppState;

pub fn build_dependencies_picker(
    app_state: &AppState,
    admin_state: &AdminState,
) -> PickerData {
    let mut entries = Vec::new();
    let selected_profile_index = admin_state.selected_profile_index;

    if let Some(profile_index) = selected_profile_index {
        if let Some(profile) = app_state.profile_tree.profiles.get(profile_index) {
            for (table_index, table) in profile.tables.iter().enumerate() {
                entries.push(PickerEntry::new(
                    table.name.clone(),
                    build_dependency_preview_lines(
                        &profile.name,
                        &table.name,
                        &table.depends_on,
                    ),
                ));

                let _ = table_index;
            }
        }
    } else {
        for profile in &app_state.profile_tree.profiles {
            for table in &profile.tables {
                entries.push(PickerEntry::new(
                    format!("{}/{}", profile.name, table.name),
                    build_dependency_preview_lines(
                        &profile.name,
                        &table.name,
                        &table.depends_on,
                    ),
                ));
            }
        }
    }

    let mut picker = PickerData::with_entries(entries);
    picker.title = Some("Dependencies".to_string());
    picker.empty_preview = "No dependencies to preview.".to_string();

    picker.selected_index = if let Some(table_index) = admin_state.selected_table_index {
        if picker.entries.is_empty() {
            None
        } else {
            Some(table_index.min(picker.entries.len().saturating_sub(1)))
        }
    } else if picker.entries.is_empty() {
        None
    } else {
        Some(0)
    };

    picker
}

fn build_dependency_preview_lines(
    profile_name: &str,
    table_name: &str,
    dependencies: &[String],
) -> Vec<String> {
    let mut lines = vec![
        format!("Profile: {}", profile_name),
        format!("Table: {}", table_name),
        String::new(),
        "Depends On".to_string(),
    ];

    if dependencies.is_empty() {
        lines.push("  none".to_string());
    } else {
        lines.extend(
            dependencies
                .iter()
                .map(|dependency| format!("  {}", dependency)),
        );
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_definition::profile_tree_response::{
        Profile, Table,
    };
    use common::proto::komp_ac::table_definition::ProfileTreeResponse;

    fn build_app_state() -> AppState {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let mut app_state = AppState::new(
            login_tx,
            register_tx,
            save_table_tx,
            save_logic_tx,
            save_form_tx,
        )
        .expect("app state should build");

        app_state.profile_tree = ProfileTreeResponse {
            profiles: vec![Profile {
                name: "finance".to_string(),
                tables: vec![
                    Table {
                        id: 1,
                        name: "invoice".to_string(),
                        depends_on: vec!["customer".to_string(), "department".to_string()],
                    },
                    Table {
                        id: 2,
                        name: "customer".to_string(),
                        depends_on: vec![],
                    },
                ],
            }],
        };

        app_state
    }

    #[test]
    fn dependencies_picker_uses_selected_profile_tables() {
        let app_state = build_app_state();
        let admin_state = AdminState {
            selected_profile_index: Some(0),
            selected_table_index: Some(0),
            ..AdminState::default()
        };

        let picker = build_dependencies_picker(&app_state, &admin_state);

        assert_eq!(picker.title.as_deref(), Some("Dependencies"));
        assert_eq!(picker.selected_index, Some(0));
        assert_eq!(picker.entries.len(), 2);
        assert_eq!(picker.entries[0].label, "invoice");
        assert!(picker.entries[0]
            .preview_lines
            .iter()
            .any(|line| line == "  customer"));
        assert!(picker.entries[0]
            .preview_lines
            .iter()
            .any(|line| line == "  department"));
    }
}
