use crate::dialog::state::DialogData;
use crate::focus_manager::ClientFocusManager;
use crate::focus_manager::FocusManagerExt;
use crate::pages::print::PrintState;
use crate::state::app::state::AppState;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use time::OffsetDateTime;

pub fn handle_export_json_action(
    page: &PrintState,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) {
    let export_path = match page.export_path() {
        Ok(path) => path,
        Err(message) => {
            show_export_failed(app_state, orchestrator, message);
            return;
        }
    };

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

    let snapshot_path = dated_salted_export_path(&export_path);
    let write_result = std::fs::write(&export_path, format!("{text}\n"))
        .and_then(|_| std::fs::write(&snapshot_path, format!("{text}\n")));

    match write_result {
        Ok(()) => {
            let text_outputs = match compile_text_outputs(page, &export_path, &snapshot_path) {
                Ok(paths) => paths,
                Err(message) => {
                    show_export_failed(app_state, orchestrator, message);
                    return;
                }
            };
            let mut message = format!(
                "Exported print JSON to {} and {}",
                export_path.display(),
                snapshot_path.display()
            );
            if !text_outputs.is_empty() {
                let outputs = text_outputs
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(" and ");
                message.push_str(&format!("; rendered text to {outputs}"));
            }
            app_state.interaction.command_message = message.clone();
            orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                DialogData::new(
                    &crate::tr!("dialog-export-success-title"),
                    &message,
                    vec![crate::tr!("common-ok")],
                    crate::ui::handlers::context::DialogPurpose::ExportSuccess,
                ),
            ));
        }
        Err(error) => {
            show_export_failed(
                app_state,
                orchestrator,
                format!(
                    "Failed to export print JSON to {} and {}: {error}",
                    export_path.display(),
                    snapshot_path.display()
                ),
            );
        }
    }
}

fn dated_salted_export_path(export_path: &Path) -> PathBuf {
    let now = OffsetDateTime::now_utc();
    let date = now.date();
    let salt = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| format!("{:x}", duration.as_nanos()))
        .unwrap_or_else(|_| "0".to_string());
    let salt = salt
        .chars()
        .rev()
        .take(8)
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();
    let stem = export_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("export");

    let extension = export_path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("export");

    export_path.with_file_name(format!(
        "{stem}_{:04}{:02}{:02}_{salt}.{extension}",
        date.year(),
        u8::from(date.month()),
        date.day()
    ))
}

#[cfg(feature = "text-template")]
fn compile_text_outputs(
    page: &PrintState,
    export_path: &Path,
    snapshot_path: &Path,
) -> Result<Vec<PathBuf>, String> {
    let Some(template) = page.selected_template() else {
        return Ok(Vec::new());
    };
    if template.kind != crate::pages::print::state::PrintTemplateKind::Text {
        return Ok(Vec::new());
    }

    let export_text_path = export_path.with_extension("txt");
    let snapshot_text_path = snapshot_path.with_extension("txt");
    crate::text_template::compile_file(&template.template_path, export_path, &export_text_path)?;
    crate::text_template::compile_file(&template.template_path, snapshot_path, &snapshot_text_path)?;
    Ok(vec![export_text_path, snapshot_text_path])
}

#[cfg(not(feature = "text-template"))]
fn compile_text_outputs(
    _page: &PrintState,
    _export_path: &Path,
    _snapshot_path: &Path,
) -> Result<Vec<PathBuf>, String> {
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
