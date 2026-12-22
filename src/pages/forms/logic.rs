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
    crate::pages::forms::conversion_info::hydrate_proofs(grpc_client, form_state).await;
    crate::pages::forms::conversion_info::hydrate_changed_rates(grpc_client, form_state).await;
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

pub(super) fn linked_write_modes(form_state: &FormState) -> Result<kompress_app::scripts::ValueWrites> {
    Ok(kompress_app::scripts::ValueWrites {
        submitted: form_state.override_writes().map_err(anyhow::Error::msg)?,
        stored_manual: form_state.baseline_manual.clone(),
    })
}

/// Puts the copied values the server will store into the form before a save, by
/// the server's rule, so scripts calculate from them.
pub async fn load_link_projections(
    grpc_client: &mut GrpcClient,
    form_state: &mut FormState,
) -> Result<()> {
    // Script-generated links must settle before their projections can be loaded.
    if scripts::has_calculated_link(form_state)
        || form_state.linked_value_sources.is_empty()
        || (form_state.table_scripts.is_empty()
            && !form_state.linked_value_sources.iter().flat_map(|source| &source.columns).any(|column| column.overridable))
    {
        return Ok(());
    }
    let row_data = form_state.script_row_data().map_err(anyhow::Error::msg)?;
    let overrides = linked_write_modes(form_state)?;
    let values = kompress_app::scripts::saved_linked_values(
        grpc_client,
        &form_state.profile_name,
        &form_state.linked_value_sources,
        &form_state.stored_row_data,
        &row_data,
        &form_state.accepted_company_links(),
        &overrides,
    )
    .await?;
    form_state.apply_saved_linked_values(values);
    Ok(())
}

