use crate::buffer::{DocumentArchiveEntry, PrintPreviewData};
use crate::dialog::state::DialogData;
use crate::focus_manager::ClientFocusManager;
use crate::focus_manager::FocusManagerExt;
use crate::pages::print::state::{PrintState, PrintTemplateKind};
use crate::picker::{
    ClientPickerExt, DocumentPickerState, PickerData, PickerEntry, PickerField, PickerScope,
    client_field_weights,
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use common::proto::kompress::document_data::{
    Document, DocumentTemplateVersion, GetDocumentRequest, GetDocumentVersionRequest,
    SaveDocumentRequest, SourceRecord, UpdateDocumentRequest,
};
use std::collections::HashSet;
use std::collections::{HashMap, VecDeque};

pub fn list_enabled_document_templates(
    grpc: &mut GrpcClient,
    profile_name: &str,
) -> Result<Vec<DocumentTemplateVersion>, String> {
    let response = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current()
            .block_on(grpc.list_enabled_document_templates(profile_name.to_string()))
    })
    .map_err(|error| {
        format!("Failed to load enabled Typst templates for {profile_name}: {error:#}")
    })?;
    Ok(response.templates)
}

pub fn hydrate_automatic_parent_sources(
    app_state: &mut AppState,
    grpc: &GrpcClient,
    context: &crate::buffer::PrintContext,
) -> Result<usize, String> {
    let form = app_state
        .form_state_for_path_ref(&context.path)
        .ok_or_else(|| "Current form row is not loaded.".to_string())?;
    let root_values = form
        .fields
        .iter()
        .zip(form.values.iter())
        .map(|(field, value)| (field.data_key.clone(), value.clone()))
        .collect::<HashMap<_, _>>();
    let relationships = app_state
        .profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == context.profile_name)
        .map(|profile| {
            profile
                .tables
                .iter()
                .map(|table| {
                    let parents = table
                        .depends_on
                        .iter()
                        .map(|dependency| {
                            (
                                dependency.table_name.clone(),
                                dependency.column_name.clone(),
                            )
                        })
                        .collect::<Vec<_>>();
                    (table.name.clone(), parents)
                })
                .collect::<HashMap<_, _>>()
        })
        .unwrap_or_default();
    let profile_name = context.profile_name.clone();
    let root_table = context.table_name.clone();
    let mut grpc = grpc.clone();
    let loaded = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(async move {
            let mut loaded = HashMap::new();
            let mut visited = HashSet::new();
            let mut queue = VecDeque::from([(root_table, root_values)]);
            while let Some((table, values)) = queue.pop_front() {
                let Some(parents) = relationships.get(&table) else {
                    continue;
                };
                for (parent, foreign_key) in parents {
                    let foreign_key = foreign_key.clone();
                    let Some(row_id) = values
                        .get(&foreign_key)
                        .and_then(|value| value.parse::<i64>().ok())
                        .filter(|row_id| *row_id > 0)
                    else {
                        continue;
                    };
                    if !visited.insert((parent.clone(), row_id)) {
                        continue;
                    }
                    let response = grpc
                        .get_table_data(profile_name.clone(), parent.clone(), row_id)
                        .await
                        .map_err(|error| {
                            format!(
                                "Failed to load automatic print source {parent}:{row_id}: {error:#}"
                            )
                        })?;
                    let row_key = format!("{parent}:{row_id}");
                    queue.push_back((parent.clone(), response.data.clone()));
                    loaded.insert(row_key, response.data);
                }
            }
            Ok::<_, String>(loaded)
        })
    })?;
    let count = loaded.len();
    let form = app_state
        .form_state_for_path(&context.path)
        .ok_or_else(|| "Current form row is not loaded.".to_string())?;
    form.related_row_cache.extend(loaded);
    Ok(count)
}

