use crate::dialog::state::DialogData;
use crate::focus_manager::ClientFocusManager;
use crate::focus_manager::FocusManagerExt;
use crate::pages::print::state::{PrintState, PrintTemplateKind};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::buffer::PrintPreviewData;
use common::proto::komp_ac::document_data::{
    SaveGeneratedPrintJsonRequest, SourceRecord,
};
use std::collections::HashSet;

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

    let request = build_save_generated_print_json_request(page, app_state, text.clone());
    let save_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(grpc.save_generated_print_json(request))
    });
    let _response = match save_result {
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

    let (rendered_output, output_path) = match render_preview_output(page, &export_json) {
        Ok(output) => output,
        Err(message) => {
            show_export_failed(app_state, orchestrator, message);
            return;
        }
    };

    app_state.pending_print_preview = Some(PrintPreviewData {
        context: page.context.clone(),
        data_json: text,
        rendered_output,
        output_path,
    });
    let message = "Generated print JSON saved.".to_string();
    app_state.interaction.command_message = message.clone();
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
        &crate::tr!("dialog-export-success-title"),
        &message,
        vec![crate::tr!("common-close"), crate::tr!("common-preview")],
        crate::ui::handlers::context::DialogPurpose::PrintExportSuccess,
    )));
}

fn build_save_generated_print_json_request(
    page: &PrintState,
    app_state: &AppState,
    data_json: String,
) -> SaveGeneratedPrintJsonRequest {
    let template = page.selected_template();
    SaveGeneratedPrintJsonRequest {
        schema_id: None,
        source_records: source_records(page, app_state),
        template_name: template.map(|template| template.name.clone()),
        template_kind: template.map(|template| template.kind.label().to_string()),
        template_path: template.map(|template| template.template_path.display().to_string()),
        data_json,
    }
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
        return Ok(("Select a print template to render a preview.".to_string(), None));
    };

    match template.kind {
        PrintTemplateKind::Text => render_text_preview(page, export_json),
        PrintTemplateKind::Typst => Ok((
            "Preview is not available for Typst templates yet.".to_string(),
            None,
        )),
    }
}

#[cfg(feature = "text-template")]
fn render_text_preview(
    page: &PrintState,
    export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    let Some(template) = page.selected_template() else {
        return Ok(("Select a print template to render a preview.".to_string(), None));
    };
    let template_text = std::fs::read_to_string(&template.template_path).map_err(|error| {
        format!(
            "Failed to read text template {}: {error}",
            template.template_path.display()
        )
    })?;
    let rendered = crate::text_template::render(&template_text, export_json);
    let output_path = template.template_path.with_extension("export.txt");
    std::fs::write(&output_path, &rendered).map_err(|error| {
        format!(
            "Failed to write rendered text output {}: {error}",
            output_path.display()
        )
    })?;
    Ok((rendered, Some(output_path.display().to_string())))
}

#[cfg(not(feature = "text-template"))]
fn render_text_preview(
    _page: &PrintState,
    _export_json: &serde_json::Value,
) -> Result<(String, Option<String>), String> {
    Ok(("Text template preview is not enabled.".to_string(), None))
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
