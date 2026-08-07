use crate::config::binds::Config;
use crate::dialog::state::DialogData;
use crate::executor::action::AppAction;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::ui::handlers::context::DialogPurpose;

/// Raise a failure dialog on the spot, the way the login page does.
///
/// Returning `AppAction::ShowDialog` instead would hand the dialog to the effect
/// pump and leave this frame showing nothing, so a Continue that cannot proceed
/// looks like a dead button. The orchestrator is already borrowed here — use it.
fn show_failure(
    orchestrator: &mut ClientFocusManager,
    title: String,
    message: String,
) -> Option<AppAction> {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData {
        title,
        message,
        buttons: vec![crate::tr!("common-ok")],
        purpose: Some(DialogPurpose::ContinueFailed),
        is_loading: false,
    }));
    None
}

/// `Some(Navigate)` only when the form page is actually reachable. Every other
/// outcome has already put a dialog on screen saying why, so the caller has
/// nothing left to dispatch.
pub fn handle_continue_selected_profile(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    config: &Config,
    orchestrator: &mut ClientFocusManager,
) -> Option<AppAction> {
    let Some(profile_name) = state.selected_profile.clone() else {
        return show_failure(
            orchestrator,
            crate::tr!("dialog-no-profile-selected-title"),
            crate::tr!("dialog-no-profile-selected-message"),
        );
    };

    let Some(profile) = state
        .profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        return show_failure(
            orchestrator,
            crate::tr!("dialog-profile-missing-title"),
            crate::tr!("dialog-profile-missing-message", "profile" => profile_name.clone()),
        );
    };

    let Some(table) = profile.tables.first() else {
        return show_failure(
            orchestrator,
            crate::tr!("dialog-no-table-title"),
            crate::tr!("dialog-no-table-message", "profile" => profile_name.clone()),
        );
    };

    let table_name = table.name.clone();
    let load_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            crate::pages::forms::loader::ensure_form_loaded_and_count(
                grpc,
                state,
                config,
                orchestrator,
                &profile_name,
                &table_name,
            ),
        )
    });

    match load_result {
        Ok(()) => Some(AppAction::Navigate(crate::buffer::AppView::Form(format!(
            "{}/{}",
            profile_name, table_name
        )))),
        Err(e) => {
            tracing::error!(
                "Failed to load selected profile form {}.{}: {}",
                profile_name,
                table_name,
                e
            );
            show_failure(
                orchestrator,
                crate::tr!("dialog-continue-failed-title"),
                crate::tr!(
                    "dialog-continue-failed-message",
                    "profile" => profile_name.clone(),
                    "table" => table_name.clone(),
                    "error" => format!("{}", e)
                ),
            )
        }
    }
}
