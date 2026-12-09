// src/pages/forms/loader.rs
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
    let profile = scope.profile_name().to_string();
    let path = scope.form_path(table);

    if app_state.editor_for_path_ref(&path).is_some() {
        if let Some(form_state) = app_state.form_state_for_path(&path) {
            form_state.queue_child_reference_counts();
        }
        let spec = super::widgets::page_spec(app_state, &path);
        orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(spec));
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
    form_state.set_date_words(config.date_words.clone());
    if form_state.fields.iter().any(|field| field.field_type == common::field_type::FieldType::Date) {
        form_state.set_accounting_year(accounting_year(grpc_client, &profile).await);
    }
    form_state.unfiltered_navigation = app_state
        .form_navigation
        .unfiltered_navigation_for_table(&form_state.navigation_path());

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
            let form_state = editor.data_provider_mut();
            UiService::load_last_table_data(grpc_client, form_state)
                .await
                .context("Failed to load the last table row")?;
        }
        app_state.apply_form_draft_for_current_row(&path);
        crate::pages::forms::cursor::apply_navigation_cursor(app_state, &path);
        if let Some(editor) = app_state.editor_for_instance(&editor_instance) {
            runtime::refresh_computed_form(grpc_client, editor, false)
                .await
                .context("Failed to hydrate computed script dependencies")?;
        }
        let spec = super::widgets::page_spec(app_state, &path);
        orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(spec));
    }

    let _ = runtime::schedule_profile_schema_hydration(grpc_client, app_state, &profile);

    Ok(())
}

/// The profile's accounting period, which completes a date typed as `0101`.
/// Without accounting, a period, or the right to read it, dates are typed in full.
async fn accounting_year(
    grpc_client: &mut GrpcClient,
    profile: &str,
) -> Option<kompress_app::short_date::AccountingYear> {
    let periods = match grpc_client.list_accounting_periods(profile.to_string()).await {
        Ok(response) => response.periods,
        Err(error) => {
            info!("No accounting period for short dates in {profile}: {error:#}");
            return None;
        }
    };
    let [period] = periods.as_slice() else {
        return None;
    };
    kompress_app::short_date::AccountingYear::new(
        period.period_start.parse().ok()?,
        period.period_end.parse().ok()?,
    )
}

pub async fn refresh_selected_profile_references(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    path: &str,
) -> Result<bool> {
    let scope = app_state.browsing_scope();
    let Some(form) = app_state.form_state_for_path_ref(path) else {
        return Ok(false);
    };
    if form.is_search || form.child_reference_profile == scope.profile_name() {
        return Ok(false);
    }

    let profile_name = scope.profile_name();
    let (columns, column_behaviors) = if form.is_global || form.owner_profile == profile_name {
        let mut profile_client = grpc_client.clone();
        let (structure, details) = tokio::try_join!(
            grpc_client.get_table_structure(profile_name.to_string(), form.table_name.clone()),
            async {
                profile_client.get_profile_details(profile_name.to_string()).await
                    .and_then(crate::table_scope::validate_profile_details)
            },
        ).with_context(|| {
            format!("Failed to refresh child references for {profile_name}.{}", form.table_name)
        })?;
        let table = details.tables.into_iter().find(|table| {
            table.name == form.table_name && table.profile_name == form.owner_profile
        }).context("Missing table details for child reference refresh")?;
        (structure.columns, table.column_behaviors)
    } else {
        (Vec::new(), Default::default())
    };
    let hidden_columns = column_behaviors.iter()
        .filter(|(_, behavior)| behavior.hidden_from_forms)
        .map(|(name, _)| name.as_str())
        .collect();
    let editor = app_state.editor_for_path(path).expect("form editor exists");
    editor
        .data_provider_mut()
        .refresh_child_references(profile_name, &columns, &hidden_columns)?;
    let field_count = editor.data_provider().fields.len();
    if field_count > 0 && editor.current_field() >= field_count {
        editor.transition_to_field(field_count - 1)?;
    }
    let spec = super::widgets::page_spec(app_state, path);
    orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(spec));
    Ok(true)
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
    if needs_redraw {
        crate::picker::object::refresh_open_picker_tables(app_state, orchestrator);
    }
    needs_redraw |=
        crate::pages::forms::picker::apply_pending_picker_results(app_state, router, orchestrator);
    needs_redraw |=
        crate::picker::object::apply_pending_admin_picker_row_results(app_state, orchestrator);
    needs_redraw |=
        crate::picker::object::apply_pending_picker_catalog_refreshes(
            app_state,
            grpc_client,
            orchestrator,
        );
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
