impl PrintState {
    pub fn new(context: Option<PrintContext>) -> Self {
        let local_templates = crate::config::storage::ClientPaths::discover()
            .map(|paths| discover_templates(&paths.print_templates_dir()))
            .unwrap_or_default();
        let templates = context
            .as_ref()
            .map(|context| enabled_templates(&context.enabled_document_templates))
            .unwrap_or(local_templates);
        let mut state = Self {
            context,
            templates,
            selected_template_index: None,
            target_entries: Vec::new(),
            selected_target_index: None,
            source_options: Vec::new(),
            mappings: HashMap::new(),
            mapping_notes: HashMap::new(),
            connected_targets: HashSet::new(),
            selected_array_rows: HashMap::new(),
            template_list_state: ListState::default(),
            target_list_state: ListState::default(),
            source_list_state: ListState::default(),
            status: None,
        };
        if !state.templates.is_empty() {
            state.select_template(0);
        }
        state
    }

    pub fn select_template(&mut self, index: usize) {
        if index >= self.templates.len() {
            return;
        }
        self.selected_template_index = Some(index);
        self.template_list_state.select(Some(index));
        self.mappings.clear();
        self.mapping_notes.clear();
        self.connected_targets.clear();
        self.selected_array_rows.clear();
        self.target_entries = self
            .templates
            .get(index)
            .map(load_targets_for_template)
            .unwrap_or_default();
        if self.target_entries.is_empty() {
            self.target_list_state.select(None);
            self.selected_target_index = None;
        } else {
            self.target_list_state.select(Some(0));
            self.selected_target_index = Some(0);
        }
    }

    pub fn refresh_sources(&mut self, app_state: &AppState) {
        let mut options = Vec::new();
        if let Some(context) = self.context.as_ref() {
            if let Some(form) = app_state.form_state_for_path_ref(&context.path) {
                for (field, value) in form.fields.iter().zip(form.values.iter()) {
                    options.push(PrintSourceOption {
                        label: format!("current.{} = {}", field.data_key, value),
                        source: PrintSource::CurrentField {
                            field: field.data_key.clone(),
                        },
                    });
                }
                let mut related_rows = form.related_row_cache.iter().collect::<Vec<_>>();
                related_rows.sort_by(|left, right| left.0.cmp(right.0));
                for (row_key, row) in related_rows {
                    let mut fields = row.iter().collect::<Vec<_>>();
                    fields.sort_by(|left, right| left.0.cmp(right.0));
                    for (field, value) in fields {
                        options.push(PrintSourceOption {
                            label: format!("{row_key}.{field} = {value}"),
                            source: PrintSource::RelatedField {
                                row: row_key.clone(),
                                field: field.clone(),
                            },
                        });
                    }
                }
                let selected_array_rows = self.selected_array_rows.clone();
                for (array_path, rows) in selected_array_rows {
                    for row in rows {
                        let mut fields = row.values.iter().collect::<Vec<_>>();
                        fields.sort_by(|left, right| left.0.cmp(right.0));
                        for (field, value) in fields {
                            options.push(PrintSourceOption {
                                label: format!("{array_path}[{}].{field} = {value}", row.record_id),
                                source: PrintSource::SelectedArrayField {
                                    array_path: array_path.clone(),
                                    field: field.clone(),
                                },
                            });
                        }
                    }
                }
                self.apply_automatic_mappings(form, app_state);
            }
        }
        options.push(PrintSourceOption {
            label: "constant \"\"".to_string(),
            source: PrintSource::Constant {
                value: String::new(),
            },
        });
        options.push(PrintSourceOption {
            label: "empty/default".to_string(),
            source: PrintSource::Empty,
        });

        self.source_options = options;
        if self.source_options.is_empty() {
            self.source_list_state.select(None);
        } else if self.source_list_state.selected().is_none() {
            self.source_list_state.select(Some(0));
        }
    }

    pub fn selected_template(&self) -> Option<&PrintTemplate> {
        self.selected_template_index
            .and_then(|index| self.templates.get(index))
    }

    pub fn selected_target(&self) -> Option<&PrintTarget> {
        self.selected_target_index
            .and_then(|index| self.target_entries.get(index))
    }

    pub fn unresolved_target_count(&self) -> usize {
        self.target_entries
            .iter()
            .filter(|target| target.mappable && !self.mappings.contains_key(&target.path))
            .count()
    }

