use crate::dialog::DialogData;
use crate::focus_manager::{ClientFocusManager, FocusIntent, FocusManagerExt};
use crate::ui::handlers::context::DialogPurpose;

pub fn show_dialog(
    orchestrator: &mut ClientFocusManager,
    title: &str,
    message: &str,
    buttons: Vec<String>,
    purpose: DialogPurpose,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
        title, message, buttons, purpose,
    )));
}

pub fn show_loading_dialog(orchestrator: &mut ClientFocusManager, title: &str, message: &str) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(title, message));
}

pub fn update_dialog(
    orchestrator: &mut ClientFocusManager,
    message: &str,
    buttons: Vec<String>,
    purpose: DialogPurpose,
) {
    let mut data = orchestrator
        
        .get_dialog_data()
        .unwrap_or_else(|| DialogData::new("", "", Vec::<String>::new(), purpose));
    data.message = message.to_string();
    data.buttons = buttons;
    data.purpose = Some(purpose);
    data.is_loading = false;
    orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(data));
}

pub fn hide_dialog(orchestrator: &mut ClientFocusManager) {
    orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
}
