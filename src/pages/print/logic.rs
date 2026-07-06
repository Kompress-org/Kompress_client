use crate::dialog::state::DialogData;
use crate::focus_manager::ClientFocusManager;
use crate::focus_manager::FocusManagerExt;
use crate::pages::print::PrintState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use common::proto::komp_ac::document_data::{
    SaveGeneratedPrintJsonRequest, SourceRecord,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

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

    let text_outputs = match compile_text_outputs(page, &text) {
        Ok(paths) => paths,
        Err(message) => {
            show_export_failed(
                app_state,
                orchestrator,
                message,
            );
            return;
        }
    };

    let mut message = "Generated print JSON saved.".to_string();
    if !text_outputs.is_empty() {
        let outputs = text_outputs
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(" and ");
        message.push_str(&format!(" Text output rendered to {outputs}."));
    }
    app_state.interaction.command_message = message.clone();
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
        &crate::tr!("dialog-export-success-title"),
        &message,
        vec![crate::tr!("common-ok")],
        crate::ui::handlers::context::DialogPurpose::ExportSuccess,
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

#[cfg(feature = "text-template")]
fn compile_text_outputs(page: &PrintState, data_json: &str) -> Result<Vec<PathBuf>, String> {
    let Some(template) = page.selected_template() else {
        return Ok(Vec::new());
    };
    if template.kind != crate::pages::print::state::PrintTemplateKind::Text {
        return Ok(Vec::new());
    }

    let temp_json_path =
        std::env::temp_dir().join(format!("komp_ac_print_{}.json", temp_file_salt()));
    std::fs::write(&temp_json_path, format!("{data_json}\n")).map_err(|error| {
        format!(
            "Failed to create temporary print JSON for text rendering at {}: {error}",
            temp_json_path.display()
        )
    })?;

    let text_path = template.template_path.with_extension("export.txt");
    let compile_result =
        crate::text_template::compile_file(&template.template_path, &temp_json_path, &text_path);
    let _ = std::fs::remove_file(&temp_json_path);
    compile_result?;
    Ok(vec![text_path])
}

#[cfg(feature = "text-template")]
fn temp_file_salt() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("{}_{}", std::process::id(), nanos)
}

#[cfg(not(feature = "text-template"))]
fn compile_text_outputs(_page: &PrintState, _data_json: &str) -> Result<Vec<PathBuf>, String> {
    Ok(Vec::new())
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
