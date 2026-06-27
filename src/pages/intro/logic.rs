use crate::config::binds::Config;
use crate::executor::action::AppAction;
use crate::focus_manager::ClientFocusManager;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

pub fn handle_continue_selected_profile(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    config: &Config,
    orchestrator: &mut ClientFocusManager,
) -> AppAction {
    let Some(profile_name) = state.selected_profile.clone() else {
        return AppAction::ShowDialog {
            title: crate::tr!("dialog-no-profile-selected-title"),
            message: crate::tr!("dialog-no-profile-selected-message"),
            buttons: vec![crate::tr!("common-ok")],
            purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
        };
    };

    let Some(profile) = state
        .profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        return AppAction::ShowDialog {
            title: crate::tr!("dialog-profile-missing-title"),
            message: crate::tr!("dialog-profile-missing-message", "profile" => profile_name.clone()),
            buttons: vec![crate::tr!("common-ok")],
            purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
        };
    };

    let Some(table) = profile.tables.first() else {
        return AppAction::ShowDialog {
            title: crate::tr!("dialog-no-table-title"),
            message: crate::tr!("dialog-no-table-message", "profile" => profile_name.clone()),
            buttons: vec![crate::tr!("common-ok")],
            purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
        };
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
        Ok(()) => AppAction::Navigate(crate::buffer::AppView::Form(format!(
            "{}/{}",
            profile_name, table_name
        ))),
        Err(e) => {
            tracing::error!(
                "Failed to load selected profile form {}.{}: {}",
                profile_name,
                table_name,
                e
            );
            AppAction::ShowDialog {
                title: crate::tr!("dialog-continue-failed-title"),
                message: crate::tr!(
                    "dialog-continue-failed-message",
                    "profile" => profile_name.clone(),
                    "table" => table_name.clone(),
                    "error" => format!("{}", e)
                ),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
            }
        }
    }
}
