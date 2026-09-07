use crate::config::binds::Config;
use crate::dialog::state::DialogData;
use crate::executor::action::AppAction;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::default_view_for_role;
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
    let scope = state.browsing_scope();
    let catalog_profile =
        scope.catalog_profile_name(&state.profile_tree.shared_profile_name);
    let catalog = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current()
            .block_on(grpc.get_table_catalog(catalog_profile))
            .and_then(crate::table_scope::validate_catalog)
    });
    let catalog = match catalog {
        Ok(catalog) => catalog,
        Err(error) => {
            tracing::error!("Failed to load table catalog: {:#}", error);
            return show_failure(
                orchestrator,
                crate::tr!("dialog-continue-failed-title"),
                format!("{:#}", error),
            );
        }
    };

    state.set_table_catalog(scope.clone(), catalog.tables);
    let Some(table) = state
        .table_catalog
        .as_ref()
        .and_then(|catalog| catalog.tables.first())
    else {
        return Some(AppAction::Navigate(default_view_for_role(
            state.auth_state.role.as_ref(),
        )));
    };
    let table_name = table.name.clone();
    let load_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            crate::pages::forms::loader::ensure_form_loaded_and_count(
                grpc,
                state,
                config,
                orchestrator,
                scope.profile_name(),
                &table_name,
            ),
        )
    });

    match load_result {
        Ok(()) => Some(AppAction::Navigate(crate::buffer::AppView::Form(
            scope.form_path(&table_name),
        ))),
        Err(e) => {
            tracing::error!(
                "Failed to load selected profile form {}.{}: {:#}",
                scope,
                table_name,
                e
            );
            show_failure(
                orchestrator,
                crate::tr!("dialog-continue-failed-title"),
                crate::tr!(
                    "dialog-continue-failed-message",
                    "profile" => scope.to_string(),
                    "table" => table_name.clone(),
                    "error" => format!("{:#}", e)
                ),
            )
        }
    }
}