include!("logic/persistence.rs");
include!("logic/interaction.rs");
include!("logic/delete.rs");
#[cfg(test)]
mod tests {
    use super::{
        save_version_confirmation_message, handle_form_action, handle_form_content_changed, step_entry,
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
    fn long_reviews_keep_cancel_and_only_offer_save_on_the_last_authorized_page() {
        use super::{RecordReview, ReviewAction};
        let mut review = RecordReview {
            id: 1, revision: 1, edit_version: 2, review: Default::default(), profiles: vec![],
            message: format!("{}\nDue 60.00 → 50.00", "1234567890".repeat(12)),
            change_position: None, revert_dates: vec![(3, "Date".into())], actions: vec![],
        };
        review.review.preview_token = "token".into();
        let (_, first, _) = review.page(0, (80, 9));
        assert_eq!(review.actions, [ReviewAction::Back, ReviewAction::Page(1), ReviewAction::RevertDate(3)]);
        let (_, last, _) = review.page(1, (80, 9));
        assert_eq!(review.actions, [ReviewAction::Back, ReviewAction::Page(0), ReviewAction::Save, ReviewAction::RevertDate(3)]);
        assert_eq!(format!("{first}{last}").replace('\n', ""), review.message.replace('\n', ""));
        review.review.preview_token.clear();
        review.page(1, (80, 9));
        assert!(!review.actions.contains(&ReviewAction::Save));
        assert!(review.actions.contains(&ReviewAction::RevertDate(3)));
    }

    #[test]
    fn affected_records_keep_dirty_editors_and_queue_clean_ones() {
        use common::proto::kompress::tables_data::AffectedRecord;
        for dirty in [true, false] {
            let mut app = app_state();
            let mut form = form_state(1, 1);
            form.id = 42;
            form.row_revision = 3;
            form.values[0] = "Draft".into();
            form.has_unsaved_changes = dirty;
            app.replace_form_editor("profile/table", form);
            super::runtime::invalidate_records(&mut app, "profile", vec![AffectedRecord {
                table_name: "table".into(), id: 42, row_revision: 4, ..Default::default()
            }], None);
            let form = app.form_state_for_path_ref("profile/table").unwrap();
            assert_eq!(form.values[0], "Draft");
            assert_eq!(form.row_revision, 3);
            assert!(form.reload_warning.is_some());
            assert_eq!(app.forms_runtime.has_pending_work(), !dirty);
        }
    }

    #[test]
    fn a_save_quietly_reloads_other_clean_records_that_may_read_it() {
        use common::proto::kompress::tables_data::AffectedRecord;
        for (id, dirty, profile, queued) in [
            (42, false, "profile", true), (42, true, "profile", false),
            (0, false, "profile", false), (42, false, "other", false),
        ] {
            let mut app = app_state();
            let mut form = form_state(1, 1);
            form.id = id;
            form.has_unsaved_changes = dirty;
            let edit_version = form.edit_version;
            app.replace_form_editor("profile/table", form);
            super::runtime::invalidate_records(&mut app, profile, vec![AffectedRecord {
                table_name: "prices".into(), id: 7, row_revision: 2, ..Default::default()
            }], None);
            let form = app.form_state_for_path_ref("profile/table").unwrap();
            assert!(form.reload_warning.is_none());
            assert_eq!(form.edit_version, edit_version);
            assert_eq!(app.forms_runtime.has_pending_work(), queued);
        }
    }

    #[test]
    fn waiting_amounts_are_summed_over_every_affected_record() {
        use common::proto::kompress::tables_data::AffectedRecord;
        let affected = [2, 0, 3].map(|waiting_amounts| AffectedRecord { waiting_amounts, ..Default::default() });
        assert_eq!(super::waiting_amounts(&affected), 5);
        assert_eq!(super::waiting_amounts(&[]), 0);
    }

    #[test]
    fn calculated_outputs_are_local_even_when_the_preview_is_visible() {
        let mut form = form_state(1, 1);
        form.set_table_scripts(vec![FormTableScript {
            applies_after_id: 0,
            id: 1, target_column: "name".into(), target_column_type: common::field_type::FieldType::Text,
            script: String::new(), description: String::new(), display_equation: String::new(),
            dependencies: Vec::new(), client_evaluable: true, enforcement: Default::default(),
        }]);
        form.values[0] = "preview".into();
        assert_eq!(form.script_row_data().unwrap()["name"], "preview");
        assert!(!form.canonical_row_data().unwrap().contains_key("name"));
        let snapshot = HashMap::from([("name".into(), "preview".into())]);
        assert!(form.convert_save_data(&snapshot, &Default::default()).unwrap().is_empty());
        let mut scripts = form.table_scripts.clone();
        scripts[0].client_evaluable = false;
        form.set_table_scripts(scripts);
        assert!(form.fields[0].is_computed);
        assert!(!form.canonical_row_data().unwrap().contains_key("name"));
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
    fn a_review_response_keeps_the_draft_and_only_confirmation_sends_the_token() {
        use common::grpc_error::{ERROR_REASON_METADATA_KEY, RATE_REVIEW_REQUIRED_REASON};
        let mut state = app_state();
        let path = "profile/table";
        let mut form = form_state(1, 1);
        form.id = 42;
        form.values[0] = "Draft".into();
        form.has_unsaved_changes = true;
        state.replace_form_editor(path, form);
        state.schema_cache.insert("profile.table".into(), std::sync::Arc::new(Default::default()));
        let mut save = || super::build_save_request(&mut state, path).unwrap().unwrap().form_state;
        assert!(save().change_review.is_none());
        let mut status = tonic::Status::failed_precondition("review");
        assert!(!super::requires_record_review(&anyhow::Error::new(status.clone())));
        status.metadata_mut().insert(ERROR_REASON_METADATA_KEY, RATE_REVIEW_REQUIRED_REASON.parse().unwrap());
        assert!(super::requires_record_review(&anyhow::Error::new(status).context("save")));
        let cancelled = save();
        assert_eq!(cancelled.values[0], "Draft");
        assert!(cancelled.has_unsaved_changes && cancelled.change_review.is_none());
        state.form_state_for_path(path).unwrap().change_review = Some(common::proto::kompress::tables_data::RecordChangeReview {
            preview_token: "token".into(), ..Default::default()
        });
        let confirmed = super::build_save_request(&mut state, path).unwrap().unwrap();
        assert_eq!(confirmed.form_state.change_review.unwrap().preview_token, "token");
        assert!(state.form_state_for_path_ref(path).unwrap().change_review.is_none());
    }

    #[test]
    fn a_failed_refresh_does_not_repeat_on_an_ordinary_save_or_erase_the_draft() {
        let mut state = app_state();
        let path = "profile/table";
        let mut form = form_state(1, 1);
        form.id = 42;
        form.values[0] = "Unrelated edit".into();
        form.has_unsaved_changes = true;
        let refresh = common::proto::kompress::tables_data::RecordChangeReview {
            refresh_rate_columns: vec!["Invoice".into()], ..Default::default()
        };
        form.change_review = Some(refresh.clone());
        state.replace_form_editor(path, form);
        // A missing schema aborts this attempt before a request can be sent.
        assert!(super::build_save_request(&mut state, path).is_err());
        assert!(state.form_state_for_path_ref(path).unwrap().change_review.is_none());
        state.schema_cache.insert("profile.table".into(), std::sync::Arc::new(Default::default()));
        state.form_state_for_path(path).unwrap().change_review = Some(refresh.clone());
        let request = super::build_save_request(&mut state, path).unwrap().unwrap();
        assert_eq!(request.form_state.change_review, Some(refresh));
        let next = super::build_save_request(&mut state, path).unwrap().unwrap();
        assert!(next.form_state.change_review.is_none());
        assert_eq!(next.form_state.values[0], "Unrelated edit");
        assert!(next.form_state.has_unsaved_changes);
    }

    #[test]
    fn save_retries_waiting_row_from_the_saving_editor() {
        use crate::editor_instance::EditorInstanceId;
        use crate::pages::forms::conversion_info::FormConversion;
        use tui_pages::canvas::FormEditor;
        let mut state = app_state();
        let path = "profile/table";
        state.replace_form_editor(path, form_state(1, 1));
        let instance = EditorInstanceId::for_pane(path, tui_pages::PaneId(7));
        let mut form = form_state(1, 1);
        form.fields = ["amount", "converted", "proof", "date", "currency"].map(|key| FieldDefinition {
            original_display_name: key.into(), display_name: key.into(), data_key: key.into(),
            field_type: common::field_type::FieldType::Text, is_link: false, is_computed: false, link_target_table: None,
        }).to_vec();
        form.values = ["100", "", "", "2026-11-02", "CZK"].map(str::to_string).to_vec();
        form.id = 42;
        form.sync_baseline();
        form.conversions = vec![FormConversion {
            amount: Some(0), amount_name: "amount".into(), converted: Some(1), proof: Some(2),
            date: Some(3), date_name: "date".into(), target: "EUR".into(), currency_field: Some(4),
            ..Default::default()
        }];
        state.form_editor.insert(instance.clone(), FormEditor::new(form));
        state.set_active_editor_instance(Some(instance.clone()));
        state.schema_cache.insert("profile.table".into(), std::sync::Arc::new(Default::default()));
        let request = super::build_save_request(&mut state, path).unwrap().unwrap();
        assert_eq!(request.editor_instance, instance);
        assert_eq!(request.form_state.id, 42);
        assert!(!request.form_state.has_unsaved_changes);
        let form = state.editor_for_instance(&instance).unwrap().data_provider_mut();
        form.values[2] = "123".into();
        assert!(super::build_save_request(&mut state, path).unwrap().is_none());
        let form = state.editor_for_instance(&instance).unwrap().data_provider_mut();
        form.values[2].clear();
        form.values[3].clear();
        assert!(super::build_save_request(&mut state, path).unwrap().is_none());
        let form = state.editor_for_instance(&instance).unwrap().data_provider_mut();
        form.values[3] = "2026-11-02".into();
        form.values[4] = "EUR".into();
        assert!(super::build_save_request(&mut state, path).unwrap().is_none());
    }

    #[test]
    fn save_version_confirmation_describes_the_saved_row_not_unsaved_edits() {
        let mut form = form_state(1, 1);
        form.id = 42;
        form.baseline_values[0] = "ACME Ltd".to_string();
        form.values[0] = "Unsaved rename".to_string();
        form.has_unsaved_changes = true;

        let message = save_version_confirmation_message(&form);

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
            applies_after_id: 0,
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
