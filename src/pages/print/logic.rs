use crate::dialog::state::DialogData;
use crate::focus_manager::ClientFocusManager;
use crate::focus_manager::FocusManagerExt;
use crate::pages::print::PrintState;
use crate::state::app::state::AppState;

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

    match std::fs::write(&export_path, format!("{text}\n")) {
        Ok(()) => {
            let message = format!("Exported print JSON to {}", export_path.display());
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
                    "Failed to export print JSON to {}: {error}",
                    export_path.display()
                ),
            );
        }
    }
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
