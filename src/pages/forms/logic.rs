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
use anyhow::{Context, Result, anyhow};
use common::domain::{InvalidValue, RecordId, RecordRevision};
use common::proto::kompress::table_structure::TableStructureResponse;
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
        if let Some(resolved) = form_state.resolved_links.get(&form_state.fields[pending.field_index].data_key)
            .filter(|link| link.id == pending.id)
        {
            if let Some(effective) = &resolved.effective {
                let display = effective.row_display_values.clone();
                let data = effective.data.clone();
                form_state.apply_link_hydration(pending.field_index, &display, pending.id);
                form_state.apply_link_projection_hydration(pending.field_index, pending.id, &data);
            }
            continue;
        }
        let response = grpc_client.get_table_data(profile_name.clone(), pending.table_name.clone(), pending.id).await;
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

include!("logic/persistence.rs");
include!("logic/interaction.rs");
include!("logic/delete.rs");
#[cfg(test)]
mod tests {
    use super::{
        still_reviewed, version_request, handle_form_action, handle_form_content_changed, step_entry,
    };
    use crate::executor::action::AppAction;
    use crate::executor::handler::tests::PageOutcomeExt as _;
    use crate::interaction::action::{KeybindAction, ResolvedAction};
    use crate::pages::forms::scripts::{
        FormScriptDependency, FormScriptDependencyKind, FormTableScript,
    };
    use crate::pages::forms::{FieldDefinition, FormFilter, FormState};
    use crate::state::app::state::AppState;
    use common::domain::RecordRevision;
    use std::collections::HashMap;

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
                    field_type: common::field_type::FieldType::Text,
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                }],
            )
        }
    }

    #[test]
    fn save_review_lists_changes_and_blocked_columns_in_order() {
        use common::proto::kompress::common::{CellValue, Money, cell_value::Kind};
        use common::proto::kompress::tables_data::{
            DuplicateValueChange, OwnerMove, OwnerMovePreview, owner_move_preview::RecordChange,
        };
        let money = |amount: &str| Some(CellValue {
            kind: Some(Kind::Money(Money { amount: amount.into(), currency: "EUR".into() })),
        });
        let preview = OwnerMovePreview {
            owner: Some(OwnerMove { table_name: "orders".into(), old_id: 7, new_id: 12 }),
            changes: vec![DuplicateValueChange {
                column: "price".into(), before: money("10.5"), after: money("14.123"),
                ..Default::default()
            }],
            records: vec![RecordChange {
                table_name: "accounts".into(),
                id: 8,
                changes: vec![DuplicateValueChange {
                    column: "balance".into(), before: money("1"), after: money("-2.623"),
                    ..Default::default()
                }],
                blocked_columns: vec!["balance".into()],
            }],
            refreshed_sources: vec![common::proto::kompress::tables_data::RefreshedSource {
                column: "price".into(), source_id: 13, before_revision: 6, after_revision: 9,
                ..Default::default()
            }],
            hidden_records: 2,
            ..Default::default()
        };
        assert_eq!(super::save_review_message(&preview), [
            "Owner orders: #7 → #12",
            "This record",
            "price: 10.50 EUR → 14.123 EUR",
            "Source price #13: Revision 6 → Revision 9",
            "accounts #8",
            "balance: 1.00 EUR → -2.623 EUR",
            "Columns with a negative balance: balance",
            "Additional records you cannot view: 2",
        ].join("\n"));
    }

    #[test]
    fn save_review_is_forgotten_after_an_edit() {
        use common::proto::kompress::tables_data::{PutTableDataConfirmedRequest, PutTableDataRequest};
        let mut form = form_state(1, 1);
        form.id = 1;
        form.record_revision = RecordRevision::try_from(7).ok();
        form.set_field_value_with_mode(0, "reviewed".into(), true);
        let mut review = super::SaveReview {
            edit_version: form.edit_version,
            request: PutTableDataConfirmedRequest {
                update: Some(PutTableDataRequest { id: form.id, expected_revision: 7, ..Default::default() }),
                ..Default::default()
            },
            preview: Default::default(),
        };
        assert!(!review.clone().confirm(&mut form));
        review.preview.preview_token = "token".into();
        assert!(review.clone().confirm(&mut form));
        let confirmed = form.confirmed_review.as_ref().unwrap();
        assert_eq!(confirmed.owner_move.as_ref().unwrap().preview_token, "token");
        form.set_field_value_with_mode(0, "edited".into(), true);
        assert!(!review.confirm(&mut form));
        assert!(form.confirmed_review.is_none());
        assert!(form.has_unsaved_changes);
    }

    #[test]
    fn stale_details_show_equal_text_when_the_server_changed_override_mode() {
        use common::proto::kompress::tables_data::{GetTableDataResponse, OverrideSource, ValueOverride};
        let mut form = form_state(1, 1);
        form.values[0] = "same".into();
        form.sync_baseline();
        let latest = GetTableDataResponse {
            data: HashMap::from([("name".into(), "same".into())]),
            value_overrides: vec![ValueOverride {
                column: "name".into(),
                source: OverrideSource::Script as i32,
                ..Default::default()
            }],
            ..Default::default()
        };
        let details = super::with_latest_row_details(anyhow::anyhow!("stale"), &form, &latest).to_string();
        assert!(details.contains("Name"));
        assert!(details.contains(crate::tr!("forms-stale-automatic").as_str()));
        assert!(details.contains(crate::tr!("forms-stale-manual").as_str()));
        assert!(!form.has_unsaved_changes);
        assert!(form.baseline_manual.is_empty());
    }

    #[test]
    fn explicit_version_only_accepts_the_reviewed_clean_record() {
        let mut form = form_state(1, 1);
        assert!(version_request(&form, None).is_none());
        form.id = 42;
        form.record_revision = RecordRevision::try_from(7).ok();
        assert!(version_request(&form, None).is_none());
        form.version_review_token = "live-10".into();
        let request = version_request(&form, Some("Order confirmed")).unwrap();
        assert_eq!(request.name, "Order confirmed");
        assert_eq!((request.id, request.expected_revision), (42, 7));
        assert!(uuid::Uuid::parse_str(&request.operation_id).is_ok());
        let next = version_request(&form, None).unwrap();
        assert_ne!(request.operation_id, next.operation_id);
        assert!(!next.name.is_empty());
        assert!(still_reviewed(&form, &request));
        form.record_revision = RecordRevision::try_from(8).ok();
        assert!(!still_reviewed(&form, &request));
        form.record_revision = RecordRevision::try_from(request.expected_revision).ok();
        form.id += 1;
        assert!(!still_reviewed(&form, &request));
        form.id = request.id;
        form.has_unsaved_changes = true;
        assert!(!still_reviewed(&form, &request));
        assert!(version_request(&form, None).is_none());
    }

    #[test]
    fn a_loaded_record_keeps_its_exact_revision_and_a_missing_one_is_never_sent() {
        let mut form = form_state(1, 1);
        for (loaded, revision) in [("9007199254740993", Some(9_007_199_254_740_993)), ("0", None), ("", None)] {
            form.update_from_response(crate::pages::forms::LoadedFormRecord::from_position_response(HashMap::from([
                ("id".to_string(), "42".to_string()), ("row_revision".to_string(), loaded.to_string()),
            ]), 1)).unwrap();
            form.version_review_token = "live".into();
            assert_eq!(form.record_revision.map(RecordRevision::get), revision);
            assert_eq!(version_request(&form, None).map(|request| request.expected_revision), revision);
        }
    }

    #[test]
    fn a_changed_lookup_invalidates_confirmation_but_a_lost_reply_keeps_the_operation_id() {
        let mut form = form_state(1, 1);
        form.id = 42;
        form.record_revision = RecordRevision::try_from(7).ok();
        form.version_review_token = "live-15".into();
        let request = version_request(&form, Some("Approved")).unwrap();
        assert_eq!(request.version_review_token, "live-15");
        form.pending_version = Some(request.clone());
        assert_eq!(version_request(&form, Some("Approved")).unwrap(), request);
        form.version_review_token = "live-20".into();
        assert!(!still_reviewed(&form, &request));
        let reviewed = version_request(&form, Some("Approved")).unwrap();
        assert_eq!(request.expected_revision, reviewed.expected_revision);
        assert_ne!(request.operation_id, reviewed.operation_id);
    }

    #[test]
    fn global_version_uses_the_reviewed_workspace_profile() {
        let mut form = form_state(1, 1);
        form.id = 42;
        form.record_revision = RecordRevision::try_from(7).ok();
        form.version_review_token = "sales".into();
        form.table_name = "einvoices".into();
        form.is_global = true;
        form.owner_profile = "global".into();
        form.profile_name = "sales".into();
        let request = version_request(&form, Some("Issued")).unwrap();
        assert_eq!(request.profile_name, "sales");
        assert!(still_reviewed(&form, &request));
        form.profile_name = "warehouse".into();
        assert!(!still_reviewed(&form, &request));
        form.is_search = true;
        assert!(version_request(&form, None).is_none());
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
            linked: Vec::new(),
            children: Vec::new(),
            child_reference_profile: None,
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
                    field_type: common::field_type::FieldType::Text,
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
                FieldDefinition {
                    original_display_name: "Output".to_string(),
                    display_name: "Output".to_string(),
                    data_key: "output".to_string(),
                    field_type: common::field_type::FieldType::Text,
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
            ],
        );
        form_state.set_table_scripts(vec![FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "output".to_string(),
            target_column_type: common::field_type::FieldType::Text,
            script: r#"(steel_get_column "table" "input")"#.to_string(),
            description: String::new(),
            display_equation: String::new(),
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
