use std::collections::{HashMap, HashSet};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

use common::company_registry::{DIRECTORY_TABLE, RegistryClient, merge_suggestions};
use common::domain::ReviewedLink;
use common::proto::kompress::companies::*;
use tui_pages::canvas::SuggestionItem;

use crate::editor_instance::EditorInstanceId;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

#[derive(Debug, Default)]
pub struct CompanyAutocomplete {
    pub suggestions: Vec<CompanySuggestion>,
    pub suggestion_field: Option<usize>,
    pub generation: Arc<AtomicU64>,
    pub pending: HashMap<usize, CompanySuggestion>,
    pub verifying: HashMap<usize, u64>,
    pub field_versions: HashMap<usize, u64>,
    /// Directory records the person accepted, with the revision they saw. Read
    /// them through `FormState::accepted_link`, the field can have moved on.
    pub selected: HashMap<usize, ReviewedLink>,
    pub unaccepted: HashSet<usize>,
    pub task: Option<Arc<tokio::task::AbortHandle>>,
}

impl Clone for CompanyAutocomplete {
    fn clone(&self) -> Self {
        Self {
            suggestions: self.suggestions.clone(),
            suggestion_field: self.suggestion_field,
            generation: Arc::new(AtomicU64::new(self.generation.load(Ordering::Relaxed))),
            pending: HashMap::new(),
            verifying: HashMap::new(),
            field_versions: self.field_versions.clone(),
            selected: self.selected.clone(),
            unaccepted: self.unaccepted.clone(),
            task: None,
        }
    }
}

