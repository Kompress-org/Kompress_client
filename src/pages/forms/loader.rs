// src/pages/forms/loader.rs
use crate::focus_manager::Focusable;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::navigation::Router;
use crate::ui::handlers::context::DialogPurpose;
use crate::{
    config::binds::Config, pages::forms::runtime, services::grpc_client::GrpcClient,
    services::ui_service::UiService, state::app::state::AppState,
};
use anyhow::{Context, Result};
use tracing::info;

pub async fn ensure_form_loaded_and_count(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    config: &Config,
    orchestrator: &mut ClientFocusManager,
    scope_component: &str,
    table: &str,
) -> Result<()> {
    let scope = crate::table_scope::TableScope::from_path_component(scope_component);
    let profile = scope.path_component().to_string();
    let path = scope.form_path(table);

    if app_state.editor_for_path_ref(&path).is_some() {
        if let Some(form_state) = app_state.form_state_for_path(&path) {
            UiService::refresh_child_reference_counts(grpc_client, form_state)
                .await
                .context("Failed to refresh child relationship counts")?;
        }
        let editor = app_state
            .editor_for_path_ref(&path)
            .expect("form editor existence checked above");
        let focus_targets = editor.data_provider().focus_targets();
        orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(focus_targets));
        return Ok(());
    }

    info!("Loading form for {}/{} ...", scope, table);
    let mut form_state = UiService::load_table_view(grpc_client, app_state, &profile, table)
        .await
        .context(format!(
            "Failed to load form definition for {}.{}",
            scope, table
        ))?;
    form_state.set_jiff_date_order(match config.i18n.date_order {
        crate::config::binds::config::DateOrder::YearMonthDay => {
            tui_pages::canvas::JiffDateOrder::YearMonthDay
        }
        crate::config::binds::config::DateOrder::DayMonthYear => {
            tui_pages::canvas::JiffDateOrder::DayMonthYear
        }
    });
    form_state.carry_rules = app_state
        .form_navigation
        .fields_for_table(&form_state.navigation_path())
        .clone();

    #[cfg(feature = "ui-debug")]
    {
        use tracing::info;
        info!(
            "Form loader got FormState: id={} total={} fields={}",
            form_state.id,
            form_state.total_count,
            form_state.fields.len()
        );
        for (i, f) in form_state.fields.iter().enumerate() {
            info!(
                "  FORMSTATE FIELD[{}]: key='{}', display='{}', is_link={}, link_target={:?}",
                i, f.data_key, f.display_name, f.is_link, f.link_target_table
            );
        }
    }

    info!("Inserting FormState into editor: {}/{}", scope, table);
    app_state.replace_form_editor(&path, form_state);

    let editor_instance = crate::editor_instance::EditorInstanceId::canonical(path.clone());
    if app_state.editor_for_instance(&editor_instance).is_some() {
        {
            let editor = app_state
                .editor_for_instance(&editor_instance)
                .expect("editor existence checked above");
            crate::pages::forms::apply_computed_field_registration(editor);
            #[cfg(feature = "validation")]
            {
                let validation_enabled = editor
                    .data_provider()
                    .field_validations
                    .iter()
                    .any(Option::is_some);
                editor.set_validation_enabled(validation_enabled);
            }
            UiService::fetch_and_set_table_count(grpc_client, editor.data_provider_mut())
                .await
                .context("Failed to fetch table count")?;

            if editor.data_provider().total_count > 0 {
                UiService::load_table_data_by_position(grpc_client, editor.data_provider_mut())
                    .await
                    .context("Failed to load table data")?;
            } else {
                editor.data_provider_mut().begin_new_row();
                UiService::refresh_child_reference_counts(
                    grpc_client,
                    editor.data_provider_mut(),
                )
                .await
                .context("Failed to initialize child relationship counts")?;
            }
        }
        app_state.apply_form_draft_for_current_row(&path);
        crate::pages::forms::cursor::apply_navigation_cursor(app_state, &path);
        if let Some(editor) = app_state.editor_for_instance(&editor_instance) {
            runtime::refresh_computed_form(grpc_client, editor, false)
                .await
                .context("Failed to hydrate computed script dependencies")?;
        }
        let focus_targets = app_state
            .editor_for_instance_ref(&editor_instance)
            .map(|editor| editor.data_provider().focus_targets())
            .unwrap_or_default();
        orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(focus_targets));
    }

    let _ = runtime::schedule_profile_schema_hydration(grpc_client, app_state, &profile);

    Ok(())
}

pub fn process_pending_form_updates(
    grpc_client: &GrpcClient,
    app_state: &mut AppState,
    router: &Router,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    let (mut needs_redraw, errors) = runtime::process_pending_updates(app_state, grpc_client);
    if !errors.is_empty() {
        crate::dialog::show_dialog(
            orchestrator,
            &crate::tr!("dialog-computed-refresh-failed-title"),
            &errors.join("\n\n"),
            vec![crate::tr!("common-ok")],
            DialogPurpose::ComputedRefreshFailed,
        );
        needs_redraw = true;
    }
    needs_redraw |=
        crate::pages::forms::picker::apply_pending_picker_results(app_state, router, orchestrator);
    needs_redraw |=
        crate::picker::object::apply_pending_admin_picker_row_results(app_state, orchestrator);
    needs_redraw
}

pub async fn apply_pending_picker_selection(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    path: &str,
) -> bool {
    match crate::pages::forms::picker::apply_pending_selection(app_state, grpc_client, path).await {
        Ok(Some(message)) => {
            app_state.interaction.command_message = message;
            true
        }
        Ok(None) => false,
        Err(error) => {
            app_state.interaction.command_message =
                format!("Failed to apply picker selection: {}", error);
            true
        }
    }
}