pub fn handle_export_json_action(
    page: &PrintState,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
) {
    let export_json = match page.build_export_json(app_state) {
        Ok(value) => value,
        Err(message) => {
            show_export_failed(app_state, orchestrator, message);
            return;
        }
    };

    let text = match serde_json::to_string_pretty(&export_json) {
        Ok(text) => text,
        Err(error) => {
            show_export_failed(
                app_state,
                orchestrator,
                format!("Failed to encode print JSON: {error}"),
            );
            return;
        }
    };

    let request = match build_save_document_request(page, app_state, text.clone()) {
        Ok(request) => request,
        Err(message) => {
            show_export_failed(app_state, orchestrator, message);
            return;
        }
    };
    let source_records = request.source_records.clone();
    let template_name = page
        .selected_template()
        .map(|template| template.name.clone());
    let template_kind = Some(PrintTemplateKind::Typst.label().to_string());
    let template_path = page
        .selected_template()
        .map(|template| template.template_path.display().to_string());
    let save_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(grpc.save_document(request))
    });
    let response = match save_result {
        Ok(response) => response,
        Err(error) => {
            show_export_failed(
                app_state,
                orchestrator,
                format!("Failed to save generated print JSON: {error:#}"),
            );
            return;
        }
    };

    let xml_path = match super::xml::write_xml_output(
        page,
        &export_json,
        &app_state.client_paths,
        &app_state.output_dir,
    ) {
        Ok(path) => path,
        Err(message) => {
            show_export_failed(app_state, orchestrator, message);
            return;
        }
    };

    let (rendered_output, _) = match render_preview_output(page, &export_json) {
        Ok(output) => output,
        Err(message) => {
            show_export_failed(app_state, orchestrator, message);
            return;
        }
    };
    let output_path = match write_rendered_text_output(page, &rendered_output, app_state) {
        Ok(path) => path,
        Err(message) => {
            show_export_failed(app_state, orchestrator, message);
            return;
        }
    };

    let mut message = match output_path.as_deref() {
        Some(text_path) => format!(
            "Generated print JSON saved. XML written to {}. Text written to {}.",
            xml_path.display(),
            text_path
        ),
        None => format!(
            "Generated print JSON saved. XML written to {}.",
            xml_path.display()
        ),
    };
    let unresolved_count = page.unresolved_target_count();
    if unresolved_count > 0 {
        message.push_str(&format!(
            " Warning: {unresolved_count} values still need adjustment in the editor."
        ));
    }
    app_state.pending_print_preview = Some(PrintPreviewData {
        context: page.context.clone(),
        document_run_id: response.document_id,
        schema_id: None,
        version_number: response.version_number,
        source_records,
        template_name,
        template_kind,
        template_path,
        data_json: text,
        rendered_output,
        output_path,
        archive_entries: Vec::new(),
    });
    app_state.interaction.command_message = message.clone();
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
        &crate::tr!("dialog-export-success-title"),
        &message,
        vec![crate::tr!("common-close"), crate::tr!("common-preview")],
        crate::ui::handlers::context::DialogPurpose::PrintExportSuccess,
    )));
}

pub fn handle_save_preview_action(
    page: &mut crate::pages::print::state::PrintPreviewState,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
) {
    let adjusted_json = page.edited_json();
    let data_json = match serde_json::to_string_pretty(&adjusted_json) {
        Ok(data_json) => data_json,
        Err(error) => {
            show_export_failed(
                app_state,
                orchestrator,
                format!("Failed to encode adjusted print JSON: {error}"),
            );
            return;
        }
    };
    let request = UpdateDocumentRequest {
        profile_name: page
            .data
            .source_records
            .first()
            .map(|source| source.profile_name.clone())
            .unwrap_or_default(),
        expected_version_number: page.data.version_number,
        document_id: page.data.document_run_id,
        data_json: data_json.clone(),
    };
    let save_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(grpc.update_document(request))
    });
    let response = match save_result {
        Ok(response) => response,
        Err(error) => {
            show_export_failed(
                app_state,
                orchestrator,
                format!("Failed to save adjusted print JSON: {error:#}"),
            );
            return;
        }
    };

    refresh_latest_saved_preview(
        page,
        response.document_id,
        response.version_number,
        app_state,
        orchestrator,
        grpc,
    );

    let message = format!("Saved adjusted print snapshot {}.", response.snapshot_id);
    app_state.interaction.command_message = message.clone();
    orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(page.page_spec()));
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
        &crate::tr!("dialog-export-success-title"),
        &message,
        vec![crate::tr!("common-ok")],
        crate::ui::handlers::context::DialogPurpose::PrintExportSuccess,
    )));
}

