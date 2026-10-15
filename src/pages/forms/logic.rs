// src/pages/forms/logic.rs
use crate::editor_instance::EditorInstanceId;
use crate::executor::action::AppAction;
use crate::executor::handler::PageOutcome;
use crate::interaction::action::{KeybindAction, KeybindActionBuffer, ResolvedAction};
use crate::pages::forms::FormState;
use crate::pages::forms::runtime;
use crate::pages::forms::scripts;
use crate::pages::forms::scripts::ScriptDependencyCache;
#[cfg(feature = "validation")]
use crate::pages::forms::validation::validate_form_before_save;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::utils::data_converter;
use anyhow::{Context, Result, anyhow};
use common::proto::komp_ac::table_structure::TableStructureResponse;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::HashMap;
use std::sync::Arc;
use tui_pages::canvas::CanvasAction;

/// Names the rows a freshly loaded record links to.
///
/// A loaded record carries foreign keys and nothing else, so each link field is
/// resolved against its target table. A lookup that fails leaves that field
/// showing the bare id rather than failing the load — the record itself is
/// still correct, only its labelling is incomplete.
pub async fn hydrate_link_display(grpc_client: &mut GrpcClient, form_state: &mut FormState) {
    form_state.clear_accounting_period_details();
    if let Some(period_id) = form_state.pending_accounting_period_id() {
        match grpc_client.get_accounting_period(period_id).await {
            Ok(period) => {
                if let Err(error) = form_state.set_accounting_period_details(period) {
                    tracing::debug!("Could not display accounting period {period_id}: {error}");
                }
            }
            Err(error) => tracing::debug!("Could not load accounting period {period_id}: {error}"),
        }
    }
    let profile_name = form_state.profile_name.clone();
    for pending in form_state.pending_link_hydrations() {
        let response = grpc_client
            .get_table_data_version(
                profile_name.clone(),
                pending.table_name.clone(),
                pending.id,
                pending.version,
            )
            .await;
        let Ok(response) = response else {
            tracing::debug!(
                "Could not resolve link {}.{} id {} for display",
                profile_name,
                pending.table_name,
                pending.id
            );
            continue;
        };
        form_state.apply_link_hydration(
            pending.field_index,
            &response.row_display_values,
            pending.id,
        );
        form_state.apply_link_projection_hydration(pending.field_index, pending.id, &response.data);
    }
}

/// Loads projected values that do not belong to the current links yet, so a save
/// calculates scripts from the values the server will store. Failed loads are tried
/// again; one that fails here is left to the server, which rejects a wrong total.
pub async fn load_link_projections(grpc_client: &mut GrpcClient, form_state: &mut FormState) {
    let _ = form_state.begin_link_projection_loads();
    form_state.retry_failed_link_projections();
    let profile_name = form_state.profile_name.clone();
    for pending in form_state.loading_link_projections() {
        let response = grpc_client
            .get_table_data_version(profile_name.clone(), pending.table_name, pending.id, 0)
            .await;
        if let Err(error) = &response {
            tracing::debug!("Could not load linked values for id {}: {error}", pending.id);
        }
        form_state.finish_link_projection_load(
            pending.field_index,
            pending.id,
            response.ok().as_ref().map(|response| &response.data),
        );
    }
}

include!("logic/persistence.rs");
include!("logic/interaction.rs");
include!("logic/delete.rs");
#[cfg(test)]
mod tests {
    use super::{
        archive_confirmation_message, handle_form_action, handle_form_content_changed, step_entry,
    };
    use crate::executor::action::AppAction;
    use crate::executor::handler::tests::PageOutcomeExt as _;
    use crate::interaction::action::{KeybindAction, ResolvedAction};
    use crate::pages::forms::scripts::{
        FormScriptDependency, FormScriptDependencyKind, FormTableScript,
    };
    use crate::pages::forms::{FieldDefinition, FormFilter, FormState};
    use crate::state::app::state::AppState;
    use std::collections::HashMap;

    #[test]
    fn recognizes_computed_value_mismatch_status_through_error_context() {
        let mut status = tonic::Status::failed_precondition("computed value changed");
        status.metadata_mut().insert(
            common::grpc_error::ERROR_REASON_METADATA_KEY,
            tonic::metadata::MetadataValue::from_static(
                common::grpc_error::COMPUTED_VALUE_MISMATCH_REASON,
            ),
        );
        let error = anyhow::Error::new(status).context("save request failed");

        assert!(super::is_computed_value_mismatch(&error));
        assert!(!super::is_computed_value_mismatch(&anyhow::anyhow!(
            "ordinary save failure"
        )));
    }

