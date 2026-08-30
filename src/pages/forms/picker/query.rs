fn parse_form_picker_query(query: &str, context: &FormPickerQueryContext) -> ParsedFormPickerQuery {
    let valid_columns = context
        .available_columns
        .iter()
        .map(|column| column.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let parsed = parse_form_picker_command_query(query);
    let mut default_tokens: Vec<String> = Vec::new();
    let mut constraints = Vec::new();
    let mut column_filters = Vec::new();
    let mut table_filter = None;
    let mut target_column = None;
    let mut order = FormPickerOrder::default();
    let mut order_error = None;
    let mut saw_order_by = false;
    let mut allow_numeric_id_lookup = true;
    let mut clause_index = 0usize;

    while clause_index < parsed.clauses().len() {
        let clause = &parsed.clauses()[clause_index];
        if clause.is_command(&["order_by"]) {
            if saw_order_by {
                order_error = Some("%order_by may only be specified once".to_string());
                clause_index += 1;
                continue;
            }
            saw_order_by = true;
            let terms = clause.terms();
            if terms.len() != 2 {
                order_error = Some(
                    "%order_by requires exactly a column and direction (asc or desc)".to_string(),
                );
                clause_index += 1;
                continue;
            }
            let direction = match terms[1].to_ascii_lowercase().as_str() {
                "asc" => Some(SearchOrderDirection::Asc),
                "desc" => Some(SearchOrderDirection::Desc),
                _ => None,
            };
            if let Some(direction) = direction {
                order = FormPickerOrder {
                    column: terms[0].to_string(),
                    direction,
                };
            } else {
                order_error = Some(format!(
                    "invalid %order_by direction '{}'; expected asc or desc",
                    terms[1]
                ));
            }
            clause_index += 1;
            continue;
        }
        if clause.is_command(&["target"]) {
            let target = clause.argument_or_empty().to_string();
            if let Some(link) = resolve_target_link(&target, context) {
                table_filter = Some(link.target_table.clone());
                target_column = Some(link.column_name.clone());
            } else {
                default_tokens.push(target);
            }
            default_tokens.extend(clause.selection_query().iter().cloned());
            clause_index += 1;
            continue;
        }

        if clause.is_command(&["table"]) {
            let table_name = clause.argument_or_empty().trim().to_string();
            if !table_name.is_empty() {
                table_filter = Some(table_name);
            }
            default_tokens.extend(clause.selection_query().iter().cloned());
            clause_index += 1;
            continue;
        }

        if let Some(dynamic_column) = clause.command() {
            if !dynamic_column.is_empty()
                && !matches!(
                    dynamic_column,
                    "column" | "col" | "data" | "table" | "target"
                )
            {
                let terms = clause.terms();
                let value = terms.first().copied().unwrap_or("").trim().to_string();
                if !value.is_empty() {
                    let Some(column_option) = resolve_column_for_active_table(
                        dynamic_column,
                        table_filter.as_deref(),
                        context,
                    ) else {
                        default_tokens.push(format!("%{}", dynamic_column));
                        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
                        clause_index += 1;
                        continue;
                    };

                    constraints.push(ColumnConstraint {
                        column: column_option.search_name.clone(),
                        query: value,
                        mode: MatchMode::Fuzzy as i32,
                    });
                    column_filters.push(column_option.display_name.clone());
                    default_tokens.extend(terms.into_iter().skip(1).map(str::to_string));
                } else {
                    default_tokens.push(format!("%{}", dynamic_column));
                    default_tokens.extend(terms.into_iter().map(str::to_string));
                }
                clause_index += 1;
                continue;
            }
        }

        if clause.is_command(&["column", "col"]) {
            if table_filter.is_some() {
                let Some(column) = clause.argument() else {
                    clause_index += 1;
                    continue;
                };

                let value = clause.selection_query_text().trim().to_string();
                let Some(column_option) =
                    resolve_column_for_active_table(column, table_filter.as_deref(), context)
                else {
                    default_tokens.extend(clause.selection_query().iter().cloned());
                    clause_index += 1;
                    continue;
                };
                column_filters.push(column_option.display_name.clone());

                if !value.is_empty() {
                    constraints.push(ColumnConstraint {
                        column: column_option.search_name.clone(),
                        query: value,
                        mode: MatchMode::Fuzzy as i32,
                    });
                } else {
                    default_tokens.extend(clause.selection_query().iter().cloned());
                }

                clause_index += 1;
                continue;
            }

            let column = clause.argument_or_empty().trim().to_string();
            if column.is_empty() {
                clause_index += 1;
                continue;
            }

            let normalized_column = column.to_ascii_lowercase();
            let next_data_clause = parsed
                .clauses()
                .get(clause_index + 1)
                .filter(|clause| clause.is_command(&["data"]));
            let value = if let Some(data_clause) = next_data_clause {
                data_clause.terms().join(" ").trim().to_string()
            } else {
                clause.selection_query_text().trim().to_string()
            };

            if !value.is_empty()
                && valid_columns
                    .iter()
                    .any(|candidate| candidate == &normalized_column)
            {
                constraints.push(ColumnConstraint {
                    column: column.clone(),
                    query: value,
                    mode: MatchMode::Fuzzy as i32,
                });
                column_filters.push(column.clone());
            }

            if next_data_clause.is_some() {
                clause_index += 2;
            } else {
                clause_index += 1;
            }

            continue;
        }

        if clause.is_command(&["data"]) {
            let terms = clause.terms();
            if !terms.is_empty() {
                allow_numeric_id_lookup = false;
            }
            default_tokens.extend(terms.into_iter().map(str::to_string));
            clause_index += 1;
            continue;
        }

        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
        clause_index += 1;
    }

    let free_query = default_tokens.join(" ");
    let row_id_query =
        row_id_query_from_picker_text(&free_query, table_filter.is_some(), allow_numeric_id_lookup);
    if let Some(row_id_query) = row_id_query {
        constraints.push(ColumnConstraint {
            column: "id".to_string(),
            query: row_id_query.to_string(),
            mode: MatchMode::Exact as i32,
        });
        return ParsedFormPickerQuery {
            free_query: String::new(),
            must: constraints,
            table_filter,
            target_column,
            target_id_query: true,
            column_filters,
            order,
            order_error,
            order_explicit: saw_order_by,
        };
    }

    ParsedFormPickerQuery {
        free_query,
        must: constraints,
        table_filter,
        target_column,
        target_id_query: false,
        column_filters,
        order,
        order_error,
        order_explicit: saw_order_by,
    }
}

fn apply_default_order(parsed: &mut ParsedFormPickerQuery, default_order_by: Option<&str>) {
    if parsed.order_explicit {
        return;
    }

    let Some(default_order_by) = default_order_by else {
        return;
    };
    let terms = default_order_by.split_whitespace().collect::<Vec<_>>();
    let [column, direction] = terms.as_slice() else {
        return;
    };
    let direction = match direction.to_ascii_lowercase().as_str() {
        "asc" => SearchOrderDirection::Asc,
        "desc" => SearchOrderDirection::Desc,
        _ => return,
    };
    parsed.order = FormPickerOrder {
        column: (*column).to_string(),
        direction,
    };
}

fn row_id_query_from_picker_text(
    free_query: &str,
    table_is_scoped: bool,
    allow_numeric_id_lookup: bool,
) -> Option<&str> {
    if !allow_numeric_id_lookup {
        return None;
    }

    free_query
        .strip_prefix(':')
        .filter(|value| !value.is_empty() && value.parse::<i64>().is_ok())
        .or_else(|| {
            table_is_scoped
                .then_some(free_query)
                .filter(|value| value.parse::<i64>().is_ok())
        })
}

pub fn parse_form_row_command(command: &str, allow_bare_number: bool) -> Option<i64> {
    let command = command.trim();
    let row_id = if let Some(row_id) = command.strip_prefix(':') {
        row_id
    } else if allow_bare_number {
        command
    } else {
        return None;
    };
    (!row_id.is_empty() && row_id.chars().all(|ch| ch.is_ascii_digit()))
        .then(|| row_id.parse::<i64>().ok())
        .flatten()
}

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
        .filter(|field| field.is_link)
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
            let mut columns = column_types.keys().cloned().collect::<Vec<_>>();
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

fn resolve_target_link<'a>(
    target: &str,
    context: &'a FormPickerQueryContext,
) -> Option<&'a FormPickerTargetLink> {
    let normalized = target.to_ascii_lowercase();
    context.target_links.iter().find(|link| {
        link.column_name.eq_ignore_ascii_case(&normalized)
            || link.display_name.eq_ignore_ascii_case(&normalized)
            || link.target_table.eq_ignore_ascii_case(&normalized)
    })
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