    pub fn unresolved_target_data_menu(&self) -> Option<(String, Vec<(String, String)>)> {
        let rows = self
            .target_entries
            .iter()
            .filter(|target| {
                target.mappable
                    && !self.mappings.contains_key(&target.path)
                    && !self.connected_targets.contains(&target.path)
            })
            .map(|target| {
                let value = self
                    .mapping_notes
                    .get(&target.path)
                    .cloned()
                    .unwrap_or_else(|| target.value_type.clone());
                (target.path.clone(), value)
            })
            .collect::<Vec<_>>();

        (!rows.is_empty()).then(|| ("Unconnected print fields".to_string(), rows))
    }

    pub fn selected_array_path_and_table(&self) -> Option<(String, String)> {
        let target = self.selected_target()?;
        array_path_and_table(&target.path)
    }

    pub fn add_selected_array_row(
        &mut self,
        profile_name: String,
        table_name: String,
        record_id: i64,
        values: HashMap<String, String>,
    ) -> Result<String, String> {
        let Some((array_path, expected_table)) = self.selected_array_path_and_table() else {
            return Err("Select an array target like products[] before picking rows.".to_string());
        };
        if table_name != expected_table {
            return Err(format!(
                "Selected row is from table '{}', but '{}' expects '{}'.",
                table_name, array_path, expected_table
            ));
        }
        if let Some(context) = self.context.as_ref() {
            let parent_key = format!("{}_id", context.table_name);
            if let Some(parent_id) = values.get(&parent_key) {
                let connected = parent_id
                    .parse::<i64>()
                    .is_ok_and(|parent_id| parent_id == context.row_id);
                if !connected {
                    return Err(format!(
                        "Selected {table_name}:{record_id} is not connected to {}:{} through {parent_key}.",
                        context.table_name, context.row_id
                    ));
                }
            }
        }

        let rows = self
            .selected_array_rows
            .entry(array_path.clone())
            .or_default();
        if rows
            .iter()
            .any(|row| row.table_name == table_name && row.record_id == record_id)
        {
            return Ok(format!(
                "{table_name}:{record_id} is already selected for {array_path}."
            ));
        }

        rows.push(PrintSelectedRow {
            profile_name,
            table_name: table_name.clone(),
            record_id,
            values,
        });

        self.map_array_children_by_name(&array_path);
        Ok(format!("Added {table_name}:{record_id} to {array_path}."))
    }

    pub fn export_path(&self) -> Result<PathBuf, String> {
        let template = self
            .selected_template()
            .ok_or_else(|| "Select a print template before exporting.".to_string())?;
        match template.kind {
            PrintTemplateKind::Typst => {
                let stem = template
                    .template_path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("print");
                Ok(template
                    .template_path
                    .with_file_name(format!("{stem}.export.json")))
            }
            PrintTemplateKind::Text => {
                let stem = template
                    .template_path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("print");
                Ok(template
                    .template_path
                    .with_file_name(format!("{stem}.export.json")))
            }
        }
    }

    pub fn build_export_json(&self, app_state: &AppState) -> Result<Value, String> {
        let context = self
            .context
            .as_ref()
            .ok_or_else(|| "Open print from a form row before exporting.".to_string())?;
        let form = app_state
            .form_state_for_path_ref(&context.path)
            .ok_or_else(|| "Current form row is not loaded.".to_string())?;

        let mut root = Value::Object(Map::new());
        for target in self.target_entries.iter().filter(|target| target.mappable) {
            if array_child_path_and_field(&target.path).is_none() {
                insert_path(&mut root, &target.path, Value::Null);
            }
        }
        for target in self.target_entries.iter().filter(|target| {
            target.value_type == "array" && array_child_path_and_field(&target.path).is_none()
        }) {
            insert_path(
                &mut root,
                target.path.trim_end_matches("[]"),
                Value::Array(Vec::new()),
            );
        }

        for target in self.target_entries.iter().filter(|target| target.mappable) {
            if array_child_path_and_field(&target.path).is_some() {
                continue;
            }
            if let Some(source) = self.mappings.get(&target.path) {
                let value = source_value(source, form, &target.value_type).unwrap_or(Value::Null);
                insert_path(&mut root, &target.path, value);
            }
        }

        let selected_array_paths = self.selected_array_rows.keys().cloned().collect::<Vec<_>>();
        for array_path in selected_array_paths {
            let Some(rows) = self.selected_array_rows.get(&array_path) else {
                continue;
            };
            let row_prototype = array_row_prototype(&root, &array_path)
                .unwrap_or_else(|| Value::Object(Map::new()));
            let row_values =
                rows.iter()
                    .map(|row| {
                        let mut row_value = row_prototype.clone();
                        for target in self.target_entries.iter().filter(|target| target.mappable) {
                            let Some((target_array_path, field_path)) =
                                array_child_path_and_field(&target.path)
                            else {
                                continue;
                            };
                            if target_array_path != array_path {
                                continue;
                            }
                            let Some(source) = self.mappings.get(&target.path) else {
                                continue;
                            };
                            let value = match source {
                                PrintSource::SelectedArrayField { field, .. } => row
                                    .values
                                    .get(field)
                                    .map(|value| typed_json_value(value, &target.value_type))
                                    .unwrap_or(Value::Null),
                                other => source_value(other, form, &target.value_type)
                                    .unwrap_or(Value::Null),
                            };
                            insert_path(&mut row_value, field_path, value);
                        }
                        row_value
                    })
                    .collect::<Vec<_>>();
            insert_path(
                &mut root,
                array_path.trim_end_matches("[]"),
                Value::Array(row_values),
            );
        }

        Ok(root)
    }

