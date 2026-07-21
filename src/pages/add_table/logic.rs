use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::pages::add_table::data::{AddTableState, MoneyMode};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Result, anyhow};
use common::proto::komp_ac::table_definition::{
    ColumnDefinition as ProtoColumnDefinition, MoneyRounding, PostTableDefinitionRequest,
    PrintTargetMapping, SetPrintTargetMappingsRequest, TableLink as ProtoTableLink,
};

async fn handle_save_table_action(
    grpc_client: &mut GrpcClient,
    add_table_state: &AddTableState,
) -> Result<String> {
    if add_table_state.table_name.is_empty() {
        return Err(anyhow!(crate::tr!("error-table-name-empty")));
    }
    if add_table_state.columns.is_empty() {
        return Err(anyhow!(crate::tr!("error-table-needs-column")));
    }

    let columns = add_table_state
        .columns
        .iter()
        .map(|column| ProtoColumnDefinition {
            name: column.name.clone(),
            field_type: column.data_type.clone(),
            rounding: match column.money_mode {
                MoneyMode::Rounded => MoneyRounding::HalfUp.into(),
                MoneyMode::Exact => MoneyRounding::None.into(),
            },
            recompute_on_dependency_change: column.recompute_on_dependency_change,
        })
        .collect();

    let indexes = add_table_state.selected_index_names();

    let links = add_table_state
        .links
        .iter()
        .filter(|link| link.mode.is_active())
        .map(|link| ProtoTableLink {
            linked_table_name: link.linked_table_name.clone(),
            required: link.mode.is_required(),
        })
        .collect();

    let request = PostTableDefinitionRequest {
        table_name: add_table_state.table_name.clone(),
        columns,
        indexes,
        links,
        profile_name: add_table_state.profile_name.clone(),
        base_currency: if add_table_state.money_column_count() == 0 {
            String::new()
        } else {
            add_table_state.base_currency.trim().to_ascii_uppercase()
        },
        row_display_column: add_table_state.row_display_column.clone(),
    };

    let response = grpc_client.post_table_definition(request).await?;
    if response.success {
        let mappings = add_table_state
            .columns
            .iter()
            .flat_map(|column| {
                column.print_target_paths.iter().map(move |target_path| PrintTargetMapping {
                    column_name: column.name.clone(),
                    target_path: target_path.clone(),
                })
            })
            .collect::<Vec<_>>();
        grpc_client
            .set_print_target_mappings(SetPrintTargetMappingsRequest {
                profile_name: add_table_state.profile_name.clone(),
                table_name: add_table_state.table_name.clone(),
                mappings,
            })
            .await?;
        Ok(crate::tr!("status-table-saved", "name" => add_table_state.table_name.clone()))
    } else if !response.sql.is_empty() {
        Err(anyhow!(crate::tr!(
            "error-server-save-table",
            "detail" => format!("{}", response.sql)
        )))
    } else {
        Err(anyhow!(crate::tr!("error-server-save-table-unknown")))
    }
}

pub fn handle_save_side_effect(
    draft: AddTableState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-saving-title"),
        crate::tr!("loading-please-wait"),
    ));

    let sender = state.interaction.save_table_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_table_action(&mut grpc_client, &draft).await;
        let _ = sender.send(result).await;
    });
}