    #[test]
    fn reads_structured_missing_account_details() {
        let mut status = tonic::Status::not_found("account was not found");
        status.metadata_mut().insert(
            common::grpc_error::ERROR_REASON_METADATA_KEY,
            tonic::metadata::MetadataValue::from_static(
                common::grpc_error::ACCOUNT_NOT_FOUND_REASON,
            ),
        );
        status.metadata_mut().insert_bin(
            common::grpc_error::ACCOUNT_PATH_METADATA_KEY,
            tonic::metadata::MetadataValue::from_bytes(b"133/50/01"),
        );
        status.metadata_mut().insert_bin(
            common::grpc_error::ACCOUNT_PREFIX_METADATA_KEY,
            tonic::metadata::MetadataValue::from_bytes(b"133/50"),
        );
        status.metadata_mut().insert_bin(
            common::grpc_error::ACCOUNT_FIELD_METADATA_KEY,
            tonic::metadata::MetadataValue::from_bytes(b"ucet"),
        );
        status.metadata_mut().insert(
            common::grpc_error::ACCOUNT_CURRENCY_METADATA_KEY,
            "EUR".parse().unwrap(),
        );
        let error = anyhow::Error::new(status).context("save request failed");

        assert_eq!(
            super::missing_account_details(&error),
            Some(super::MissingAccountDetails {
                account: "133/50/01".to_string(),
                existing_prefix: "133/50".to_string(),
                currency: "EUR".to_string(),
                field: "ucet".to_string(),
            })
        );
    }

    fn app_state() -> AppState {
        AppState::new(
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
        )
        .expect("test AppState should initialize")
    }

    fn form_state(total_count: u64, current_position: u64) -> FormState {
        FormState {
            current_position,
            total_count,
            ..FormState::new(
                "profile".to_string(),
                "table".to_string(),
                vec![FieldDefinition {
                    original_display_name: "Name".to_string(),
                    display_name: "Name".to_string(),
                    data_key: "name".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                }],
            )
        }
    }

    #[test]
    fn archive_confirmation_describes_the_saved_row_not_unsaved_edits() {
        let mut form = form_state(1, 1);
        form.id = 42;
        form.baseline_values[0] = "ACME Ltd".to_string();
        form.values[0] = "Unsaved rename".to_string();
        form.has_unsaved_changes = true;

        let message = archive_confirmation_message(&form);

        assert!(message.contains("Table: table"));
        assert!(message.contains("Row: 42"));
        assert!(message.contains("Name: ACME Ltd"));
        assert!(!message.contains("Unsaved rename"));
        assert!(message.contains("Unsaved edits are not included"));
    }

    #[test]
    fn previous_entry_keybind_changes_form_position() {
        let state = app_state();
        let result = handle_form_action(
            &ResolvedAction::Keybind(KeybindAction::PreviousEntry),
            "profile/table",
            &state,
        );

        assert!(matches!(
            result.app_action(),
            Some(AppAction::FormChangePosition { delta: -1, .. })
        ));
    }

    #[test]
    fn next_entry_advances_to_new_entry_slot() {
        let mut form_state = form_state(3, 3);
        let mut ideal_cursor_column = 4;

        step_entry(&mut form_state, 1, &mut ideal_cursor_column);

        assert_eq!(form_state.current_position, 4);
        assert_eq!(ideal_cursor_column, 0);
    }

    #[test]
    fn next_from_filtered_new_entry_wraps_to_first_match() {
        let mut form_state = form_state(3, 4);
        form_state.active_filter = Some(FormFilter {
            free_query: "customer".to_string(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::new(),
        });
        let mut ideal_cursor_column = 4;

        step_entry(&mut form_state, 1, &mut ideal_cursor_column);

        assert_eq!(form_state.current_position, 1);
        assert_eq!(ideal_cursor_column, 0);
    }

    #[test]
    fn form_content_change_schedules_debounced_recompute() {
        let mut state = app_state();
        let mut form_state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "Input".to_string(),
                    display_name: "Input".to_string(),
                    data_key: "input".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
                FieldDefinition {
                    original_display_name: "Output".to_string(),
                    display_name: "Output".to_string(),
                    data_key: "output".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
            ],
        );
        form_state.set_table_scripts(vec![FormTableScript {
            id: 1,
            target_column: "output".to_string(),
            target_column_type: "text".to_string(),
            script: r#"(steel_get_column "table" "input")"#.to_string(),
            description: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "table".to_string(),
                link_column: "table".to_string(),
                name_in_script: "table".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "input".to_string(),
                },
            }],
            client_evaluable: true,
        }]);
        state.replace_form_editor("profile/table", form_state);

        handle_form_content_changed(&mut state, "profile/table", 0);

        assert!(state.forms_runtime.has_pending_work());
    }
}