    fn target_count(&self) -> usize {
        self.target_entries.len()
    }

    fn source_count(&self) -> usize {
        self.source_options.len()
    }

    fn apply_automatic_mappings(&mut self, form: &FormState, app_state: &AppState) {
        for target in &self.target_entries {
            if !target.mappable || self.mappings.contains_key(&target.path) {
                continue;
            }
            self.connected_targets.remove(&target.path);
            let resolution = direct_source_for_target(
                &app_state.profile_tree,
                &form.profile_name,
                &form.table_name,
                &target.path,
            );
            let (table, column, path) = match resolution {
                DirectSourceResolution::Unique {
                    table,
                    column,
                    path,
                } => {
                    self.connected_targets.insert(target.path.clone());
                    (table, column, path)
                }
                other => {
                    if let Some(note) = other.note() {
                        self.mapping_notes.insert(target.path.clone(), note);
                    }
                    continue;
                }
            };
            if path.is_empty() {
                if form.fields.iter().any(|field| field.data_key == column) {
                    self.mappings.insert(
                        target.path.clone(),
                        PrintSource::CurrentField { field: column },
                    );
                    self.mapping_notes
                        .insert(target.path.clone(), "automatic: current row".to_string());
                }
                continue;
            }
            if path.iter().any(|hop| !hop.to_parent) {
                self.mapping_notes.insert(
                    target.path.clone(),
                    format!("connected to {table}.{column}; select child rows"),
                );
                continue;
            }
            let related = form.related_row_cache.iter().find(|(row_key, row)| {
                row_key
                    .split_once(':')
                    .is_some_and(|(candidate, _)| candidate == table)
                    && row.contains_key(&column)
            });
            if let Some((row_key, _)) = related {
                self.mappings.insert(
                    target.path.clone(),
                    PrintSource::RelatedField {
                        row: row_key.clone(),
                        field: column.clone(),
                    },
                );
                self.mapping_notes.insert(
                    target.path.clone(),
                    format!("automatic via {}", path_label(&path)),
                );
            } else {
                self.mapping_notes.insert(
                    target.path.clone(),
                    format!("connected to {table}.{column}, but the parent row is not loaded"),
                );
            }
        }

        let selected_array_paths = self.selected_array_rows.keys().cloned().collect::<Vec<_>>();
        for array_path in selected_array_paths {
            self.map_array_children_by_name(&array_path);
        }
    }

    fn map_array_children_by_name(&mut self, array_path: &str) {
        let Some(rows) = self.selected_array_rows.get(array_path) else {
            return;
        };
        if rows.is_empty() {
            return;
        }

        for target in &self.target_entries {
            if !target.mappable || self.mappings.contains_key(&target.path) {
                continue;
            }
            let Some((target_array_path, fallback_field)) =
                array_child_path_and_field(&target.path)
            else {
                continue;
            };
            if target_array_path != array_path {
                continue;
            }
            let field = fallback_field;
            if rows.iter().any(|row| row.values.contains_key(field)) {
                self.mappings.insert(
                    target.path.clone(),
                    PrintSource::SelectedArrayField {
                        array_path: array_path.to_string(),
                        field: field.to_string(),
                    },
                );
            }
        }
    }

    fn selected_focus_item(focus: &FocusTarget, section: PrintSection) -> Option<usize> {
        match focus {
            FocusTarget::SectionItem {
                section: focused,
                item,
            } if *focused == section as usize => Some(*item),
            _ => None,
        }
    }
}
