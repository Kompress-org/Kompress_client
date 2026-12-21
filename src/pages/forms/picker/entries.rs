fn build_picker_entries(
    current_table_name: &str,
    search_scope: FormPickerSearchScope,
    target_column: Option<&str>,
    target_id_query: bool,
    column_filters: &[String],
    columns_by_table: &HashMap<String, Vec<FormPickerColumnOption>>,
    hits: &[Hit],
    position_order: bool,
    order_value: &str,
    base_offset: u32,
) -> Vec<PickerEntry> {
    hits.iter()
        .enumerate()
        .map(|(index, hit)| {
            let mut entry = build_picker_entry(
                current_table_name,
                search_scope,
                target_column,
                target_id_query,
                column_filters,
                columns_by_table,
                hit,
                position_order,
            );
            entry.fields.push(PickerField::new("order_by", order_value));
            entry.fields.push(PickerField::new(
                "filter_offset",
                u64::from(base_offset)
                    .saturating_add(u64::try_from(index).unwrap_or(u64::MAX))
                    .to_string(),
            ));
            entry
        })
        .collect()
}

fn build_picker_entry(
    current_table_name: &str,
    search_scope: FormPickerSearchScope,
    target_column: Option<&str>,
    _target_id_query: bool,
    column_filters: &[String],
    columns_by_table: &HashMap<String, Vec<FormPickerColumnOption>>,
    hit: &Hit,
    position_order: bool,
) -> PickerEntry {
    let content = parse_hit_content(hit);
    let content = remap_hit_content_for_display(content, hit, columns_by_table);
    let display = display_name_for_hit(hit);
    let label = if position_order && target_column.is_none() {
        hit.position
            .map(|position| display_name_for_hit_with_identifier(hit, position))
            .unwrap_or_else(|| display.clone())
    } else if target_column.is_some() {
        display.clone()
    } else {
        match search_scope {
            FormPickerSearchScope::CurrentTable => display.clone(),
            FormPickerSearchScope::ProfileWide if hit.table_name == current_table_name => {
                display.clone()
            }
            FormPickerSearchScope::ProfileWide => format!("{}: {}", hit.table_name, display),
        }
    };
    let aggregate = content
        .iter()
        .filter(|(key, _)| !PICKER_IGNORED_KEYS.contains(&key.as_str()))
        .map(|(_, value)| value.clone())
        .collect::<Vec<_>>()
        .join(" ");

    let mut preview_lines = vec![
        format!("table {}", hit.table_name),
        format!("id    {}", hit.id),
    ];

    if let Some(position) = hit.position {
        preview_lines.push(format!("position {}", position));
    }

    if hit.score > 0.0 {
        preview_lines.push(format!("score {:.3}", hit.score));
    }

    preview_lines.push(String::new());
    preview_lines.push("data".to_string());
    if content.is_empty() {
        preview_lines.push("  (empty)".to_string());
    } else {
        let mut ordered = content.iter().collect::<Vec<_>>();
        ordered.sort_by(|left, right| left.0.cmp(&right.0));
        preview_lines.extend(
            ordered
                .into_iter()
                .map(|(key, value)| format!("  {} : {}", key, value)),
        );
    }

    let mut states = hit.field_states.iter().collect::<Vec<_>>();
    states.sort_by_key(|(name, _)| *name);
    for (name, state) in states {
        if let Some(label) = super::conversion_info::state_label(state).unwrap_or_else(|error| Some(error)) {
            preview_lines.push(format!("  {name} · {label}"));
        }
    }
    let mut fields = vec![
        PickerField::new("field_states", serde_json::to_string(&hit.field_states).unwrap_or_default()),
        PickerField::new("value_overrides", serde_json::to_string(&hit.value_overrides).unwrap_or_default()),
        PickerField::new("form_preview", serde_json::to_string(&content).unwrap_or_default()),
        PickerField::new("record_id", hit.id.to_string()),
        PickerField::new("record_position", hit.position.map(|position| position.to_string()).unwrap_or_default()),
        PickerField::new("table", &hit.table_name),
        PickerField::new("data", aggregate),
        PickerField::new("completion", row_option_completion_text(&label)),
        PickerField::new(
            "row_display_values",
            serde_json::to_string(&hit.row_display_values).unwrap_or_default(),
        ),
    ];
    if let Some(target_column) = target_column {
        fields.push(PickerField::new("target", target_column));
    }
    fields.extend(
        column_filters
            .iter()
            .map(|column| PickerField::new("column", column)),
    );
    fields.extend(
        content
            .into_iter()
            .map(|(key, value)| PickerField::new(key, value)),
    );

    PickerEntry::new(label, preview_lines).with_fields(fields)
}

