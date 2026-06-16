use crate::config::binds::Config;
use crate::executor::action::AppAction;
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

pub fn handle_continue_selected_profile(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    config: &Config,
    orchestrator: &mut InputOrchestrator<'_>,
) -> AppAction {
    let Some(profile_name) = state.selected_profile.clone() else {
        return AppAction::ShowDialog {
            title: "No Profile Selected".to_string(),
            message: "Select a profile first from the non-admin page.".to_string(),
            buttons: vec!["OK".to_string()],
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
            title: "Profile Missing".to_string(),
            message: format!("Profile '{}' is no longer available.", profile_name),
            buttons: vec!["OK".to_string()],
            purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
        };
    };

    let Some(table) = profile.tables.first() else {
        return AppAction::ShowDialog {
            title: "No Table Available".to_string(),
            message: format!("Profile '{}' has no tables to open.", profile_name),
            buttons: vec!["OK".to_string()],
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
                title: "Continue Failed".to_string(),
                message: format!("Could not load {}.{}: {}", profile_name, table_name, e),
                buttons: vec!["OK".to_string()],
                purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
            }
        }
    }
}