fn column_options_from_schema(
    schema: &common::proto::komp_ac::table_structure::TableStructureResponse,
) -> Vec<FormPickerColumnOption> {
    schema
        .columns
        .iter()
        .filter(|column| !PICKER_IGNORED_KEYS.contains(&column.name.as_str()))
        .map(|column| {
            FormPickerColumnOption {
                display_name: column.name.clone(),
                search_name: column.name.clone(),
            }
        })
        .collect()
}

fn resolve_column_for_active_table(
    column: &str,
    table_filter: Option<&str>,
    context: &FormPickerQueryContext,
) -> Option<FormPickerColumnOption> {
    let Some(table_filter) = table_filter else {
        return context
            .available_columns
            .iter()
            .find(|candidate| candidate.eq_ignore_ascii_case(column))
            .map(|candidate| FormPickerColumnOption {
                display_name: candidate.clone(),
                search_name: candidate.clone(),
            });
    };

    context
        .columns_by_table
        .get(table_filter)?
        .iter()
        .find(|candidate| {
            candidate.display_name.eq_ignore_ascii_case(column)
                || candidate.search_name.eq_ignore_ascii_case(column)
        })
        .cloned()
}

fn active_target_column_display_names(
    query: &str,
    context: &FormPickerQueryContext,
) -> Vec<String> {
    let Some(target) = target_value_from_query(query) else {
        return Vec::new();
    };
    let Some(link) = resolve_target_link(&target, context) else {
        return Vec::new();
    };
    context
        .columns_by_table
        .get(&link.target_table)
        .map(|columns| {
            columns
                .iter()
                .map(|column| column.display_name.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn target_value_from_query(query: &str) -> Option<String> {
    parse_form_picker_command_query(query)
        .first_command_value(&["target"])
        .map(str::to_string)
}

fn target_scope_is_active(query: &str) -> bool {
    parse_form_picker_command_query(query).has_command(&["target"])
        || query.trim_end().ends_with("%target")
}

fn target_column_scope_needs_options(query: &str) -> bool {
    let parsed = parse_form_picker_command_query(query);
    let tokens = parsed.tokens();
    let Some(column_index) = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "%column" | "%col"))
    else {
        return false;
    };

    if !parsed.has_command(&["target"]) {
        return false;
    }

    match tokens.get(column_index + 1) {
        None => true,
        Some(token) if token.starts_with('%') => true,
        Some(_) if tokens.get(column_index + 2).is_none() => !parsed.ends_with_whitespace(),
        Some(_) => false,
    }
}

fn target_column_scope_suggestion_only(query: &str) -> bool {
    let trimmed = query.trim_end();
    let parsed = parse_form_picker_command_query(trimmed);
    let tokens = parsed.tokens();
    let Some(target_index) = tokens.iter().position(|token| token == "%target") else {
        return false;
    };

    if tokens
        .iter()
        .any(|token| matches!(token.as_str(), "%column" | "%col"))
    {
        return false;
    }

    let Some(target_value) = tokens.get(target_index + 1) else {
        return false;
    };
    if target_value.starts_with('%') {
        return false;
    }

    tokens.last().is_some_and(|token| token.starts_with('%'))
}

fn parse_form_picker_command_query(query: &str) -> crate::picker::query::PickerCommandQuery {
    parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("target", PickerCommandArgument::Required),
            PickerCommandSpec::new("table", PickerCommandArgument::Required),
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("data", PickerCommandArgument::None),
            PickerCommandSpec::new("order_by", PickerCommandArgument::None),
        ],
    )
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