impl CompanyAutocomplete {
    pub fn invalidate(&mut self) -> u64 {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.suggestions.clear();
        self.suggestion_field = None;
        self.generation.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn reset(&mut self) {
        self.invalidate();
        *self = Self::default();
    }

    pub fn edit(&mut self, field: usize) {
        self.invalidate();
        self.selected.remove(&field);
        self.pending.remove(&field);
        self.verifying.remove(&field);
        let version = self.field_versions.entry(field).or_default();
        *version = version.wrapping_add(1);
        self.unaccepted.insert(field);
    }

    pub fn suggestion_items(&self, field: usize, query: &str) -> Vec<SuggestionItem> {
        if self.suggestion_field != Some(field) {
            return Vec::new();
        }
        self.suggestions
            .iter()
            .filter_map(|suggestion| {
                let key = suggestion.key.as_ref()?;
                let details = suggestion.details.as_ref()?;
                let source = match CompanySource::try_from(key.source).ok()? {
                    CompanySource::SlovakRpo => "RPO",
                    CompanySource::CzechAres => "ARES",
                    CompanySource::Gleif => "GLEIF",
                    CompanySource::Manual => "Own",
                    CompanySource::Unspecified => return None,
                };
                let display = if key.source == CompanySource::Gleif as i32
                    && key.id.starts_with(&query.trim().to_ascii_uppercase())
                {
                    format!(
                        "{} · {} · {} · {} · {source}",
                        key.id, details.name, details.country_code, details.address
                    )
                } else if query.trim().bytes().all(|c| c.is_ascii_digit()) {
                    format!(
                        "{} · {} · {} · {} · {source}",
                        details.registration_number,
                        details.name,
                        details.country_code,
                        details.address
                    )
                } else {
                    format!(
                        "{} · {} · {} · {} · {source}",
                        details.name,
                        details.registration_number,
                        details.country_code,
                        details.address
                    )
                };
                Some(SuggestionItem::new(display, token(key)))
            })
            .collect()
    }
}

fn token(key: &CompanyKey) -> String {
    format!("{}:{}", key.source, key.id)
}

pub fn completion_suffix(typed: &str, display: &str) -> Option<String> {
    let mut characters = display.chars();
    if typed.chars().all(|typed| {
        characters
            .next()
            .is_some_and(|next| typed.to_lowercase().eq(next.to_lowercase()))
    }) {
        let rest: String = characters.collect();
        if !rest.is_empty() {
            return Some(rest);
        }
    }
    None
}

pub fn field_directory(form: &super::FormState, index: usize) -> Option<CompanyDirectory> {
    if !is_company_field(form, index) { return None; }
    let (source, options) = form.company_source_fields.iter().find_map(|(source, (link, options))| {
        (*link == index).then_some((*source, options))
    })?;
    let value = form.values.get(source)?;
    if value.is_empty() { return None; }
    options.get(value).copied()
}

pub fn is_company_field(form: &super::FormState, index: usize) -> bool {
    form.fields.get(index).and_then(|field| field.link_target_table.as_deref()) == Some(DIRECTORY_TABLE)
}

pub fn ensure_ready(form: &super::FormState) -> anyhow::Result<()> {
    let state = &form.company_autocomplete;
    if !state.pending.is_empty()
        || !state.verifying.is_empty()
        || state.unaccepted.iter().any(|index| {
            form.values
                .get(*index)
                .is_some_and(|value| !value.is_empty())
        })
    {
        anyhow::bail!(
            "Select and verify the company suggestion before saving, or clear the optional company field"
        );
    }
    Ok(())
}

pub fn accept(form: &mut super::FormState, index: usize, suggestion: &SuggestionItem) -> bool {
    if !is_company_field(form, index) {
        return false;
    }
    if form.company_autocomplete.suggestion_field != Some(index) {
        return true;
    }
    if let Some(company) = form
        .company_autocomplete
        .suggestions
        .iter()
        .find(|company| {
            company
                .key
                .as_ref()
                .is_some_and(|key| token(key) == suggestion.value_to_store)
        })
        .cloned()
    {
        form.company_autocomplete.invalidate();
        form.company_autocomplete.pending.insert(index, company);
        form.company_autocomplete.unaccepted.insert(index);
    }
    true
}

pub async fn lookup(
    client: &mut GrpcClient,
    profile: String,
    directory: Option<CompanyDirectory>,
    query: String,
) -> Result<Vec<CompanySuggestion>, String> {
    let directories = match directory {
        Some(directory) => vec![directory],
        None => client.list_company_sources(ListCompanySourcesRequest {
            profile_name: profile.clone(),
        }).await.map_err(|error| error.to_string())?,
    };
    // Directories are searched side by side; a slow or failing one must not hide the others.
    let mut searches = tokio::task::JoinSet::new();
    for (index, directory) in directories.into_iter().enumerate() {
        let (mut client, profile, query) = (client.clone(), profile.clone(), query.clone());
        searches.spawn(async move {
            let result = tokio::time::timeout(Duration::from_secs(10), lookup_directory(&mut client, profile, directory, query))
                .await
                .unwrap_or_else(|_| Err("Company lookup timed out".to_string()));
            (index, result)
        });
    }
    let mut results = Vec::new();
    while let Some(joined) = searches.join_next().await {
        results.push(joined.map_err(|error| error.to_string())?);
    }
    results.sort_by_key(|(index, _)| *index);
    let mut suggestions = Vec::new();
    let mut first_error = None;
    let mut any_succeeded = false;
    for (_, result) in results {
        match result {
            Ok(found) => {
                any_succeeded = true;
                suggestions = merge_suggestions(suggestions, found);
            }
            Err(error) => {
                first_error.get_or_insert(error);
            }
        }
    }
    match (any_succeeded, first_error) {
        (false, Some(error)) => Err(error),
        _ => Ok(suggestions),
    }
}

async fn lookup_directory(
    client: &mut GrpcClient,
    profile: String,
    directory: CompanyDirectory,
    query: String,
) -> Result<Vec<CompanySuggestion>, String> {
    let direct = async {
        if directory == CompanyDirectory::Manual {
            return Ok(SearchCompaniesResponse::default());
        }
        static REGISTRY: std::sync::OnceLock<Result<RegistryClient, String>> =
            std::sync::OnceLock::new();
        REGISTRY
            .get_or_init(|| RegistryClient::new(Duration::from_millis(1500)))
            .as_ref()
            .map_err(Clone::clone)?
            .search(directory, &query)
            .await
    };
    let saved = client.search_companies(SearchCompaniesRequest {
        profile_name: profile.clone(),
        query: query.clone(),
        registry_lookup: RegistryLookup::SavedOnly.into(),
        directory: directory.into(),
    });
    let (direct, saved) = tokio::join!(direct, saved);
    let mut saved = saved.map_err(|error| error.to_string())?;
    let unavailable = match direct {
        Ok(remote) => {
            saved.suggestions = merge_suggestions(saved.suggestions, remote.suggestions);
            remote.registry_unavailable
        }
        Err(_) => true,
    };
    if unavailable {
        match client
            .search_companies(SearchCompaniesRequest {
                profile_name: profile,
                query,
                registry_lookup: RegistryLookup::Fallback.into(),
                directory: directory.into(),
            })
            .await
        {
            Ok(response) => {
                saved.suggestions = merge_suggestions(saved.suggestions, response.suggestions)
            }
            Err(_) if !saved.suggestions.is_empty() => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(saved.suggestions)
}

pub struct SelectionResult {
    editor: EditorInstanceId,
    generation: Arc<AtomicU64>,
    version: u64,
    field: usize,
    query: String,
    company: CompanySuggestion,
    result: Result<
        (
            SelectCompanyResponse,
            Option<(ReviewedLink, common::proto::kompress::tables_data::GetTableDataResponse)>,
        ),
        String,
    >,
}

pub fn process(app: &mut AppState, grpc: &GrpcClient) -> bool {
    let mut jobs = Vec::new();
    for (instance, editor) in &mut app.form_editor {
        let form = editor.data_provider_mut();
        for (field, company) in std::mem::take(&mut form.company_autocomplete.pending) {
            let version = *form
                .company_autocomplete
                .field_versions
                .get(&field)
                .unwrap_or(&0);
            let Some(directory) = company.key.as_ref()
                .and_then(|key| CompanySource::try_from(key.source).ok())
                .and_then(CompanyDirectory::from_source) else {
                continue;
            };
            form.company_autocomplete.verifying.insert(field, version);
            jobs.push((
                directory,
                instance.clone(),
                form.company_autocomplete.generation.clone(),
                version,
                field,
                form.values[field].clone(),
                form.owner_profile.clone(),
                company,
            ));
        }
    }
    for (directory, editor, generation, version, field, query, profile, company) in jobs {
        let sender = app.forms_runtime.company_sender.clone();
        let mut client = grpc.clone();
        app.forms_runtime.begin_job();
        app.interaction.command_message = "Verifying company…".into();
        tokio::spawn(async move {
            let result = tokio::time::timeout(Duration::from_secs(10), async {
                let selection = client
                    .select_company(SelectCompanyRequest {
                        profile_name: profile.clone(),
                        key: company.key.clone(),
                        directory: directory.into(),
                        preview: company.details.clone(),
                    })
                    .await?;
                let row = if selection.preview_changed {
                    None
                } else {
                    let link = ReviewedLink::try_from(&selection)?;
                    let row = client.get_table_data(profile, DIRECTORY_TABLE.into(), link.id.get()).await?;
                    anyhow::ensure!(
                        row.data.get("row_revision").and_then(|v| v.parse().ok()) == Some(link.revision),
                        "Company changed during selection. Repeat the lookup.");
                    Some((link, row))
                };
                Ok::<_, anyhow::Error>((selection, row))
            })
            .await
            .map_err(|_| "Company verification timed out; retry.".to_string())
            .and_then(|result| result.map_err(|error| error.to_string()));
            let _ = sender.send(SelectionResult {
                editor,
                generation,
                version,
                field,
                query,
                company,
                result,
            });
        });
    }
    let mut redraw = false;
    let mut refresh = Vec::new();
    while let Ok(update) = app.forms_runtime.company_receiver.try_recv() {
        app.forms_runtime.finish_job();
        let Some(editor) = app.editor_for_instance(&update.editor) else {
            continue;
        };
        let current_field = editor.current_field();
        let form = editor.data_provider_mut();
        if !Arc::ptr_eq(&form.company_autocomplete.generation, &update.generation)
            || form
                .company_autocomplete
                .field_versions
                .get(&update.field)
                .copied()
                .unwrap_or(0)
                != update.version
            || form.values.get(update.field) != Some(&update.query)
        {
            continue;
        }
        form.company_autocomplete.verifying.remove(&update.field);
        match update.result {
            Ok((selection, _)) if selection.preview_changed => {
                if current_field == update.field {
                    form.company_autocomplete.invalidate();
                    form.company_autocomplete.suggestion_field = Some(update.field);
                    form.company_autocomplete.suggestions = vec![CompanySuggestion {
                        key: update.company.key,
                        details: selection.details,
                    }];
                    let items = form
                        .company_autocomplete
                        .suggestion_items(update.field, &update.query);
                    let _ = editor.trigger_suggestions();
                    editor.apply_suggestions(items);
                }
                app.interaction.command_message =
                    "Company details changed. Review or repeat that lookup, then accept again."
                        .into();
            }
            Ok((_, Some((link, row)))) => {
                let id = link.id.get();
                form.set_field_value_with_mode(update.field, id.to_string(), true);
                *form
                    .company_autocomplete
                    .field_versions
                    .entry(update.field)
                    .or_default() += 1;
                form.company_autocomplete.unaccepted.remove(&update.field);
                form.company_autocomplete.selected.insert(update.field, link);
                form.drop_hidden_copies(update.field);
                form.apply_link_hydration(update.field, &row.row_display_values, id);
                form.apply_link_projection_hydration(update.field, id, &row.data);
                let column = form.fields[update.field].data_key.clone();
                use common::proto::kompress::tables_data::{ResolvedLinkValues, ResolvedTableLink};
                form.resolved_links.insert(column, ResolvedTableLink {
                    id,
                    effective: Some(ResolvedLinkValues {
                        live: false,
                        links: HashMap::new(),
                        source_revision: link.revision.get(),
                        data: row.data,
                        row_display_values: row.row_display_values, row_display_columns: row.row_display_columns,
                    }),
                    ..Default::default()
                });
                form.recompute_unsaved_changes();
                refresh.push(update.editor);
                app.interaction.command_message = update
                    .company
                    .key
                    .as_ref()
                    .and_then(|key| CompanySource::try_from(key.source).ok())
                    .map(|source| {
                        format!(
                            "Company selected · {}",
                            common::company_registry::attribution(source)
                        )
                    })
                    .unwrap_or_else(|| "Company selected".into());
            }
            Ok(_) => {
                app.interaction.command_message =
                    "Company verification returned no saved record; retry.".into();
            }
            Err(error) => {
                app.interaction.command_message =
                    format!("Company verification failed: {error}. Retry the lookup.");
            }
        }
        redraw = true;
    }
    for instance in refresh {
        let _ = super::runtime::schedule_full_computed_refresh_for_instance(grpc, app, &instance);
    }
    redraw
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::company_registry::DIRECTORY_TABLE;
    use tui_pages::canvas::DataProvider;

    #[test]
    fn typed_ico_is_not_a_saved_link_and_cannot_be_saved_before_acceptance() {
        let mut form = super::super::FormState::new(
            "profile".into(),
            "orders".into(),
            vec![super::super::FieldDefinition {
                original_display_name: "Company".into(),
                display_name: "Company".into(),
                data_key: "company".into(),
                field_type: common::field_type::FieldType::Link(DIRECTORY_TABLE.to_string()),
                is_link: true,
                is_computed: false,
                link_target_table: Some(DIRECTORY_TABLE.into()),
            }],
        );
        form.fields.push(super::super::FieldDefinition {
            original_display_name: "Origin".into(),
            display_name: "Origin".into(),
            data_key: "origin".into(),
            field_type: common::field_type::FieldType::CompanySource,
            is_link: false,
            is_computed: false,
            link_target_table: None,
        });
        form.values.push(String::new());
        form.baseline_values.push(String::new());
        form.company_source_fields.insert(1, (0, HashMap::from([
            ("Local registry".into(), CompanyDirectory::Sk),
            ("Own records".into(), CompanyDirectory::Manual),
        ])));
        assert_eq!(field_directory(&form, 0), None);
        form.set_field_value(1, "Local registry".into());
        assert_eq!(field_directory(&form, 0), Some(CompanyDirectory::Sk));
        form.set_field_value(0, "00123456".into());
        assert!(form.pending_link_hydrations().is_empty());
        assert!(ensure_ready(&form).is_err());
        form.company_autocomplete.pending.insert(0, CompanySuggestion::default());
        form.link_display_map.insert(0, "Old company".into());
        form.set_field_value(1, "Own records".into());
        assert_eq!(field_directory(&form, 0), Some(CompanyDirectory::Manual));
        assert!(form.values[0].is_empty());
        assert!(!form.link_display_map.contains_key(&0));
        assert!(form.company_autocomplete.pending.is_empty());
        form.set_field_value(1, "unknown".into());
        assert_eq!(field_directory(&form, 0), None);
        form.set_field_value(0, String::new());
        assert!(ensure_ready(&form).is_ok());
    }

    fn order_form(
        overrides: Vec<common::proto::kompress::tables_data::ValueOverride>,
    ) -> super::super::FormState {
        let field = |name: &str, field_type: common::field_type::FieldType| super::super::FieldDefinition {
            original_display_name: name.into(),
            display_name: name.into(),
            data_key: name.into(),
            link_target_table: field_type.link_target().map(str::to_owned),
            is_link: field_type.link_target().is_some(),
            field_type,
            is_computed: false,
        };
        let mut form = super::super::FormState::new("profile".into(), "orders".into(), vec![
            field("company", common::field_type::FieldType::Link(DIRECTORY_TABLE.to_string())),
            field("note", common::field_type::FieldType::Text),
        ]);
        if !overrides.is_empty() {
            form.set_table_scripts(vec![crate::pages::forms::scripts::FormTableScript {
                enforcement: common::blueprint::ScriptEnforcement::Overridable,
                id: 1,
                target_column: "company".into(),
                target_column_type: common::field_type::FieldType::Link(DIRECTORY_TABLE.to_string()),
                script: String::new(),
                description: String::new(),
                display_equation: String::new(),
                dependencies: Vec::new(),
                client_evaluable: false,
            }]);
        }
        form.update_from_response(super::super::LoadedFormRecord::from_position_response(HashMap::from([
            ("id".into(), "7".into()), ("company".into(), "42".into()), ("note".into(), "draft".into()),
        ]), 1).with_value_overrides(overrides)).unwrap();
        form
    }

    fn company_write(form: &super::super::FormState) -> Option<common::proto::kompress::common::cell_write::Operation> {
        use common::proto::kompress::common::CellKind;
        use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
        let schema = TableStructureResponse { columns: form.fields.iter().map(|field| TableColumn {
            name: field.data_key.clone(), field_type: field.field_type.to_string(),
            cell_kind: if field.is_link { CellKind::Link } else { CellKind::Text } as i32,
            ..Default::default()
        }).collect() };
        form.convert_save_data(&form.canonical_row_data().unwrap(), &schema).unwrap()
            .remove("company").map(|write| write.operation.unwrap())
    }

    #[test]
    fn saves_and_previews_accept_the_reviewed_values_of_an_unchanged_record() {
        use common::proto::kompress::common::{AcceptLink, LinkValue, cell_value::Kind, cell_write::Operation};
        let mut form = order_form(Vec::new());
        assert!(form.accepted_links().is_empty());
        assert_eq!(company_write(&form), None);

        let link = ReviewedLink::new(42, 9_007_199_254_740_993).unwrap();
        form.company_autocomplete.selected.insert(0, link);
        form.recompute_unsaved_changes();
        assert!(form.has_unsaved_changes, "new values are a change of the same record");
        let accepted = HashMap::from([("company".to_string(), link)]);
        assert_eq!(form.accepted_links(), accepted);
        assert_eq!(form.script_row_data().unwrap()["company"], "42");
        assert_eq!(company_write(&form), Some(Operation::AcceptLink(AcceptLink {
            id: 42, reviewed_revision: 9_007_199_254_740_993,
        })));

        // A recalculation works on a copy of the form and keeps the acceptance.
        let mut candidate = form.clone();
        candidate.apply_saved_linked_values(HashMap::from([("hidden".into(), "new".into())]));
        assert_eq!(candidate.accepted_links(), accepted);
        // Another record was never reviewed, wherever it came from.
        candidate.set_field_value_with_mode(0, "43".into(), false);
        assert!(candidate.accepted_links().is_empty());
        assert!(matches!(company_write(&candidate), Some(Operation::Value(value))
            if value.kind == Some(Kind::Link(LinkValue { id: 43 }))));

        form.sync_baseline();
        assert!(form.accepted_links().is_empty());
        assert_eq!(company_write(&form), None);
    }

    #[test]
    fn an_accepted_link_is_the_manual_choice_of_a_calculated_field_until_its_reset() {
        use common::proto::kompress::common::{AcceptLink, cell_write::Operation};
        use common::proto::kompress::tables_data::{OverrideSource, ValueOverride};
        let mut form = order_form(vec![ValueOverride {
            column: "company".into(), expected_value: "42".into(), actual_value: "42".into(),
            source: OverrideSource::Script as i32, ..Default::default()
        }]);
        assert_eq!(company_write(&form), None, "a saved manual link is omitted until it changes");

        let link = ReviewedLink::new(42, 8).unwrap();
        form.company_autocomplete.selected.insert(0, link);
        assert_eq!(form.accepted_links(), HashMap::from([("company".to_string(), link)]));
        assert_eq!(company_write(&form), Some(Operation::AcceptLink(AcceptLink { id: 42, reviewed_revision: 8 })));

        assert!(crate::pages::forms::scripts::reset_value_override(&mut form, 0));
        assert_eq!(form.values[0], "42");
        assert!(form.accepted_links().is_empty());
        assert!(matches!(company_write(&form), Some(Operation::Automatic(_))));
    }

    #[test]
    fn row_reset_discards_pending_company_state() {
        let mut state = CompanyAutocomplete::default();
        state.unaccepted.insert(0);
        let link = ReviewedLink::new(42, 3).unwrap();
        state.selected.insert(1, link);
        assert_eq!(state.clone().selected.get(&1), Some(&link));
        let generation = state.generation.clone();
        state.reset();
        assert!(state.unaccepted.is_empty());
        assert!(state.selected.is_empty());
        assert!(!Arc::ptr_eq(&state.generation, &generation));
    }

    #[test]
    fn same_id_in_different_sources_has_distinct_selection_identity() {
        assert_ne!(
            token(&CompanyKey {
                source: CompanySource::Manual.into(),
                id: "1".into()
            }),
            token(&CompanyKey {
                source: CompanySource::SlovakRpo.into(),
                id: "1".into()
            })
        );
    }

    #[test]
    fn edits_invalidate_old_results_and_pending_acceptance() {
        let mut state = CompanyAutocomplete::default();
        let old = state.generation.load(Ordering::Relaxed);
        state.pending.insert(0, CompanySuggestion::default());
        state.verifying.insert(1, 7);
        state.edit(0);
        assert_ne!(state.generation.load(Ordering::Relaxed), old);
        assert!(state.pending.is_empty());
        assert_eq!(state.verifying.get(&1), Some(&7));
    }

    #[test]
    fn restored_draft_keeps_unaccepted_input_without_stranded_background_jobs() {
        let mut state = CompanyAutocomplete::default();
        state.verifying.insert(0, 1);
        state.unaccepted.insert(0);
        let draft = state.clone();
        assert!(draft.verifying.is_empty());
        assert!(draft.unaccepted.contains(&0));
        assert!(!Arc::ptr_eq(&draft.generation, &state.generation));
    }

    #[test]
    fn completion_uses_readable_unicode_prefix_not_source_key() {
        assert_eq!(
            completion_suffix("žl", "Žltá firma"),
            Some("tá firma".into())
        );
        assert_eq!(
            completion_suffix("001", "00123456 · Company"),
            Some("23456 · Company".into())
        );
        assert_eq!(completion_suffix("Other", "Company"), None);
    }
}
