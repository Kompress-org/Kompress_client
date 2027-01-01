impl Default for PrintState {
    fn default() -> Self {
        Self::new(None)
    }
}

fn discover_templates(dir: &Path) -> Vec<PrintTemplate> {
    let mut templates = Vec::new();
    discover_text_templates(dir, &mut templates);
    templates.sort_by(|left, right| left.name.cmp(&right.name));
    templates
}

#[cfg(feature = "text-template")]
fn discover_text_templates(dir: &Path, templates: &mut Vec<PrintTemplate>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    templates.extend(
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
            .map(|text_path| {
                let name = text_path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("template.txt")
                    .to_string();
                PrintTemplate {
                    name,
                    template_path: text_path,
                    kind: PrintTemplateKind::Text,
                    field_paths: Vec::new(),
                    template_revision_id: None,
                }
            }),
    );
}

#[cfg(not(feature = "text-template"))]
fn discover_text_templates(_dir: &Path, _templates: &mut Vec<PrintTemplate>) {}

fn enabled_templates(enabled: &[DocumentTemplateRevision]) -> Vec<PrintTemplate> {
    let mut templates = enabled
        .iter()
        .map(|revision| {
            PrintTemplate {
                name: revision.template_name.clone(),
                template_path: PathBuf::from(&revision.template_name),
                kind: PrintTemplateKind::Typst,
                field_paths: revision.field_paths.clone(),
                template_revision_id: Some(revision.id),
            }
        })
        .collect::<Vec<_>>();
    templates.sort_by(|left, right| left.name.cmp(&right.name));
    templates
}

fn load_targets_for_template(template: &PrintTemplate) -> Vec<PrintTarget> {
    match template.kind {
        PrintTemplateKind::Typst => targets_from_field_paths(&template.field_paths),
        PrintTemplateKind::Text => load_targets_from_text_template(&template.template_path),
    }
}

fn targets_from_field_paths(field_paths: &[String]) -> Vec<PrintTarget> {
    let mut targets = Vec::new();
    let mut parents = HashSet::new();
    for field_path in field_paths {
        let segments = field_path.split('.').collect::<Vec<_>>();
        for index in 0..segments.len().saturating_sub(1) {
            let path = segments[..=index].join(".");
            if parents.insert(path.clone()) {
                targets.push(PrintTarget {
                    value_type: if segments[index].ends_with("[]") {
                        "array".to_string()
                    } else {
                        "object".to_string()
                    },
                    path,
                    depth: index,
                    mappable: false,
                });
            }
        }
        targets.push(PrintTarget {
            path: field_path.clone(),
            value_type: "string".to_string(),
            depth: segments.len().saturating_sub(1),
            mappable: true,
        });
    }
    targets
}

