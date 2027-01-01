use common::field_type::{BankReconciliationField, EshopField, FieldType, SalesField};

#[derive(Clone, Copy)]
enum CatalogSuggestionKind {
    Table,
    Column,
}

impl CatalogSuggestionKind {
    fn from_field_type(field_type: &FieldType) -> Option<Self> {
        match field_type {
            FieldType::Sales(SalesField::TableRef)
            | FieldType::BankReconciliation(BankReconciliationField::TableRef)
            | FieldType::Eshop(EshopField::TableRef) => Some(Self::Table),
            FieldType::Sales(SalesField::ColumnRef)
            | FieldType::BankReconciliation(BankReconciliationField::ColumnRef)
            | FieldType::Eshop(EshopField::ColumnRef) => Some(Self::Column),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CatalogSuggestionTable {
    id: i64,
    table: SuggestionItem,
    columns: Vec<SuggestionItem>,
}

impl FormState {
    pub fn set_catalog_suggestions(
        &mut self,
        tables: &[common::proto::kompress::table_definition::TableDetail],
    ) {
        self.suggestion_catalog = tables
            .iter()
            .filter(|table| table.id > 0)
            .map(|table| {
                let label = format!("{}.{}", table.profile_name, table.name);
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| column.child_reference.is_none())
                    .filter_map(|column| {
                        let behavior = table.column_behaviors.get(&column.name)?;
                        (behavior.column_id > 0).then(|| {
                            SuggestionItem::new(
                                format!("{label} → {}", column.name),
                                behavior.column_id.to_string(),
                            )
                        })
                    })
                    .collect();
                CatalogSuggestionTable {
                    id: table.id,
                    table: SuggestionItem::new(label, table.id.to_string()),
                    columns,
                }
            })
            .collect();
        self.option_suggestions.clear();
        self.company_source_fields.clear();
        if let Some(table) = tables.iter().find(|table| {
            table.name == self.table_name && table.profile_name == self.owner_profile
        }) {
            for (index, field) in self.fields.iter().enumerate() {
                if field.field_type == FieldType::CompanySource
                    && let Some(behavior) = table.column_behaviors.get(&field.data_key)
                    && let Some(link) = self.fields.iter().position(|field| field.data_key == behavior.generated_from)
                {
                    let options = behavior.company_source_options.iter().filter_map(|option| {
                        let directory = common::proto::kompress::companies::CompanyDirectory::try_from(option.directory).ok()?;
                        (directory != common::proto::kompress::companies::CompanyDirectory::Unspecified)
                            .then(|| (option.value.clone(), directory))
                    }).collect();
                    self.company_source_fields.insert(index, (link, options));
                }

                if let Some(behavior) = table.column_behaviors.get(&field.data_key)
                    && !behavior.option_value_aliases.is_empty()
                {
                    let suggestions = behavior
                        .option_value_aliases
                        .iter()
                        .map(|option| {
                            SuggestionItem::new(option.alias.clone(), option.value.clone())
                        })
                        .collect();
                    self.option_suggestions.insert(index, suggestions);
                }
            }
        }
    }

    fn has_catalog_suggestions(&self, index: usize) -> bool {
        self.fields.get(index).is_some_and(|field| {
            CatalogSuggestionKind::from_field_type(&field.field_type).is_some()
        })
    }

    fn catalog_suggestion_items(&self, index: usize) -> Option<Vec<&SuggestionItem>> {
        let field = self.fields.get(index)?;
        if let Some(options) = self.option_suggestions.get(&index) {
            return Some(options.iter().collect());
        }
        let kind = CatalogSuggestionKind::from_field_type(&field.field_type)?;
        match kind {
            CatalogSuggestionKind::Table => {
                Some(
                    self.suggestion_catalog
                        .iter()
                        .map(|table| &table.table)
                        .collect(),
                )
            }
            CatalogSuggestionKind::Column => {
                let bank_column = field.field_type
                    == FieldType::BankReconciliation(BankReconciliationField::ColumnRef);
                let document_column = matches!(
                    field.data_key.as_str(),
                    "state_column_id" | "customer_column_id" | "total_column_id"
                );
                let selected_table = self
                    .fields
                    .iter()
                    .position(|field| {
                        if bank_column {
                            field.field_type
                                == FieldType::BankReconciliation(BankReconciliationField::TableRef)
                        } else {
                            field.data_key == "table_id"
                        }
                    })
                    .and_then(|index| self.values.get(index))
                    .and_then(|value| value.parse::<i64>().ok());
                Some(
                    self.suggestion_catalog
                        .iter()
                        .filter(|table| {
                            !(bank_column || document_column) || selected_table == Some(table.id)
                        })
                        .flat_map(|table| table.columns.iter())
                        .collect(),
                )
            }
        }
    }

    pub fn set_table_scripts(&mut self, scripts: Vec<FormTableScript>) {
        self.table_scripts = scripts;

        let computed_targets = self
            .table_scripts
            .iter()
            .filter(|script| script.enforcement.is_strict())
            .map(|script| script.target_column.as_str())
            .collect::<HashSet<_>>();
        let reference_display_fields = self
            .reference_displays
            .values()
            .flat_map(|display| display.read_only_fields.iter().copied())
            .collect::<HashSet<_>>();
        let child_reference_fields = self
            .child_references
            .keys()
            .copied()
            .collect::<HashSet<_>>();
        let overridable_copies = self
            .linked_value_sources
            .iter()
            .flat_map(|source| &source.columns)
            .filter(|column| column.overridable)
            .map(|column| column.output.clone())
            .collect::<HashSet<_>>();

        for (index, field) in self.fields.iter_mut().enumerate() {
            field.is_computed = self.quantity_ledger_fields.contains(&index)
                || self.server_owned_fields.contains(&index)
                || self.read_only_fields.contains(&index)
                || reference_display_fields.contains(&index)
                || child_reference_fields.contains(&index)
                || computed_targets.contains(field.data_key.as_str());
            field.display_name = if child_reference_fields.contains(&index) {
                format!("{} [ch]", field.original_display_name)
            } else if self.server_owned_fields.contains(&index)
                || overridable_copies.contains(&field.data_key)
            {
                format!("{} [linked]", field.original_display_name)
            } else if reference_display_fields.contains(&index) {
                format!("{} [link]", field.original_display_name)
            } else if field.is_computed {
                format!("{} [auto]", field.original_display_name)
            } else {
                field.original_display_name.clone()
            };
        }
    }

    pub fn set_read_only_fields(&mut self, fields: Vec<usize>) {
        self.read_only_fields = fields.into_iter().collect();
        for index in &self.read_only_fields {
            if let Some(field) = self.fields.get_mut(*index) {
                field.is_computed = true;
            }
        }
    }

    pub fn set_quantity_ledger_fields(&mut self, field_indices: Vec<usize>) {
        self.quantity_ledger_fields = field_indices.into_iter().collect();
        for index in &self.quantity_ledger_fields {
            if let Some(field) = self.fields.get_mut(*index) {
                field.is_computed = true;
                field.display_name = format!("{} [auto]", field.original_display_name);
            }
            if let Some(value) = self.values.get_mut(*index) {
                *value = "0".to_string();
            }
        }
        self.sync_baseline();
    }

    /// Whether `column` is a copied linked value the row may override.
    pub fn is_overridable_copy(&self, column: &str) -> bool {
        self.linked_value_sources
            .iter()
            .flat_map(|source| &source.columns)
            .any(|copied| copied.overridable && copied.output == column)
    }

    /// Set `linked_value_sources` first: a value the row may override stays editable.
    pub fn set_link_projection_fields(&mut self, fields: HashMap<usize, Vec<(usize, String)>>) {
        self.server_owned_fields = fields
            .values()
            .flat_map(|fields| fields.iter().map(|(index, _)| *index))
            .filter(|index| !self.fields.get(*index)
                .is_some_and(|field| self.is_overridable_copy(&field.data_key)))
            .collect();
        self.link_projection_fields = fields;
        for index in &self.server_owned_fields {
            if let Some(field) = self.fields.get_mut(*index) {
                field.is_computed = true;
                field.display_name = format!("{} [linked]", field.original_display_name);
            }
        }
    }

    pub fn apply_link_projection_hydration(
        &mut self,
        reference_field: usize,
        id: i64,
        data: &HashMap<String, String>,
    ) {
        for (field_index, source_column) in self
            .link_projection_fields
            .get(&reference_field)
            .cloned()
            .unwrap_or_default()
        {
            if field_index < self.values.len() {
                let column = self.fields[field_index].data_key.clone();
                let overridable = self.is_overridable_copy(&column);
                // A field may have been refreshed independently of its link.
                let copied = self.column_info.get(&column)
                    .and_then(|info| super::column_info_menu::linked_value_mode(self, info))
                    == Some(kompress_app::field_info::ColumnLinkMode::Copied);
                let saved = (overridable || copied || self.lookups_suspended)
                    && self.accepted_link(reference_field).is_none()
                    && self.stored_row_data.get(&self.fields[reference_field].data_key)
                        .and_then(|value| value.parse::<i64>().ok()) == Some(id);
                let source_value = if saved {
                    self.baseline_manual.get(&column).or_else(|| self.stored_row_data.get(&column))
                } else {
                    data.get(&source_column)
                };
                let Some(source_value) = source_value else { continue; };
                if overridable {
                    if let Some(entry) = self.value_overrides.get_mut(&column)
                        && entry.is_manual()
                    {
                        entry.expected = Some(source_value.clone());
                        continue;
                    }
                    self.value_overrides.insert(column, super::scripts::FormOverride {
                        expected: Some(source_value.clone()),
                        ..Default::default()
                    });
                }
                self.values[field_index] = self
                    .editor_value_from_server(field_index, source_value)
                    .unwrap_or_else(|error| {
                        tracing::debug!("Could not display linked value '{source_column}': {error}");
                        source_value.clone()
                    });
            }
        }
        if self.link_projection_fields.contains_key(&reference_field) {
            self.link_projection_states
                .insert(reference_field, LinkProjectionState::Loaded(id));
        }
    }

    /// Records that the projected values on screen belong to the link values on screen,
    /// as they do right after a stored row is loaded.
    fn mark_link_projections_loaded(&mut self) {
        self.link_projection_states = self
            .link_projection_fields
            .keys()
            .filter_map(|&field_index| {
                let id = self.link_id(field_index)?;
                Some((field_index, LinkProjectionState::Loaded(id)))
            })
            .collect();
    }

    fn link_id(&self, field_index: usize) -> Option<i64> {
        self.values
            .get(field_index)?
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
    }

    /// Finds links whose projected values belong to another row and marks them as
    /// loading. An emptied link has its projections cleared at once, as the server
    /// stores them empty; the result says whether that happened.
    pub fn begin_link_projection_loads(&mut self) -> (Vec<PendingLinkHydration>, bool) {
        let mut loads = Vec::new();
        let mut cleared = false;
        let mut link_fields = self.link_projection_fields.keys().copied().collect::<Vec<_>>();
        link_fields.sort_unstable();
        for field_index in link_fields {
            let state = self.link_projection_states.get(&field_index).copied();
            let Some(id) = self.link_id(field_index) else {
                if self.link_projection_states.remove(&field_index).is_some() {
                    for (projected, _) in self.link_projection_fields[&field_index].clone() {
                        self.clear_projection(projected);
                    }
                    cleared = true;
                }
                continue;
            };
            if state.is_some_and(|state| state.id() == id) {
                continue;
            }
            let Some(table_name) = self.fields[field_index].link_target_table.clone() else {
                continue;
            };
            self.link_projection_states
                .insert(field_index, LinkProjectionState::Loading(id));
            loads.push(PendingLinkHydration {
                field_index,
                table_name,
                id,
            });
        }
        (loads, cleared)
    }

    /// Only the underlying copy changes when the user replaces a link.
    fn clear_projection(&mut self, field_index: usize) {
        let column = &self.fields[field_index].data_key;
        if self.is_overridable_copy(column) {
            if let Some(entry) = self.value_overrides.get_mut(column)
                && entry.is_manual()
            {
                entry.expected = Some(String::new());
                return;
            }
            self.value_overrides.remove(column);
        }
        if let Some(value) = self.values.get_mut(field_index) {
            value.clear();
        }
    }

    /// The sources that copy through this link, with those of the links it copies.
    pub fn copied_through(&self, link_column: &str) -> Vec<&kompress_app::scripts::LinkedValueSource> {
        let mut sources = Vec::<&kompress_app::scripts::LinkedValueSource>::new();
        let mut pending = vec![link_column];
        while let Some(link) = pending.pop() {
            if sources.iter().any(|source| source.link_column == link) { continue; }
            if let Some(source) = self.linked_value_sources.iter().find(|source| source.link_column == link) {
                pending.extend(source.columns.iter().map(|column| column.output.as_str()));
                sources.push(source);
            }
        }
        sources
    }

    /// The links whose copies in the stored row belong to another record or to
    /// values that were accepted again, with the record they hold now. A copied
    /// link moves only with the link it is copied through.
    pub fn moved_links(&self) -> Vec<(&str, Option<i64>)> {
        self.fields.iter().enumerate()
            .filter(|(_, field)| field.is_link
                && self.linked_value_sources.iter().any(|source| source.link_column == field.data_key)
                && !self.linked_value_sources.iter().flat_map(|source| &source.columns)
                    .any(|column| column.output == field.data_key))
            .filter_map(|(index, field)| {
                let stored = self.stored_row_data.get(&field.data_key)
                    .and_then(|value| value.trim().parse::<i64>().ok()).filter(|id| *id > 0);
                // A company that was only typed is not selected yet.
                let selected = self.link_id(index)
                    .filter(|_| !self.company_autocomplete.unaccepted.contains(&index));
                (selected != stored || self.accepted_link(index).is_some())
                    .then_some((field.data_key.as_str(), selected))
            })
            .collect()
    }

    /// Every column copied through a link that moved.
    fn moved_copies(&self) -> HashSet<String> {
        self.moved_links().into_iter()
            .flat_map(|(link, _)| self.copied_through(link))
            .flat_map(|source| &source.columns)
            .map(|column| column.output.clone())
            .collect()
    }

    fn is_manual_copy(&self, column: &str) -> bool {
        self.value_overrides.get(column).is_some_and(|entry| entry.is_manual())
    }

    /// Whether the form neither shows nor holds the copy a moved link needs.
    /// A manual value stays, whatever its link does.
    pub fn lacks_copy(&self, column: &str) -> bool {
        !self.hidden_linked_values.contains_key(column) && !self.is_manual_copy(column)
            && !self.fields.iter().any(|field| field.data_key == column)
    }

    /// Hidden copies belong to one reviewed record and go with it, together with
    /// the copies of the links below.
    pub fn drop_hidden_copies(&mut self, link: usize) {
        let Some(field) = self.fields.get(link) else { return; };
        let copies = self.copied_through(&field.data_key).into_iter()
            .flat_map(|source| &source.columns)
            .map(|column| column.output.clone())
            .collect::<Vec<_>>();
        for column in copies {
            self.hidden_linked_values.remove(&column);
        }
    }

    /// The stored row of a finished save holds the copies of the links it saved.
    /// Only a link that changed during the save still needs its loaded ones.
    pub fn drop_saved_copies(&mut self) {
        let moved = self.moved_copies();
        self.hidden_linked_values.retain(|column, _| moved.contains(column));
    }

    /// Puts the copied values a save resolved into the form: shown columns get
    /// their display value, the others are kept for the scripts until their link
    /// changes. Shown columns now belong to the link on screen, so its background
    /// load has nothing left to do.
    pub fn apply_saved_linked_values(&mut self, values: HashMap<String, String>) {
        let mut filled = HashSet::new();
        for (column, value) in values {
            let shown = self
                .link_projection_fields
                .values()
                .flatten()
                .map(|(field_index, _)| *field_index)
                .find(|field_index| self.fields[*field_index].data_key == column);
            match shown {
                Some(field_index) => {
                    filled.insert(field_index);
                    self.values[field_index] = self
                        .editor_value_from_server(field_index, &value)
                        .unwrap_or_else(|error| {
                            tracing::debug!("Could not display linked value '{column}': {error}");
                            value
                        });
                }
                None => {
                    self.hidden_linked_values.insert(column, value);
                }
            }
        }
        let links = self.link_projection_fields.iter()
            .filter(|(_, projected)| projected.iter().any(|(field_index, _)| filled.contains(field_index)))
            .map(|(link, _)| *link)
            .collect::<Vec<_>>();
        for link in links {
            match self.link_id(link) {
                Some(id) => self.link_projection_states.insert(link, LinkProjectionState::Loaded(id)),
                None => self.link_projection_states.remove(&link),
            };
        }
    }

    /// Applies a loaded linked row if the link still waits for it, and says whether
    /// the projected values changed. `None` records a failed load.
    pub fn finish_link_projection_load(
        &mut self,
        field_index: usize,
        id: i64,
        data: Option<&HashMap<String, String>>,
    ) -> bool {
        if self.link_projection_states.get(&field_index) != Some(&LinkProjectionState::Loading(id)) {
            return false;
        }
        match data {
            Some(data) => {
                self.apply_link_projection_hydration(field_index, id, data);
                true
            }
            None => {
                self.link_projection_states
                    .insert(field_index, LinkProjectionState::Failed(id));
                false
            }
        }
    }

    pub fn set_reference_displays(&mut self, displays: Vec<ReferenceDisplayFields>) {
        self.reference_displays = displays
            .into_iter()
            .map(|display| (display.reference_field, display))
            .collect();
    }

    pub fn set_child_references(&mut self, references: Vec<ChildReferenceField>) {
        self.child_references = references
            .into_iter()
            .map(|reference| (reference.field_index, reference))
            .collect();
    }

    pub fn is_child_reference(&self, field_index: usize) -> bool {
        self.child_references.contains_key(&field_index)
    }

    pub fn refresh_child_references(
        &mut self,
        profile_name: &str,
        columns: &[common::proto::kompress::table_structure::TableColumn],
        hidden_columns: &HashSet<&str>,
    ) -> anyhow::Result<()> {
        let references = columns.iter().filter_map(|column| {
            column.child_reference.as_ref()
                .filter(|_| !hidden_columns.contains(column.name.as_str()))
                .map(|reference| (&column.name, reference))
        }).collect::<Vec<_>>();
        for (name, reference) in &references {
            anyhow::ensure!(reference.profile_name == profile_name,
                "Child reference '{name}' belongs to an unexpected profile '{}': expected '{profile_name}'",
                reference.profile_name);
        }

        // Child references follow the stored fields after money and forward-link layout.
        let field_count = self.fields.len() - self.child_references.len();
        self.fields.truncate(field_count);
        self.values.truncate(field_count);
        self.baseline_values.truncate(field_count);
        self.field_semantics.truncate(field_count);
        #[cfg(feature = "validation")]
        {
            self.field_validations.truncate(field_count);
            self.server_validations.truncate(field_count);
        }
        self.child_references.clear();
        self.child_reference_profile = profile_name.to_string();

        for (name, reference) in references {
            let field_index = self.fields.len();
            self.fields.push(FieldDefinition {
                original_display_name: name.clone(),
                display_name: format!("{name} [ch]"),
                data_key: name.clone(),
                field_type: FieldType::ChildReference,
                is_link: false,
                is_computed: true,
                link_target_table: None,
            });
            self.values.push(String::new());
            self.baseline_values.push(String::new());
            self.field_semantics.push(None);
            #[cfg(feature = "validation")]
            {
                self.field_validations.push(None);
                self.server_validations.push(None);
            }
            self.child_references.insert(field_index, ChildReferenceField {
                field_index,
                child_table: reference.table_name.clone(),
                foreign_key: reference.link_column.clone(),
            });
        }
        self.queue_child_reference_counts();
        Ok(())
    }

    pub fn set_child_reference_count(&mut self, field_index: usize, count: u64) {
        if !self.is_child_reference(field_index) {
            return;
        }
        if let Some(value) = self.values.get_mut(field_index) {
            *value = if count == 0 {
                "empty".to_string()
            } else {
                count.to_string()
            };
        }
        if let (Some(value), Some(baseline)) = (
            self.values.get(field_index),
            self.baseline_values.get_mut(field_index),
        ) {
            baseline.clone_from(value);
        }
    }

    pub fn queue_child_reference_counts(&mut self) {
        self.child_count_request = None;
        self.child_counts_pending = self.id > 0 && !self.child_references.is_empty();
        if self.child_counts_pending {
            self.child_count_request = Some(std::sync::Arc::new(()));
        }
        for index in self.child_references.keys().copied().collect::<Vec<_>>() {
            if self.id <= 0 {
                self.set_child_reference_count(index, 0);
            } else if let Some(value) = self.values.get_mut(index) {
                *value = "…".to_string();
            }
        }
    }

    pub fn apply_child_reference_counts(
        &mut self,
        request: &std::sync::Arc<()>,
        row_id: i64,
        counts: Vec<(usize, Result<u64, String>)>,
    ) -> bool {
        if self.id != row_id || !self.child_count_request.as_ref()
            .is_some_and(|current| std::sync::Arc::ptr_eq(current, request))
        {
            return false;
        }
        self.child_count_request = None;
        self.child_counts_pending = false;
        for (index, count) in counts {
            match count {
                Ok(count) => self.set_child_reference_count(index, count),
                Err(error) => {
                    tracing::warn!("Failed to refresh child count: {}", error);
                    if let Some(value) = self.values.get_mut(index) {
                        *value = "?".to_string();
                    }
                }
            }
        }
        true
    }

    pub fn apply_filter_locked_values(&mut self) {
        let values = self
            .active_filter
            .as_ref()
            .map(|filter| filter.locked_values.clone())
            .unwrap_or_default();
        for (data_key, value) in values {
            if let Some(field_index) = self
                .fields
                .iter()
                .position(|field| field.data_key == data_key)
            {
                self.assign_new_row_value(field_index, value);
            }
        }
    }
}