fn refresh_latest_saved_preview(
    page: &mut crate::pages::print::state::PrintPreviewState,
    document_run_id: i64,
    expected_version: i32,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
) {
    let archive_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            grpc.get_document(GetDocumentRequest {
                profile_name: page
                    .data
                    .source_records
                    .first()
                    .map(|source| source.profile_name.clone())
                    .unwrap_or_default(),
                document_id: document_run_id,
            }),
        )
    });
    let response = match archive_result {
        Ok(response) => response,
        Err(error) => {
            show_export_failed(
                app_state,
                orchestrator,
                format!("Saved, but failed to reload latest document snapshot: {error:#}"),
            );
            return;
        }
    };

    let Some(mut item) = response.document else {
        show_export_failed(
            app_state,
            orchestrator,
            format!(
                "Saved, but the latest document snapshot for run {document_run_id} was not returned."
            ),
        );
        return;
    };

    if item.version_number < expected_version {
        let version_result = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(
                grpc.get_document_version(GetDocumentVersionRequest {
                    profile_name: page
                        .data
                        .source_records
                        .first()
                        .map(|source| source.profile_name.clone())
                        .unwrap_or_default(),
                    document_id: document_run_id,
                    version_number: expected_version,
                }),
            )
        });
        let response = match version_result {
            Ok(response) => response,
            Err(error) => {
                show_export_failed(
                    app_state,
                    orchestrator,
                    format!(
                        "Saved, but failed to reload document version {expected_version}: {error:#}"
                    ),
                );
                return;
            }
        };
        let Some(versioned_item) = response.document else {
            show_export_failed(
                app_state,
                orchestrator,
                format!(
                    "Saved, but document version {expected_version} for run {document_run_id} was not returned."
                ),
            );
            return;
        };
        item = versioned_item;
    }

    let entry = match document_to_archive_entry(item) {
        Ok(entry) => entry,
        Err(error) => {
            show_export_failed(app_state, orchestrator, error.to_string());
            return;
        }
    };
    page.replace_with_archive_entry(entry);
    page.editing = true;
}

fn parse_document_change_kind(
    value: i32,
) -> anyhow::Result<common::proto::kompress::document_data::DocumentDataChangeKind> {
    use common::proto::kompress::document_data::DocumentDataChangeKind;
    let change_kind = DocumentDataChangeKind::try_from(value)?;
    if change_kind == DocumentDataChangeKind::Unspecified {
        anyhow::bail!("Document snapshot change kind is unspecified");
    }
    Ok(change_kind)
}

pub(crate) fn document_to_archive_entry(item: Document) -> anyhow::Result<DocumentArchiveEntry> {
    let change_kind = parse_document_change_kind(item.change_kind)?;
    Ok(DocumentArchiveEntry {
        snapshot_id: item.snapshot_id,
        document_run_id: item.document_id,
        schema_id: Some(item.schema_id),
        source_records: item.source_records,
        template_name: Some(format!("template-version-{}", item.template_version_id)),
        template_kind: Some(PrintTemplateKind::Typst.label().to_string()),
        template_path: None,
        data_json: item.data_json,
        change_kind,
        version_number: item.version_number,
        updated_at: item.updated_at,
    })
}

