fn table_key(profile_name: &str, table_name: &str) -> String {
    format!("{profile_name}.{table_name}")
}

fn collect_cached_columns(
    app_state: &AppState,
    admin_state: &AdminState,
) -> HashMap<String, Vec<(String, String)>> {
    let mut columns_by_table = HashMap::new();

    for (cache_key, structure) in &app_state.schema_cache {
        let columns = structure
            .columns
            .iter()
            .filter(|column| !is_system_column(&column.name))
            .map(|column| (column.name.clone(), column.data_type.clone()))
            .collect::<Vec<_>>();
        columns_by_table.insert(cache_key.clone(), columns);
    }

    if let Some(profile_name) = admin_state
        .selected_profile_index
        .and_then(|index| admin_state.profiles.get(index))
        .cloned()
    {
        if let Some(table) = admin_state
            .selected_table_index
            .and_then(|index| admin_state.current_tables.get(index))
        {
            let key = table_key(&profile_name, &table.name);
            columns_by_table.entry(key).or_insert_with(|| {
                admin_state
                    .current_columns
                    .iter()
                    .cloned()
                    .map(|column| (column, "cached".to_string()))
                    .collect()
            });
        }
    }

    columns_by_table
}

fn collect_cached_scripts(app_state: &AppState) -> HashMap<String, Vec<FormTableScript>> {
    let mut scripts_by_table = HashMap::new();

    for editor in app_state.form_editor.values() {
        let form_state = editor.data_provider();
        if form_state.table_scripts.is_empty() {
            continue;
        }

        scripts_by_table.insert(
            table_key(&form_state.profile_name, &form_state.table_name),
            form_state.table_scripts.clone(),
        );
    }

    scripts_by_table
}

fn build_table_entry(
    profile_name: &str,
    table_name: &str,
    dependencies: &[String],
    columns: &[(String, String)],
    scripts: &[FormTableScript],
) -> PickerEntry {
    let dependency_summary = if dependencies.is_empty() {
        "none".to_string()
    } else {
        dependencies.join(" ")
    };
    let column_names = columns
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();
    let column_types = columns
        .iter()
        .map(|(_, data_type)| data_type.clone())
        .collect::<Vec<_>>();
    let script_targets = scripts
        .iter()
        .map(|script| script.target_column.clone())
        .collect::<Vec<_>>();
    let script_descriptions = scripts
        .iter()
        .filter_map(|script| {
            let description = script.description.trim();
            (!description.is_empty()).then(|| description.to_string())
        })
        .collect::<Vec<_>>();
    let script_code = scripts
        .iter()
        .map(|script| script.script.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let script_dependencies = scripts
        .iter()
        .flat_map(|script| script.dependencies.iter().map(script_dependency_summary))
        .collect::<Vec<_>>();

    let mut preview_lines = vec![
        format!("profile {}", profile_name),
        format!("table   {}", table_name),
        format!("deps    {}", dependencies.len()),
        format!("columns {}", columns.len()),
        format!("scripts {}", scripts.len()),
        String::new(),
        "depends_on".to_string(),
    ];

    if dependencies.is_empty() {
        preview_lines.push("  none".to_string());
    } else {
        preview_lines.extend(
            dependencies
                .iter()
                .map(|dependency| format!("  {}", dependency)),
        );
    }

    preview_lines.push(String::new());
    preview_lines.push("columns".to_string());
    if columns.is_empty() {
        preview_lines.push("  none".to_string());
    } else {
        preview_lines.extend(
            columns
                .iter()
                .map(|(column_name, column_type)| format!("  {} : {}", column_name, column_type)),
        );
    }

    preview_lines.push(String::new());
    preview_lines.push("scripts".to_string());
    if scripts.is_empty() {
        preview_lines.push("  none".to_string());
    } else {
        preview_lines.extend(
            scripts.iter().map(|script| {
                format!("  {} : {}", script.target_column, script.target_column_type)
            }),
        );
    }

    PickerEntry::new(table_name, preview_lines).with_fields(vec![
        PickerField::new("kind", "table"),
        PickerField::new("profile", profile_name),
        PickerField::new("table", table_name),
        PickerField::new("dependency", dependency_summary),
        PickerField::new("column", column_names.join(" ")),
        PickerField::new("datatype", column_types.join(" ")),
        PickerField::new("script", script_targets.join(" ")),
        PickerField::new("description", script_descriptions.join(" ")),
        PickerField::new("code", script_code),
        PickerField::new("script_dependency", script_dependencies.join(" ")),
    ])
}

fn script_dependency_summary(
    dependency: &crate::pages::forms::scripts::FormScriptDependency,
) -> String {
    match &dependency.kind {
        FormScriptDependencyKind::ColumnAccess { column } => {
            format!("{}.{}", dependency.target_table, column)
        }
        FormScriptDependencyKind::RelatedAggregate {
            operation,
            column,
            via_table,
        } => match column {
            Some(column) => format!(
                "{}({}.{}) via {}",
                operation, dependency.target_table, column, via_table
            ),
            None => format!(
                "{}({}) via {}",
                operation, dependency.target_table, via_table
            ),
        },
        FormScriptDependencyKind::QuantityEffect { operation, column } => {
            format!("{}({}.{})", operation, dependency.target_table, column)
        }
        FormScriptDependencyKind::Unsupported { dependency_type } => {
            format!("unsupported {}", dependency_type)
        }
    }
}

fn find_selected_table_entry_source_index(
    picker: &PickerData,
    admin_state: &AdminState,
) -> Option<usize> {
    let table_name = admin_state
        .selected_table_index
        .and_then(|index| admin_state.current_tables.get(index))
        .map(|table| table.name.as_str())?;
    let profile_name = admin_state
        .selected_profile_index
        .and_then(|index| admin_state.profiles.get(index))
        .map(|profile| profile.as_str())?;

    picker.rows.entries().iter().position(|entry| {
        let mut kind = None;
        let mut profile = None;
        let mut table = None;

        for field in &entry.fields {
            match field.key.as_str() {
                "kind" => kind = Some(field.value.as_str()),
                "profile" => profile = Some(field.value.as_str()),
                "table" => table = Some(field.value.as_str()),
                _ => {}
            }
        }

        kind == Some("table") && profile == Some(profile_name) && table == Some(table_name)
    })
}

fn admin_object_table_entries_for_query(
    mode: &AdminObjectPickerState,
    query: &str,
) -> Vec<PickerEntry> {
    if query_has_explicit_profile_scope(query) {
        mode.table_entries.clone()
    } else {
        profile_table_entries(&mode.table_entries, &mode.profile_name)
    }
}

fn profile_table_entries(entries: &[PickerEntry], profile_name: &str) -> Vec<PickerEntry> {
    entries
        .iter()
        .filter(|entry| entry_profile_matches(entry, profile_name))
        .cloned()
        .collect()
}

fn entry_profile_matches(entry: &PickerEntry, profile_name: &str) -> bool {
    entry
        .fields
        .iter()
        .any(|field| field.key == "profile" && field.value == profile_name)
}

fn query_has_explicit_profile_scope(query: &str) -> bool {
    parse_picker_command_query_with_specs(
        query,
        &[PickerCommandSpec::new(
            "profile",
            PickerCommandArgument::Required,
        )],
    )
    .clauses()
    .iter()
    .any(|clause| clause.is_command(&["profile"]))
}
