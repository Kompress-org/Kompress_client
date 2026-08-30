impl AddLogicPageState {
    pub fn build_dependency_picker(&self) -> PickerData {
        let mut current_column_entries = Vec::new();
        let mut table_entries = Vec::new();
        let mut linked_column_entries = Vec::new();
        let current_table = self.state.selected_table_name.as_deref();

        if let Some(table_name) = current_table {
            if let Some(columns) = self.state.table_columns_by_table.get(table_name) {
                for column in columns {
                    if !self.can_reference_current_column(column) {
                        continue;
                    }

                    current_column_entries.push(Self::build_reference_picker_entry(
                        "current column",
                        table_name,
                        Some(column),
                        self.state.column_type_for(table_name, column),
                        &format!("@{}", column),
                        "same table",
                    ));
                }
            }
        }

        for table_name in &self.state.available_table_names {
            table_entries.push(Self::build_table_picker_entry(table_name));

            for (operation, label) in [
                ("count_rows", "related row count"),
                ("exists", "related row existence"),
            ] {
                linked_column_entries.push(Self::build_reference_picker_entry(
                    label,
                    table_name,
                    None,
                    None,
                    &format!("@{}({} via )", operation, table_name),
                    "aggregate",
                ));
            }

            linked_column_entries.push(Self::build_reference_picker_entry(
                "linked table prefix",
                table_name,
                None,
                None,
                &format!("@{}.", table_name),
                "dependency",
            ));

            if let Some(columns) = self.state.table_columns_by_table.get(table_name) {
                for column in columns {
                    linked_column_entries.push(Self::build_reference_picker_entry(
                        "linked column",
                        table_name,
                        Some(column),
                        self.state.column_type_for(table_name, column),
                        &format!("@{}.{}", table_name, column),
                        "dependency",
                    ));

                    let column_type = self.state.column_type_for(table_name, column);
                    let normalized_type = column_type.unwrap_or_default().to_ascii_lowercase();
                    let mut operations = vec!["count", "count_distinct"];
                    if normalized_type == "int"
                        || normalized_type == "money"
                        || normalized_type == "numeric"
                    {
                        operations.splice(0..0, ["sum", "min", "max"]);
                    } else if normalized_type == "boolean" {
                        operations.splice(0..0, ["any", "all"]);
                    }
                    for operation in operations {
                        linked_column_entries.push(Self::build_reference_picker_entry(
                            "related aggregate",
                            table_name,
                            Some(column),
                            column_type,
                            &format!("@{}({}.{} via )", operation, table_name, column),
                            "aggregate",
                        ));
                    }
                }
            }
        }

        let mut picker = PickerData::with_entries(current_column_entries.clone())
            .with_field_weights(client_field_weights());
        picker.title = Some(crate::tr!("picker-logic-refs-title"));
        picker.query_placeholder = crate::tr!("picker-logic-refs-placeholder");
        picker.empty_preview = crate::tr!("picker-no-logic-refs-match");
        picker.set_scopes(vec![
            PickerScope::new(
                "table",
                crate::tr!("object-type-table"),
                vec!["table".to_string()],
            )
            .with_completion_key("table")
            .with_value_token_limit(1),
            PickerScope::new(
                "column",
                crate::tr!("object-type-column"),
                vec!["column".to_string()],
            )
            .with_aliases(["col"])
            .with_completion_key("column")
            .with_value_token_limit(1),
            PickerScope::new(
                "kind",
                crate::tr!("object-type-kind"),
                vec!["reference_kind".to_string()],
            )
            .with_completion_key("reference_kind")
            .with_value_token_limit(1),
        ]);
        let add_logic_mode =
            AddLogicPickerState::new(current_column_entries, table_entries, linked_column_entries);
        picker.set_add_logic_mode(add_logic_mode);
        picker
    }

    fn can_reference_current_column(&self, column: &str) -> bool {
        !matches!(column, "id" | "deleted" | "created_at" | "row_revision")
            && column != self.state.target_column.trim()
    }

    fn build_table_picker_entry(table_name: &str) -> PickerEntry {
        PickerEntry::new(
            table_name,
            vec![
                format!("table     {}", table_name),
                "select to complete %table".to_string(),
            ],
        )
        .with_fields(vec![
            PickerField::new("kind", ADD_LOGIC_PICKER_TABLE_KIND),
            PickerField::new("table", table_name),
            PickerField::new("column", ""),
        ])
    }

    pub fn rebuild_selected_table_picker_entries(
        picker: &mut PickerData,
        table_name: &str,
        columns: &[String],
        column_types: &std::collections::HashMap<String, String>,
    ) {
        let has_kind_scope =
            parse_add_logic_picker_command_query(&picker.input.text()).has_command(&["kind"]);
        let entries = {
            let Some(mode) = picker.add_logic_mode_mut() else {
                return;
            };

            mode.linked_column_entries
                .retain(|entry| !Self::entry_table_matches(entry, table_name));

            mode.linked_column_entries
                .push(Self::build_reference_picker_entry(
                    "linked table prefix",
                    table_name,
                    None,
                    None,
                    &format!("@{}.", table_name),
                    "dependency",
                ));

            for column in columns {
                let column_type = column_types.get(column).map(String::as_str);
                mode.linked_column_entries
                    .push(Self::build_reference_picker_entry(
                        "linked column",
                        table_name,
                        Some(column),
                        column_type,
                        &format!("@{}.{}", table_name, column),
                        "dependency",
                    ));
            }

            mode.selected_table = Some(table_name.to_string());
            mode.linked_column_entries
                .iter()
                .filter(|entry| Self::entry_table_matches(entry, table_name))
                .filter(|entry| {
                    has_kind_scope
                        || entry.fields.iter().any(|field| {
                            field.key == "reference_kind" && field.value == "linked column"
                        })
                })
                .cloned()
                .collect()
        };

        picker.set_entries(entries);
    }

    fn entry_table_matches(entry: &PickerEntry, table_name: &str) -> bool {
        entry
            .fields
            .iter()
            .any(|field| field.key == "table" && field.value == table_name)
    }

    fn build_reference_picker_entry(
        kind: &str,
        table_name: &str,
        column: Option<&str>,
        column_type: Option<&str>,
        reference: &str,
        scope: &str,
    ) -> PickerEntry {
        let column_label = column.unwrap_or("");
        let label = if column_label.is_empty() {
            table_name.to_string()
        } else {
            column_label.to_string()
        };
        let type_label = column_type
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("unknown");
        let preview_lines = vec![
            format!("type      {}", type_label),
            format!("table     {}", table_name),
            format!(
                "column    {}",
                if column_label.is_empty() {
                    "pending"
                } else {
                    column_label
                }
            ),
            format!("reference {}", reference),
            format!("kind      {}", kind),
        ];

        PickerEntry::new(label, preview_lines).with_fields(vec![
            PickerField::new("kind", ADD_LOGIC_PICKER_KIND),
            PickerField::new("reference", reference),
            PickerField::new("table", table_name),
            PickerField::new("column", column_label),
            PickerField::new("type", type_label),
            PickerField::new("reference_kind", kind),
            PickerField::new("scope", scope),
        ])
    }

    pub fn refresh_dependency_picker_entries(picker: &mut PickerData) {
        let query = picker.input.text();
        let parsed = parse_add_logic_picker_command_query(&query);
        let has_table_scope = parsed.has_command(&["table"]);
        let has_kind_scope = parsed.has_command(&["kind"]);

        let entries = {
            let Some(mode) = picker.add_logic_mode_mut() else {
                return;
            };
            let scoped_table = Self::table_scope_value(&query, &mode.table_entries);

            if !has_table_scope {
                mode.selected_table = None;
                mode.selected_column = None;
                mode.current_column_entries.clone()
            } else if let Some(selected_table) =
                scoped_table.or_else(|| mode.selected_table.clone())
            {
                mode.selected_table = Some(selected_table.clone());
                let column_entries = mode
                    .linked_column_entries
                    .iter()
                    .filter(|entry| {
                        entry
                            .fields
                            .iter()
                            .any(|field| field.key == "table" && field.value == selected_table)
                    })
                    .filter(|entry| {
                        has_kind_scope
                            || entry.fields.iter().any(|field| {
                                field.key == "reference_kind" && field.value == "linked column"
                            })
                    })
                    .cloned()
                    .collect::<Vec<_>>();

                if let Some((_, column_name)) =
                    Self::reference_column_context_value(&query, &column_entries)
                {
                    mode.selected_column = Some(column_name.clone());
                    Vec::new()
                } else {
                    mode.selected_column = None;
                    column_entries
                }
            } else {
                mode.selected_column = None;
                mode.table_entries.clone()
            }
        };

        picker.set_entries(entries);
    }

    pub fn selected_dependency_reference(picker: &PickerData) -> Option<String> {
        let entry = picker.selected_entry()?;
        let kind = entry
            .fields
            .iter()
            .find(|field| field.key == "kind")
            .map(|field| field.value.as_str())?;
        if kind != ADD_LOGIC_PICKER_KIND {
            return None;
        }

        let reference = entry
            .fields
            .iter()
            .find(|field| field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD)
            .map(|field| field.value.clone())?;

        Some(reference)
    }

    fn reference_column_context_value(
        query: &str,
        entries: &[PickerEntry],
    ) -> Option<(String, String)> {
        let column_name = Self::completed_reference_column_query_value(query)?;
        entries
            .iter()
            .find(|entry| {
                entry.fields.iter().any(|field| {
                    field.key == "column" && field.value == column_name && !field.value.is_empty()
                })
            })
            .and_then(|entry| {
                let table_name = entry
                    .fields
                    .iter()
                    .find(|field| field.key == "table")
                    .map(|field| field.value.clone())?;
                Some((table_name, column_name))
            })
    }

    fn completed_reference_column_query_value(query: &str) -> Option<String> {
        let parsed = parse_add_logic_picker_command_query(query);
        let tokens = parsed.tokens();
        let candidate_index = if parsed.ends_with_whitespace() {
            tokens.len().checked_sub(1)?
        } else if tokens
            .last()
            .is_some_and(|token| token.chars().all(|ch| ch.is_ascii_digit()))
        {
            tokens.len().checked_sub(2)?
        } else {
            return None;
        };
        let candidate = tokens[candidate_index].as_str();
        if candidate.starts_with('%') || candidate.chars().all(|ch| ch.is_ascii_digit()) {
            return None;
        }

        let previous = candidate_index
            .checked_sub(1)
            .and_then(|index| tokens.get(index));
        match previous.map(String::as_str) {
            Some("%column") => {}
            Some("%table") | Some("%kind") => return None,
            _ => {
                let last_scope = tokens[..candidate_index]
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, token)| token.starts_with('%'));
                if let Some((scope_index, scope)) = last_scope {
                    match scope.as_str() {
                        "%kind" | "%column" => return None,
                        "%table" if scope_index + 1 >= candidate_index => return None,
                        _ => {}
                    }
                }
            }
        }

        Some(candidate.to_string())
    }

    fn table_scope_value(query: &str, table_entries: &[PickerEntry]) -> Option<String> {
        let parsed = parse_add_logic_picker_command_query(query);
        let tokens = parsed.tokens();
        for (index, token) in tokens.iter().enumerate() {
            if token != "%table" {
                continue;
            }

            let table_name = tokens.get(index + 1)?;
            let table_value_is_complete =
                tokens.get(index + 2).is_some() || parsed.ends_with_whitespace();
            if !table_value_is_complete {
                return None;
            }

            return table_entries
                .iter()
                .find(|entry| {
                    entry
                        .fields
                        .iter()
                        .any(|field| field.key == "table" && field.value == *table_name)
                })
                .map(|entry| entry.label.clone());
        }

        None
    }

}
