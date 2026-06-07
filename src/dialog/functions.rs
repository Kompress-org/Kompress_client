use crate::dialog::DialogData;
use crate::focus_manager::{FocusIntent, FocusManagerExt};
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::ui::handlers::context::DialogPurpose;

pub fn show_dialog(
    orchestrator: &mut InputOrchestrator<'_>,
    title: &str,
    message: &str,
    buttons: Vec<String>,
    purpose: DialogPurpose,
) {
    orchestrator.apply_focus_intent(FocusIntent::ShowDialog(DialogData::new(
        title, message, buttons, purpose,
    )));
}

pub fn show_loading_dialog(
    orchestrator: &mut InputOrchestrator<'_>,
    title: &str,
    message: &str,
) {
    orchestrator.apply_focus_intent(FocusIntent::ShowDialog(DialogData::loading(
        title, message,
    )));
}

pub fn update_dialog(
    orchestrator: &mut InputOrchestrator<'_>,
    message: &str,
    buttons: Vec<String>,
    purpose: DialogPurpose,
) {
    let mut data = orchestrator
        .focus()
        .get_dialog_data()
        .unwrap_or_else(|| DialogData::new("", "", Vec::<String>::new(), purpose));
    data.message = message.to_string();
    data.buttons = buttons;
    data.purpose = Some(purpose);
    data.is_loading = false;
    orchestrator.apply_focus_intent(FocusIntent::UpdateDialog(data));
}

pub fn hide_dialog(orchestrator: &mut InputOrchestrator<'_>) {
    orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
}