#[cfg(feature = "text-template")]
fn load_targets_from_text_template(path: &Path) -> Vec<PrintTarget> {
    std::fs::read_to_string(path)
        .map(|text| {
            crate::text_template::target_paths(&text)
                .into_iter()
                .map(|path| PrintTarget {
                    depth: path.matches('.').count(),
                    path,
                    value_type: "string".to_string(),
                    mappable: true,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

#[cfg(not(feature = "text-template"))]
fn load_targets_from_text_template(_path: &Path) -> Vec<PrintTarget> {
    Vec::new()
}

fn direct_source_for_target(
    profile_tree: &ProfileTreeResponse,
    profile_name: &str,
    current_table: &str,
    target_path: &str,
) -> DirectSourceResolution {
    let Some((table_name, column_name)) = target_table_and_column(target_path) else {
        return DirectSourceResolution::None;
    };
    let Some(profile) = profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        return DirectSourceResolution::None;
    };
    if !profile.tables.iter().any(|table| table.name == table_name) {
        return DirectSourceResolution::None;
    }
    let links = profile
        .tables
        .iter()
        .flat_map(|table| {
            table
                .depends_on
                .iter()
                .map(move |dependency| {
                    (
                        table.name.clone(),
                        dependency.table_name.clone(),
                        dependency.column_name.clone(),
                    )
                })
        })
        .collect::<Vec<_>>();
    match shortest_print_path(current_table, &table_name, &links) {
        PrintPathResolution::Unique(path) => DirectSourceResolution::Unique {
            table: table_name,
            column: column_name,
            path,
        },
        PrintPathResolution::Ambiguous => DirectSourceResolution::Ambiguous,
        PrintPathResolution::Missing => DirectSourceResolution::NotConnected {
            table: table_name,
            column: column_name,
        },
    }
}

fn target_table_and_column(target_path: &str) -> Option<(String, String)> {
    let mut parts = target_path.split('.');
    let table_part = parts.next()?;
    let table = table_part.strip_suffix("[]").unwrap_or(table_part);
    let column = parts.next()?;
    if parts.next().is_some() || table.is_empty() || column.is_empty() || column.contains("[]") {
        return None;
    }
    Some((table.to_string(), column.to_string()))
}

enum PrintPathResolution {
    Missing,
    Ambiguous,
    Unique(Vec<PrintRelationshipHop>),
}

fn shortest_print_path(
    start: &str,
    end: &str,
    links: &[(String, String, String)],
) -> PrintPathResolution {
    let links = links
        .iter()
        .map(|(source_table, target_table, fk_column)| RelationshipLink {
            source_table: source_table.clone(),
            target_table: target_table.clone(),
            fk_column: fk_column.clone(),
        })
        .collect::<Vec<_>>();
    match resolve_relationship_path(start, end, &links) {
        Ok(path) => PrintPathResolution::Unique(
            path.into_iter()
                .map(|hop| PrintRelationshipHop {
                    to_parent: hop.fk_source_table == hop.from_table,
                    from_table: hop.from_table,
                    to_table: hop.to_table,
                    fk_column: hop.fk_column,
                })
                .collect(),
        ),
        Err(message) if message.starts_with("Multiple equally short FK paths") => {
            PrintPathResolution::Ambiguous
        }
        Err(_) => PrintPathResolution::Missing,
    }
}

fn path_label(path: &[PrintRelationshipHop]) -> String {
    path.iter()
        .map(|hop| format!("{}.{}", hop.from_table, hop.fk_column))
        .collect::<Vec<_>>()
        .join(" -> ")
}

fn source_value(source: &PrintSource, form: &FormState, value_type: &str) -> Option<Value> {
    match source {
        PrintSource::CurrentField { field } => form
            .fields
            .iter()
            .position(|definition| definition.data_key == *field)
            .and_then(|index| form.values.get(index))
            .map(|value| typed_json_value(value, value_type)),
        PrintSource::RelatedField { row, field } => form
            .related_row_cache
            .get(row)
            .and_then(|values| values.get(field))
            .map(|value| typed_json_value(value, value_type)),
        PrintSource::SelectedArrayField { .. } => None,
        PrintSource::Constant { value } => Some(typed_json_value(value, value_type)),
        PrintSource::Empty => Some(Value::Null),
    }
}

fn typed_json_value(value: &str, value_type: &str) -> Value {
    match value_type {
        "number" => value
            .parse::<i64>()
            .map(|number| Value::Number(number.into()))
            .or_else(|_| {
                value
                    .parse::<f64>()
                    .ok()
                    .and_then(serde_json::Number::from_f64)
                    .map(Value::Number)
                    .ok_or(())
            })
            .unwrap_or_else(|_| Value::String(value.to_string())),
        "bool" => value
            .parse::<bool>()
            .map(Value::Bool)
            .unwrap_or_else(|_| Value::String(value.to_string())),
        "null" => Value::Null,
        _ => Value::String(value.to_string()),
    }
}

fn insert_path(root: &mut Value, path: &str, value: Value) {
    let parts = path.split('.').collect::<Vec<_>>();
    insert_parts(root, &parts, value);
}

fn insert_parts(current: &mut Value, parts: &[&str], value: Value) {
    if parts.is_empty() {
        *current = value;
        return;
    }

    if !current.is_object() {
        *current = Value::Object(Map::new());
    }

    let Some(object) = current.as_object_mut() else {
        return;
    };

    if parts.len() == 1 {
        object.insert(parts[0].to_string(), value);
        return;
    }

    let next = object
        .entry(parts[0].to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    insert_parts(next, &parts[1..], value);
}

fn array_path_and_table(path: &str) -> Option<(String, String)> {
    if let Some(prefix) = path.strip_suffix("[]") {
        return Some((path.to_string(), prefix.to_string()));
    }

    let (array_path, _) = array_child_path_and_field(path)?;
    let table = array_path.strip_suffix("[]")?.to_string();
    Some((array_path.to_string(), table))
}

fn array_child_path_and_field(path: &str) -> Option<(&str, &str)> {
    let array_end = path.find("[].")?;
    let field = &path[array_end + 3..];
    let array_path = &path[..array_end + 2];
    Some((array_path, field))
}

fn array_row_prototype(root: &Value, array_path: &str) -> Option<Value> {
    let mut current = root;
    for part in array_path.trim_end_matches("[]").split('.') {
        current = current.as_object()?.get(part)?;
    }
    current.as_array()?.first().cloned()
}
