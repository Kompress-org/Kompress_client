impl FormState {
    fn clear_company_for_source(&mut self, source: usize) {
        let Some((link, _)) = self.company_source_fields.get(&source) else { return; };
        let link = *link;
        self.company_autocomplete.edit(link);
        self.company_autocomplete.unaccepted.remove(&link);
        self.values[link].clear();
        self.clear_reference_display(link);
    }

    pub fn is_link_field(&self, index: usize) -> bool {
        self.fields
            .get(index)
            .map(|field| field.is_link)
            .unwrap_or(false)
    }

    pub fn invalidate_pending_computed_recompute(&mut self) {
        self.computed_recompute_version = self.computed_recompute_version.wrapping_add(1);
    }

    pub fn next_computed_recompute_version(&mut self) -> u64 {
        self.invalidate_pending_computed_recompute();
        self.computed_recompute_version
    }

    pub fn bump_edit_version(&mut self) {
        self.edit_version = self.edit_version.wrapping_add(1);
    }

    pub fn post_operation(&mut self) -> PostOperation {
        *self
            .pending_post_operation
            .get_or_insert_with(PostOperation::new)
    }

    /// Snapshot the current values as the saved baseline and clear the unsaved
    /// marker. Call this after a successful load or save.
    pub fn sync_baseline(&mut self) {
        self.draft_conversion_labels.clear();
        self.change_review = None;
        self.baseline_values = self.values.clone();
        self.baseline_manual = Self::manual_baseline(&self.value_overrides);
        self.company_autocomplete.selected.clear();
        self.has_unsaved_changes = false;
    }

    fn manual_baseline(overrides: &HashMap<String, super::scripts::FormOverride>) -> HashMap<String, String> {
        overrides.iter()
            .filter(|(_, entry)| entry.is_manual())
            .map(|(column, entry)| (column.clone(), entry.expected.clone().unwrap_or_default()))
            .collect()
    }

    /// Keep edits made during the save and compare them to the row that just committed.
    pub(crate) fn update_saved_baseline(
        &mut self,
        values: Vec<String>,
        overrides: &HashMap<String, super::scripts::FormOverride>,
    ) {
        self.baseline_values = values;
        self.baseline_manual = Self::manual_baseline(overrides);
        self.recompute_unsaved_changes();
    }

    pub(super) fn override_mode_changed(&self, column: &str) -> bool {
        self.value_overrides.get(column).is_some_and(|entry| entry.is_manual())
            != self.baseline_manual.contains_key(column)
    }

    /// Derive the unsaved marker by comparing current values against the saved
    /// baseline, so reverting an edit clears the marker.
    pub fn recompute_unsaved_changes(&mut self) {
        if self.is_search { self.has_unsaved_changes = false; return; }
        self.has_unsaved_changes = !self.company_autocomplete.selected.is_empty() || self
            .values
            .iter()
            .zip(self.baseline_values.iter())
            .enumerate()
            .any(|(index, (value, baseline))| {
                let column = &self.fields[index].data_key;
                !self.is_reference_display(index)
                    && !self.is_child_reference(index)
                    && (value != baseline || self.override_mode_changed(column))
            });
    }

    pub fn set_field_value_with_mode(&mut self, index: usize, value: String, mark_unsaved: bool) {
        if self.is_search { self.set_field_value(index, value); return; }
        if self.is_child_reference(index) { return; }
        if mark_unsaved && self.conversion_field_locked(index) { return; }
        if !self.filter_allows_value(index, &value) {
            return;
        }
        let changed = match self.values.get_mut(index) {
            Some(current) if *current != value => {
                *current = value;
                true
            }
            _ => false,
        };
        if changed {
            self.currency_source_changed(index);
            if mark_unsaved { self.conversion_input_changed(index); }
            if mark_unsaved { self.clear_company_for_source(index); }
            self.clear_reference_display(index);
            if mark_unsaved {
                self.bump_edit_version();
            }
            self.recompute_unsaved_changes();
        }
    }

    pub async fn ensure_table_type_cache(
        &mut self,
        grpc_client: &mut GrpcClient,
        table_name: &str,
    ) -> anyhow::Result<()> {
        if self.table_column_types.contains_key(table_name) {
            return Ok(());
        }

        let details = grpc_client.get_profile_details(self.profile_name.clone()).await
            .and_then(crate::table_scope::validate_profile_details)?;
        let table = details.tables.into_iter().find(|table| table.name == table_name)
            .ok_or_else(|| anyhow::anyhow!("Missing table '{table_name}'"))?;
        let columns = table.columns.into_iter()
            .map(|column| {
                common::field_type::FieldType::parse(&column.field_type)
                    .map(|kind| (column.name, kind))
            })
            .collect::<Result<HashMap<_, _>, _>>()?;

        self.table_column_types
            .insert(table_name.to_string(), columns);
        Ok(())
    }

    pub fn get_display_name_for_hit(&self, hit: &Hit) -> String {
        crate::link_display::link_display(&crate::link_display::hit_display_parts(hit), hit.id)
    }

    /// Link fields holding a row id whose display parts are not known yet.
    ///
    /// A record loaded from the server carries only the foreign key, so the
    /// referenced row has to be looked up before the field can show anything
    /// but a bare id.
    pub fn pending_link_hydrations(&self) -> Vec<PendingLinkHydration> {
        self.fields
            .iter()
            .enumerate()
            .filter(|(index, field)| {
                field.is_link
                    && !self.company_autocomplete.unaccepted.contains(index)
                    && (!self.link_display_map.contains_key(index)
                        || (self.link_projection_fields.contains_key(index)
                            && !self.resolved_links.get(&field.data_key).is_some_and(|link| {
                                link.saved.is_some()
                                    && self.values.get(*index)
                                        .and_then(|value| value.trim().parse::<i64>().ok())
                                        == Some(link.id)
                            })))
            })
            .filter_map(|(index, field)| {
                Some(PendingLinkHydration {
                    field_index: index,
                    table_name: field.link_target_table.clone()?,
                    id: self.values.get(index)?.trim().parse::<i64>().ok()?,
                    version: if self.link_modes.get(&field.data_key) == Some(&LinkMode::Copied) {
                        self.resolved_links.get(&field.data_key)
                            .filter(|link| Some(link.id) == self.values.get(index).and_then(|value| value.trim().parse::<i64>().ok()))
                            .and_then(|link| link.saved.as_ref())
                            .map(|saved| saved.version)
                            .unwrap_or(0)
                    } else {
                        0
                    },
                })
            })
            .collect()
    }

    pub(crate) fn is_reference_display(&self, field_index: usize) -> bool {
        self.reference_displays
            .values()
            .any(|display| display.read_only_fields.contains(&field_index))
    }

    fn clear_reference_display(&mut self, reference_field: usize) {
        self.link_display_map.remove(&reference_field);
        if let Some(data_key) = self
            .fields
            .get(reference_field)
            .map(|field| field.data_key.clone())
        {
            self.resolved_links.remove(&data_key);
        }
        let read_only_fields = self
            .reference_displays
            .get(&reference_field)
            .map(|display| display.read_only_fields.clone())
            .unwrap_or_default();
        for field_index in read_only_fields {
            if let Some(value) = self.values.get_mut(field_index) {
                value.clear();
            }
        }
        for (field_index, _) in self
            .link_projection_fields
            .get(&reference_field)
            .cloned()
            .unwrap_or_default()
        {
            self.clear_projection(field_index);
        }
        if let Some(link_column) = self.fields.get(reference_field).map(|field| &field.data_key) {
            for source in &self.linked_value_sources {
                if source.link_column == *link_column {
                    for copied in &source.columns {
                        self.hidden_linked_values.remove(&copied.output);
                    }
                }
            }
        }
    }

    /// Names a link field from its first display value and fills the remaining
    /// configured values into read-only form fields.
    pub fn apply_link_hydration(&mut self, field_index: usize, parts: &[String], id: i64) {
        self.company_autocomplete.unaccepted.remove(&field_index);
        let primary = parts.first().cloned().into_iter().collect::<Vec<_>>();
        self.link_display_map
            .insert(field_index, crate::link_display::link_display(&primary, id));

        let read_only_fields = self
            .reference_displays
            .get(&field_index)
            .map(|display| display.read_only_fields.clone())
            .unwrap_or_default();
        let mut changed_fields = Vec::new();
        for (position, read_only_field) in read_only_fields.into_iter().enumerate() {
            if let Some(value) = self.values.get_mut(read_only_field) {
                let next = parts.get(position + 1).cloned().unwrap_or_default();
                if *value != next { changed_fields.push(read_only_field); }
                *value = next;
            }
        }
        for index in changed_fields {
            self.conversion_input_changed(index);
            self.conversion_preview_pending = true;
        }
    }

    pub fn suggestion_items_for_hits(&self, hits: &[Hit], query: &str) -> Vec<SuggestionItem> {
        let needle = query.trim().to_lowercase();
        hits.iter()
            .map(|hit| {
                let display = self.get_display_name_for_hit(hit);
                SuggestionItem::new(display, hit.id.to_string())
            })
            .filter(|suggestion| {
                needle.is_empty()
                    || suggestion.display_text.to_lowercase().contains(&needle)
                    || suggestion.value_to_store.contains(&needle)
            })
            .collect()
    }

    pub fn reset_to_empty(&mut self) {
        self.reload_warning = None;
        self.field_state_labels.clear();
        self.changed_rates.clear();
        self.draft_conversion_labels.clear();
        self.value_overrides.clear();
        self.hidden_script_values.clear();
        self.pending_manual_dates.clear();
        self.accepted_rate_dates.clear();
        self.conversion_previews.clear();
        self.conversion_preview_display.clear();
        self.conversion_preview_pending = true;
        self.company_autocomplete.reset();
        self.child_count_request = None;
        self.child_counts_pending = false;
        self.journal_id = None;
        self.pending_post_operation = None;
        self.id = 0;
        if self.table_scripts.iter().any(|script| script.applies_after_id > 0) {
            self.refresh_script_targets();
        }
        self.row_revision = 0;
        for (index, value) in self.values.iter_mut().enumerate() {
            if self.quantity_ledger_fields.contains(&index) {
                *value = "0".to_string();
            } else if self.child_references.contains_key(&index) {
                *value = "empty".to_string();
            } else if self.fields[index].field_type == common::field_type::FieldType::ExchangeRates(common::field_type::ExchangeRatesField::RateMode) {
                *value = common::field_type::RateMode::Automatic.as_str().to_string();
            } else {
                value.clear();
            }
        }
        self.bump_edit_version();
        self.sync_baseline();
        if self.total_count > 0 {
            self.current_position = self.total_count + 1;
        } else {
            self.current_position = 1;
        }
        self.loaded_position = self.current_position;
        self.deactivate_autocomplete();
        self.link_display_map.clear();
        self.resolved_links.clear();
        self.accounting_period_details = None;
        self.related_row_cache.clear();
        self.script_dependency_cache = ScriptDependencyCache::default();
        self.stored_row_data.clear();
        self.currency_source_links.clear();
        self.paired_currencies.clear();
        for (index, field) in self.fields.iter().enumerate() {
            if let Some(code) = self.fixed_currencies.get(&field.data_key) {
                self.values[index] = code.clone();
                self.baseline_values[index] = code.clone();
            }
        }
        self.hidden_linked_values.clear();
        self.link_projection_states.clear();
    }

    pub fn field_state_label(&self, index: usize) -> Option<&str> {
        let name = &self.fields.get(index)?.data_key;
        if self.value_overrides.get(name).is_some_and(|entry| entry.is_manual()) { return None; }
        self.field_state_labels.get(name).or_else(|| self.draft_conversion_labels.get(name)).map(String::as_str)
    }

    pub fn update_from_response(&mut self, record: LoadedFormRecord) -> Result<(), String> {
        let mut labels = HashMap::new();
        for (name, state) in &record.field_states {
            if let Some(label) = super::conversion_info::state_label(state)? {
                labels.insert(name.clone(), label);
            }
        }
        self.invalidate_pending_computed_recompute();
        self.field_state_labels = labels;
        self.changed_rates.clear();
        self.script_dependency_cache = ScriptDependencyCache {
            field_states: record.field_states,
            ..Default::default()
        };
        self.pending_manual_dates.clear();
        self.accepted_rate_dates.clear();
        self.conversion_previews.clear();
        self.conversion_preview_display.clear();
        self.conversion_preview_pending = true;
        self.company_autocomplete.reset();
        self.accounting_period_details = None;
        self.child_count_request = None;
        self.child_counts_pending = false;
        self.journal_id = record.journal_id;
        let response_data = &record.data;
        self.resolved_links = record.resolved_links.clone();
        let values = self
            .fields
            .iter()
            .enumerate()
            .map(|(index, field_def)| {
                if self.is_child_reference(index) {
                    return Ok(String::new());
                }
                let stored = response_data
                    .get(&field_def.data_key)
                    .cloned()
                    .unwrap_or_default();
                self.editor_value_from_server(index, &stored)
                    .map_err(|error| {
                        format!(
                            "Invalid stored value for '{}': {error}",
                            field_def.original_display_name
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.pending_post_operation = None;
        self.values = values;
        self.bump_edit_version();

        let id_str_opt = response_data
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("id"))
            .map(|(_, v)| v);

        if let Some(id_str) = id_str_opt {
            if let Ok(parsed_id) = id_str.parse::<i64>() {
                self.id = parsed_id;
            } else {
                tracing::error!(
                    "Failed to parse 'id' field '{}' for table {}.{}",
                    id_str,
                    self.profile_name,
                    self.table_name
                );
                self.id = 0;
            }
        } else {
            self.id = 0;
        }

        if self.table_scripts.iter().any(|script| script.applies_after_id > 0) {
            self.refresh_script_targets();
        }
        self.row_revision = response_data
            .get("row_revision")
            .and_then(|revision| revision.parse::<i64>().ok())
            .unwrap_or(0);
        self.reload_warning = None;
        self.stored_row_data = record.data;
        for reference in self.child_references.keys() {
            self.stored_row_data.remove(&self.fields[*reference].data_key);
        }
        self.value_overrides.clear();
        self.hidden_script_values.clear();
        super::scripts::initialize_value_overrides(self, record.value_overrides)?;
        self.currency_source_links.clear();
        self.paired_currencies = self.money_groups.iter().filter_map(|group| {
            let name = Self::currency_group_name(group)?;
            Some((name.to_string(), self.stored_row_data.get(name).cloned().unwrap_or_default()))
        }).collect();
        self.hidden_linked_values.clear();
        self.mark_link_projections_loaded();

        self.current_position = record.position;
        self.loaded_position = record.position;
        self.sync_baseline();
        self.deactivate_autocomplete();
        self.link_display_map.clear();
        let link_hydrations = self
            .fields
            .iter()
            .enumerate()
            .filter_map(|(field_index, field)| {
                let link = self.resolved_links.get(&field.data_key)?;
                let saved = link.saved.as_ref()?;
                let stored_id = self.values.get(field_index)?.parse::<i64>().ok()?;
                (stored_id == link.id)
                    .then(|| (field_index, saved.row_display_values.clone(), link.id, saved.data.clone()))
            })
            .collect::<Vec<_>>();
        for (field_index, display_values, id, data) in link_hydrations {
            self.apply_link_hydration(field_index, &display_values, id);
            self.apply_link_projection_hydration(field_index, id, &data);
        }
        Ok(())
    }

    pub fn get_display_value_for_field(&self, index: usize) -> &str {
        if let Some(label) = self.field_state_label(index) { return label; }
        if let Some(display_text) = self.link_display_map.get(&index) {
            return display_text.as_str();
        }
        self.values.get(index).map(|s| s.as_str()).unwrap_or("")
    }

    pub fn has_display_override(&self, index: usize) -> bool {
        self.field_state_label(index).is_some() || self.link_display_map.contains_key(&index)
    }

}