fn build_target_picker_entries(context: &FormPickerQueryContext) -> Vec<PickerEntry> {
    context
        .target_links
        .iter()
        .map(|link| {
            PickerEntry::new(
                format!("{} -> {}", link.column_name, link.target_table),
                vec![
                    "reference target".to_string(),
                    format!("column {}", link.column_name),
                    format!("table  {}", link.target_table),
                ],
            )
            .with_fields(vec![
                PickerField::new("kind", "target_option"),
                PickerField::new("target", &link.column_name),
                PickerField::new("table", &link.target_table),
                PickerField::new(
                    "data",
                    format!("{} {}", link.column_name, link.target_table),
                ),
            ])
        })
        .collect()
}

fn build_target_column_picker_entries(
    target_column: Option<&str>,
    columns: &[String],
) -> Vec<PickerEntry> {
    let Some(target_column) = target_column else {
        return Vec::new();
    };

    columns
        .iter()
        .map(|column| {
            PickerEntry::new(
                column.clone(),
                vec![
                    "target table column".to_string(),
                    format!("target {}", target_column),
                    format!("column {}", column),
                ],
            )
            .with_fields(vec![
                PickerField::new("kind", "target_column_option"),
                PickerField::new("target", target_column),
                PickerField::new("column", column),
                PickerField::new("data", column),
            ])
        })
        .collect()
}

async fn perform_form_picker_search(
    grpc_client: &mut GrpcClient,
    profile_name: String,
    table_filter: Option<String>,
    parsed_query: ParsedFormPickerQuery,
    linked: Vec<common::proto::kompress::search::LinkedConstraint>,
    children: Vec<common::proto::kompress::search::ChildConstraint>,
    limit: u32,
    offset: Option<u32>,
    order: SearchOrder,
) -> Result<Vec<Hit>> {
    let response = grpc_client
        .search(
            profile_name,
            table_filter,
            parsed_query.free_query,
            parsed_query.must,
            linked,
            children,
            Some(limit),
            offset,
            Some(order),
        )
        .await
        .context("Form picker search failed")?;

    Ok(response.hits)
}

async fn perform_form_picker_position_lookup(
    grpc_client: &mut GrpcClient,
    profile_name: String,
    table_name: String,
    position: i64,
) -> Result<Vec<Hit>> {
    let position = i32::try_from(position).context("Picker row position is too large")?;
    let response = grpc_client
        .get_table_data_by_position(profile_name, table_name.clone(), position)
        .await
        .context("Failed to load picker row by position")?;
    let id = response
        .data
        .get("id")
        .and_then(|value| value.parse::<i64>().ok())
        .context("Picker row did not include a valid id")?;
    let content_json =
        serde_json::to_string(&response.data).context("Failed to serialize picker row data")?;

    Ok(vec![Hit {
        id,
        score: 1.0,
        content_json,
        table_name,
        row_display_values: response.row_display_values,
        row_display_columns: response.row_display_columns,
        value_overrides: response.value_overrides,
        field_states: response.field_states,
        position: Some(position as u64),
        ..Default::default()
    }])
}
