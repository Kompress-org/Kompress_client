use crate::pages::admin::admin::state::AdminState;
use crate::picker::{PickerData, PickerEntry, PickerField, PickerScope};
use crate::state::app::state::AppState;

pub fn build_dependencies_picker(app_state: &AppState, admin_state: &AdminState) -> PickerData {
    let mut entries = Vec::new();
    let selected_profile_index = admin_state.selected_profile_index;

    if let Some(profile_index) = selected_profile_index {
        if let Some(profile) = app_state.profile_tree.profiles.get(profile_index) {
            for table in &profile.tables {
                entries.push(build_dependency_entry(
                    &profile.name,
                    &table.name,
                    &table.depends_on,
                ));
            }
        }
    } else {
        for profile in &app_state.profile_tree.profiles {
            for table in &profile.tables {
                entries.push(build_dependency_entry(
                    &profile.name,
                    &table.name,
                    &table.depends_on,
                ));
            }
        }
    }

    let mut picker = PickerData::with_entries(entries);
    picker.title = Some("dependencies".to_string());
    picker.query_placeholder = "search tables or use %table, %profile, %dep".to_string();
    picker.empty_preview = "No dependencies to preview.".to_string();
    picker.set_scopes(vec![
        PickerScope::new(
            "table",
            "Table",
            vec!["label".to_string(), "table".to_string()],
        ),
        PickerScope::new("profile", "Profile", vec!["profile".to_string()]),
        PickerScope::new("dep", "Dependency", vec!["dependency".to_string()]),
    ]);
    picker.set_selected_source_index(admin_state.selected_table_index);
    picker
}

fn build_dependency_entry(
    profile_name: &str,
    table_name: &str,
    dependencies: &[String],
) -> PickerEntry {
    let dependency_summary = if dependencies.is_empty() {
        "none".to_string()
    } else {
        dependencies.join(" ")
    };

    PickerEntry::new(
        table_name.to_string(),
        build_dependency_preview_lines(profile_name, table_name, dependencies),
    )
    .with_fields(vec![
        PickerField::new("table", table_name),
        PickerField::new("profile", profile_name),
        PickerField::new("dependency", dependency_summary),
    ])
}

fn build_dependency_preview_lines(
    profile_name: &str,
    table_name: &str,
    dependencies: &[String],
) -> Vec<String> {
    let mut lines = vec![
        format!("profile {}", profile_name),
        format!("table   {}", table_name),
        String::new(),
        "depends_on".to_string(),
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
    use common::proto::komp_ac::table_definition::profile_tree_response::{Profile, Table};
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

        assert_eq!(picker.title.as_deref(), Some("dependencies"));
        assert_eq!(picker.selected_filtered_index, Some(0));
        assert_eq!(picker.source_entries.len(), 2);
        assert_eq!(picker.source_entries[0].label, "invoice");
        assert!(picker.source_entries[0]
            .preview_lines
            .iter()
            .any(|line| line == "  customer"));
        assert!(picker.source_entries[0]
            .preview_lines
            .iter()
            .any(|line| line == "  department"));
    }
}