pub(crate) fn build_document_picker(
    documents: Vec<Document>,
    schema_id: Option<i64>,
    template_name: Option<String>,
) -> anyhow::Result<PickerData> {
    let entries = documents
        .into_iter()
        .map(|document| {
            parse_document_change_kind(document.change_kind)?;
            Ok(document_picker_entry(document))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mut picker = PickerData::with_entries(entries).with_field_weights(client_field_weights());
    picker.title = Some("Documents".to_string());
    picker.query_placeholder = "Search documents".to_string();
    picker.empty_preview = "No documents found.".to_string();
    picker.set_scopes(vec![
        PickerScope::new("schema", "Schema", vec!["schema".to_string()])
            .with_completion_key("schema"),
        PickerScope::new("template", "Template", vec!["template".to_string()])
            .with_completion_key("template"),
        PickerScope::new("kind", "Kind", vec!["kind".to_string()]).with_completion_key("kind"),
        PickerScope::new("source", "Source", vec!["source".to_string()])
            .with_completion_key("source"),
        PickerScope::new("data", "Data", vec!["data".to_string()]).with_completion_key("data"),
        PickerScope::new("id", "ID", vec!["document_id".to_string()])
            .with_completion_key("document_id"),
        PickerScope::new("version", "Version", vec!["version".to_string()])
            .with_completion_key("version"),
    ]);
    if let Some(schema_id) = schema_id {
        picker.set_implicit_scope("schema", &schema_id.to_string());
    } else if let Some(template_name) = template_name.as_deref() {
        picker.set_implicit_scope("template", template_name);
    }
    picker.set_document_mode(DocumentPickerState::new(schema_id, template_name));
    Ok(picker)
}

pub(crate) fn selected_document_id(picker: &PickerData) -> Option<i64> {
    picker.document_mode_ref()?;
    picker
        .selected_entry()?
        .fields
        .iter()
        .find(|field| field.key == "document_id")
        .and_then(|field| field.value.parse::<i64>().ok())
}

fn document_picker_entry(document: Document) -> PickerEntry {
    let template_name = format!("template-version-{}", document.template_version_id);
    let schema = document.schema_id.to_string();
    let source_records = document
        .source_records
        .iter()
        .map(|record| {
            format!(
                "{}/{}:{}",
                record.profile_name, record.table_name, record.record_id
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let data_preview = compact_json_preview(&document.data_json);
    let label = format!(
        "{} #{} v{}",
        template_name, document.document_id, document.version_number
    );
    let preview_lines = vec![
        format!("document {}", document.document_id),
        format!("snapshot {}", document.snapshot_id),
        format!("version  {}", document.version_number),
        format!("schema   {}", schema),
        format!("template {}", template_name),
        "kind     Typst".to_string(),
        format!("updated  {}", document.updated_at),
        String::new(),
        "sources".to_string(),
        if source_records.is_empty() {
            "  (none)".to_string()
        } else {
            format!("  {}", source_records)
        },
        String::new(),
        "data".to_string(),
        format!("  {}", data_preview),
    ];
    PickerEntry::new(label, preview_lines).with_fields(vec![
        PickerField::new("document_id", document.document_id.to_string()),
        PickerField::new("snapshot_id", document.snapshot_id.to_string()),
        PickerField::new("version", document.version_number.to_string()),
        PickerField::new("schema", schema),
        PickerField::new("template", template_name),
        PickerField::new("kind", "Typst"),
        PickerField::new("source", source_records),
        PickerField::new("data", data_preview),
        PickerField::new("updated_at", document.updated_at),
    ])
}

fn compact_json_preview(data_json: &str) -> String {
    let compact = serde_json::from_str::<serde_json::Value>(data_json)
        .map(|value| value.to_string())
        .unwrap_or_else(|_| data_json.split_whitespace().collect::<Vec<_>>().join(" "));
    const MAX_PREVIEW_CHARS: usize = 500;
    if compact.chars().count() <= MAX_PREVIEW_CHARS {
        return compact;
    }
    let mut preview = compact.chars().take(MAX_PREVIEW_CHARS).collect::<String>();
    preview.push_str("...");
    preview
}

fn build_save_document_request(
    page: &PrintState,
    app_state: &AppState,
    data_json: String,
) -> Result<SaveDocumentRequest, String> {
    let (template_name, expected_template_version_id) = selected_document_template(page)?;
    Ok(SaveDocumentRequest {
        profile_name: page
            .context
            .as_ref()
            .ok_or_else(|| "A document profile is required".to_string())?
            .profile_name
            .clone(),
        source_records: source_records(page, app_state),
        template_name: template_name.to_string(),
        data_json,
        expected_template_version_id,
    })
}

fn selected_document_template(page: &PrintState) -> Result<(&str, i64), String> {
    let template = page
        .selected_template()
        .filter(|template| template.kind == PrintTemplateKind::Typst)
        .ok_or_else(|| "Select a Typst template before generating a document".to_string())?;
    let expected_template_version_id = template
        .template_version_id
        .filter(|id| *id > 0)
        .ok_or_else(|| {
            "The selected Typst template does not have an enabled server version".to_string()
        })?;
    Ok((&template.name, expected_template_version_id))
}

fn source_records(page: &PrintState, app_state: &AppState) -> Vec<SourceRecord> {
    let mut seen = HashSet::new();
    let mut records = Vec::new();

    if let Some(context) = &page.context {
        push_source_record(
            &mut records,
            &mut seen,
            app_state,
            &context.profile_name,
            &context.table_name,
            context.row_id,
        );
    }

    for row in page
        .selected_array_rows
        .values()
        .flat_map(|rows| rows.iter())
    {
        push_source_record(
            &mut records,
            &mut seen,
            app_state,
            &row.profile_name,
            &row.table_name,
            row.record_id,
        );
    }

    records
}

fn push_source_record(
    records: &mut Vec<SourceRecord>,
    seen: &mut HashSet<(String, String, i64)>,
    app_state: &AppState,
    profile_name: &str,
    table_name: &str,
    record_id: i64,
) {
    let key = (profile_name.to_string(), table_name.to_string(), record_id);
    if !seen.insert(key) {
        return;
    }

    records.push(SourceRecord {
        profile_name: profile_name.to_string(),
        table_name: table_name.to_string(),
        table_def_id: table_def_id(app_state, profile_name, table_name).unwrap_or_default(),
        record_id,
    });
}

fn table_def_id(app_state: &AppState, profile_name: &str, table_name: &str) -> Option<i64> {
    app_state
        .profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .and_then(|profile| profile.tables.iter().find(|table| table.name == table_name))
        .map(|table| table.id)
}

fn render_preview_output(
    page: &PrintState,
    export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    let Some(template) = page.selected_template() else {
        return Ok((
            "Select a print template to render a preview.".to_string(),
            None,
        ));
    };

    match template.kind {
        PrintTemplateKind::Text => render_text_preview(page, export_json),
        PrintTemplateKind::Typst => Ok((
            "Preview is not available for Typst templates yet.".to_string(),
            None,
        )),
    }
}

pub(crate) fn render_preview_output_from_data(
    data: &PrintPreviewData,
    export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    if data.template_kind.as_deref() == Some(PrintTemplateKind::Text.label()) {
        return render_text_preview_for_path(data.template_path.as_deref(), export_json);
    }
    Ok((
        "Preview is not available for Typst templates yet.".to_string(),
        None,
    ))
}

#[cfg(feature = "text-template")]
fn render_text_preview(
    page: &PrintState,
    export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    let Some(template) = page.selected_template() else {
        return Ok((
            "Select a print template to render a preview.".to_string(),
            None,
        ));
    };
    render_text_preview_for_path(template.template_path.to_str(), export_json)
}

#[cfg(feature = "text-template")]
fn render_text_preview_for_path(
    template_path: Option<&str>,
    export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    let Some(template_path) = template_path else {
        return Ok((
            "Select a print template to render a preview.".to_string(),
            None,
        ));
    };
    let template_path = std::path::Path::new(template_path);
    let template_text = std::fs::read_to_string(template_path).map_err(|error| {
        format!(
            "Failed to read text template {}: {error}",
            template_path.display()
        )
    })?;
    let rendered = crate::text_template::render(&template_text, export_json);
    Ok((rendered, None))
}

#[cfg(feature = "text-template")]
fn write_rendered_text_output(
    page: &PrintState,
    rendered: &str,
    app_state: &AppState,
) -> Result<Option<String>, String> {
    let Some(template) = page.selected_template() else {
        return Ok(None);
    };
    if template.kind != PrintTemplateKind::Text {
        return Ok(None);
    }
    let filename = crate::config::storage::sanitise_generated_filename(&format!(
        "{}.export.txt",
        template
            .template_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("document")
    ));
    let output_path = app_state
        .client_paths
        .resolve_output_path(&app_state.output_dir, None, &filename)
        .map_err(|error| error.to_string())?;
    std::fs::write(&output_path, rendered).map_err(|error| {
        format!(
            "Failed to write rendered text output {}: {error}",
            output_path.display()
        )
    })?;
    Ok(Some(output_path.display().to_string()))
}

#[cfg(not(feature = "text-template"))]
fn render_text_preview(
    _page: &PrintState,
    _export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    Ok(("Text template preview is not enabled.".to_string(), None))
}

#[cfg(not(feature = "text-template"))]
fn render_text_preview_for_path(
    _template_path: Option<&str>,
    _export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    Ok(("Text template preview is not enabled.".to_string(), None))
}

#[cfg(not(feature = "text-template"))]
fn write_rendered_text_output(
    _page: &PrintState,
    _rendered: &str,
    _app_state: &AppState,
) -> Result<Option<String>, String> {
    Ok(None)
}

fn show_export_failed(
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    message: String,
) {
    app_state.interaction.command_message = message.clone();
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
        &crate::tr!("dialog-export-failed-title"),
        &message,
        vec![crate::tr!("common-ok")],
        crate::ui::handlers::context::DialogPurpose::ExportFailed,
    )));
}

#[cfg(all(test, feature = "text-template"))]
mod tests {
    use super::render_text_preview_for_path;

    #[test]
    fn rendering_a_text_preview_does_not_write_an_output_file() {
        let root = std::env::temp_dir().join(format!(
            "kompress_print_preview_{}_{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let template = root.join("invoice.txt");
        std::fs::write(&template, "Invoice preview").unwrap();

        let (rendered, output_path) = render_text_preview_for_path(
            template.to_str(),
            &serde_json::json!({"invoice": "2026-001"}),
        )
        .unwrap();

        assert_eq!(rendered, "Invoice preview");
        assert!(output_path.is_none());
        assert!(!template.with_extension("export.txt").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod request_tests {
    use super::selected_document_template;
    use crate::pages::print::state::{PrintState, PrintTemplate, PrintTemplateKind};
    use std::path::PathBuf;

    #[test]
    fn archive_rejects_invalid_snapshot_change_kinds() {
        use common::proto::kompress::document_data::{Document, DocumentDataChangeKind};
        for invalid in [0, -1, 3, 999] {
            assert!(
                super::build_document_picker(
                    vec![Document {
                        change_kind: invalid,
                        ..Default::default()
                    }],
                    None,
                    None
                )
                .is_err()
            );
            assert!(
                super::document_to_archive_entry(Document {
                    change_kind: invalid,
                    ..Default::default()
                })
                .is_err()
            );
        }
        for kind in [
            DocumentDataChangeKind::Generated,
            DocumentDataChangeKind::UserAdjustment,
        ] {
            let picker = super::build_document_picker(
                vec![Document {
                    change_kind: kind.into(),
                    ..Default::default()
                }],
                None,
                None,
            )
            .unwrap();
            assert_eq!(picker.rows.entries().len(), 1);
            let entry = super::document_to_archive_entry(Document {
                change_kind: kind.into(),
                ..Default::default()
            })
            .unwrap();
            assert_eq!(entry.change_kind, kind);
        }
    }

    #[test]
    fn selected_server_template_retains_its_version_id() {
        let mut page = PrintState::new(None);
        page.templates = vec![PrintTemplate {
            name: "invoice".to_string(),
            template_path: PathBuf::from("invoice.typ"),
            kind: PrintTemplateKind::Typst,
            field_paths: Vec::new(),
            template_version_id: Some(42),
        }];
        page.selected_template_index = Some(0);

        assert_eq!(selected_document_template(&page), Ok(("invoice", 42)));
    }

    #[test]
    fn local_placeholder_version_is_rejected() {
        let mut page = PrintState::new(None);
        page.templates = vec![PrintTemplate {
            name: "invoice".to_string(),
            template_path: PathBuf::from("invoice.typ"),
            kind: PrintTemplateKind::Typst,
            field_paths: Vec::new(),
            template_version_id: None,
        }];
        page.selected_template_index = Some(0);

        assert_eq!(
            selected_document_template(&page),
            Err("The selected Typst template does not have an enabled server version".to_string())
        );
    }
}
