fn query_matches_existing_row_option_prefix(query: &str, picker: &PickerData) -> bool {
    if parse_form_picker_command_query(query).has_command(&["data", "order_by"]) {
        return false;
    }
    if parse_form_row_command(query, false).is_some() {
        return false;
    }

    let Some(entry) = picker.selected_entry() else {
        return false;
    };

    let has_record_id = entry
        .fields
        .iter()
        .any(|field| field.key == "record_id" && field.value.parse::<i64>().is_ok());
    let has_row_target = entry
        .fields
        .iter()
        .any(|field| matches!(field.key.as_str(), "table" | "target"));

    has_record_id && has_row_target && query_suffix_matches_row_option(query, entry)
}

fn query_suffix_matches_row_option(query: &str, entry: &PickerEntry) -> bool {
    let tokens = query.split_whitespace().collect::<Vec<_>>();
    if tokens.is_empty() {
        return false;
    }

    let option_texts = row_option_match_texts(entry);
    (0..tokens.len()).any(|start| {
        if tokens[start].starts_with('%') {
            return false;
        }

        let suffix = tokens[start..].join(" ").to_ascii_lowercase();
        option_texts.iter().any(|option_text| {
            !suffix.is_empty() && option_text.to_ascii_lowercase().starts_with(&suffix)
        })
    })
}

fn row_option_match_texts(entry: &PickerEntry) -> Vec<String> {
    let mut texts = vec![entry.label.clone()];
    texts.extend(
        entry
            .fields
            .iter()
            .filter(|field| field.key == "completion")
            .map(|field| field.value.clone()),
    );
    texts
}

fn row_option_completion_text(label: &str) -> String {
    let char_count = label.chars().count();
    if char_count <= FORM_PICKER_COMPLETION_MAX_CHARS {
        return label.to_string();
    }

    let keep = FORM_PICKER_COMPLETION_MAX_CHARS
        .saturating_sub(FORM_PICKER_COMPLETION_ELLIPSIS.chars().count());
    let mut truncated = label.chars().take(keep).collect::<String>();
    truncated.push_str(FORM_PICKER_COMPLETION_ELLIPSIS);
    truncated
}

fn build_form_picker_query_context(
    app_state: &AppState,
    path: &str,
    available_columns: &[String],
) -> FormPickerQueryContext {
    let Some(form_state) = app_state.form_state_for_path_ref(path) else {
        return FormPickerQueryContext {
            available_columns: available_columns.to_vec(),
            ..Default::default()
        };
    };

    let target_links = form_state
        .fields
        .iter()
        .filter(|field| field.is_link && !form_state.inactive_script(&field.data_key))
        .filter_map(|field| {
            Some(FormPickerTargetLink {
                column_name: field.data_key.clone(),
                display_name: field.display_name.clone(),
                target_table: field.link_target_table.clone()?,
            })
        })
        .collect::<Vec<_>>();

    let mut columns_by_table = HashMap::new();
    for link in &target_links {
        let cache_key = format!("{}.{}", form_state.profile_name, link.target_table);
        if let Some(schema) = app_state.schema_cache.get(&cache_key) {
            columns_by_table.insert(
                link.target_table.clone(),
                column_options_from_schema(schema),
            );
        } else if let Some(column_types) = form_state.table_column_types.get(&link.target_table) {
            let mut columns = column_types.iter()
                .filter(|(_, kind)| !kind.is_child_reference())
                .map(|(name, _)| name.clone()).collect::<Vec<_>>();
            columns.retain(|column| {
                !PICKER_IGNORED_KEYS.contains(&column.as_str())
                    && !column.chars().all(|ch| ch.is_ascii_digit())
            });
            columns.sort();
            columns_by_table.insert(
                link.target_table.clone(),
                columns
                    .into_iter()
                    .map(|column| FormPickerColumnOption {
                        display_name: column.clone(),
                        search_name: column,
                    })
                    .collect(),
            );
        }
    }

    FormPickerQueryContext {
        available_columns: available_columns.to_vec(),
        target_links,
        columns_by_table,
    }
}

fn target_schema_is_missing(
    app_state: &AppState,
    profile_name: &str,
    query: &str,
    context: &FormPickerQueryContext,
) -> bool {
    let Some(target) = target_value_from_query(query) else {
        return false;
    };
    let Some(link) = resolve_target_link(&target, context) else {
        return false;
    };
    let cache_key = format!("{}.{}", profile_name, link.target_table);
    !app_state.schema_cache.contains_key(&cache_key)
}

fn display_name_for_hit(hit: &Hit) -> String {
    display_name_for_hit_with_identifier(hit, hit.id)
}

fn display_name_for_hit_with_identifier(hit: &Hit, identifier: impl std::fmt::Display) -> String {
    crate::link_display::link_display(&crate::link_display::hit_display_parts(hit), identifier)
}

fn remap_hit_content_for_display(
    content: HashMap<String, String>,
    hit: &Hit,
    columns_by_table: &HashMap<String, Vec<FormPickerColumnOption>>,
) -> HashMap<String, String> {
    let Some(columns) = columns_by_table.get(&hit.table_name) else {
        return content;
    };

    let physical_to_display = columns
        .iter()
        .map(|column| (column.search_name.as_str(), column.display_name.as_str()))
        .collect::<HashMap<_, _>>();

    content
        .into_iter()
        .map(|(key, value)| {
            let display_key = physical_to_display
                .get(key.as_str())
                .copied()
                .unwrap_or(key.as_str())
                .to_string();
            (display_key, value)
        })
        .collect()
}

fn parse_hit_content(hit: &Hit) -> HashMap<String, String> {
    let Ok(json) = serde_json::from_str::<HashMap<String, JsonValue>>(&hit.content_json) else {
        return HashMap::new();
    };

    json.into_iter()
        .map(|(key, value)| (key, json_value_to_string(&value)))
        .collect()
}

fn json_value_to_string(value: &JsonValue) -> String {
    match value {
        JsonValue::Null => String::new(),
        JsonValue::Bool(value) => value.to_string(),
        JsonValue::Number(value) => value.to_string(),
        JsonValue::String(value) => value.clone(),
        JsonValue::Array(values) => values
            .iter()
            .map(json_value_to_string)
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        JsonValue::Object(_) => value.to_string(),
    }
}
