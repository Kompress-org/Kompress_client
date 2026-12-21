use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::pages::add_table::data::{AddTableState, MoneyMode};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Result, anyhow};
use common::proto::kompress::table_definition::{
    ColumnDefinition as ProtoColumnDefinition, LinkMode, LinkedValueDefinition, MoneyRounding,
    PostTableDefinitionRequest,
};

fn table_columns(add_table_state: &AddTableState) -> Vec<ProtoColumnDefinition> {
    add_table_state
        .columns
        .iter()
        .map(|column| match add_table_state.projection_source(&column.data_type) {
            // A linked value takes its type from the source; its mode says how it reads.
            Some((link_column, source_column)) => ProtoColumnDefinition {
                name: column.name.clone(),
                link_mode: LinkMode::Lookup as i32,
                required: column.required,
                linked_value: Some(LinkedValueDefinition {
                    link_column,
                    source_column,
                    mode: column.link_mode as i32,
                    overridable: column.overridable,
                }),
                ..Default::default()
            },
            None => ProtoColumnDefinition {
                name: column.name.clone(),
                field_type: column.data_type.clone(),
                link_mode: column.link_mode as i32,
                rounding: match column.money_mode {
                    MoneyMode::Rounded => MoneyRounding::HalfUp.into(),
                    MoneyMode::Exact => MoneyRounding::None.into(),
                },
                quantity_ledger: column.quantity_ledger,
                boolean_ledger: 0,
                currency: column.currency.clone(),
                required: column.required,
                unique: false,
                linked_value: None,
                row_currency: None,
                conversion: column.conversion.clone(),
                exchange_rate: column.exchange_rate.clone(),
                ledger_postings: column.ledger_postings.clone(),
                child_reference: None,
                accounting: None,
            },
        })
        .collect()
}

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

    let columns = table_columns(add_table_state);
    let indexes = add_table_state.selected_index_names();

    let request = PostTableDefinitionRequest {
        table_name: add_table_state.table_name.clone(),
        columns,
        indexes,
        profile_name: add_table_state.profile_name.clone(),
        row_display_columns: add_table_state.row_display_columns.clone(),
        accounting_currency: if add_table_state.creating_new_profile {
            add_table_state.accounting_currency.to_ascii_uppercase()
        } else {
            String::new()
        },
        rate_source_id: if add_table_state.creating_new_profile {
            add_table_state.rate_source_id.trim().to_ascii_lowercase()
        } else {
            String::new()
        },
        foreign_currencies: if add_table_state.creating_new_profile {
            add_table_state
                .initial_foreign_currencies
                .split(',')
                .map(str::trim)
                .filter(|currency| !currency.is_empty())
                .map(str::to_ascii_uppercase)
                .collect()
        } else {
            Vec::new()
        },
        global: add_table_state.is_global(),
        // The TUI does not offer aliases for generated columns yet; the web
        // builder does, and both reach the same handler.
        generated_aliases: Vec::new(),
    };

    let owner = add_table_state.owner_link_input.trim();
    let response = if owner.is_empty() {
        if add_table_state.columns.iter().any(|column| column.exchange_rate.as_ref()
            .is_some_and(|rate| !rate.owner_rate_column.is_empty()))
        {
            return Err(anyhow!(crate::tr!("conversion-owner-required")));
        }
        grpc_client.post_table_definition(request).await?
    } else {
        grpc_client.create_owned_table(common::proto::kompress::table_definition::CreateOwnedTableRequest {
            definition: Some(request),
            owner_link_column: owner.into(),
            nonnegative_ledger_columns: Vec::new(),
        }).await?
    };
    if response.success {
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

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::kompress::table_definition::LinkMode;

    #[test]
    fn table_request_preserves_selected_link_modes() {
        let mut state = AddTableState::default();
        for (name, mode) in [("customer", "LOOKUP"), ("invoice", "COPIED")] {
            state.column_name_input = name.into();
            state.column_type_input = "link(customers)".into();
            state.column_link_mode_input = mode.into();
            state.add_column_from_inputs();
        }
        let columns = table_columns(&state);
        assert_eq!(columns.len(), 2);
        assert_eq!(columns[0].link_mode, LinkMode::Lookup as i32);
        assert_eq!(columns[1].link_mode, LinkMode::Copied as i32);
    }

    #[test]
    fn linked_values_are_sent_with_their_mode_through_dotted_link_names() {
        let mut state = AddTableState::default();
        for (name, field_type, mode) in [
            ("C", "link(Zakazka)", "LOOKUP"),
            ("C.Karty", "link(Skladova_karta)", "LOOKUP"),
            ("JNC", "from(c.karty.Nakupna_cena)", "COPIED"),
            ("Balenie", "from(C.Karty.Balenie)", "LOOKUP"),
        ] {
            state.column_name_input = name.into();
            state.column_type_input = field_type.into();
            state.column_link_mode_input = mode.into();
            state.add_column_from_inputs();
        }
        assert_eq!(state.columns.len(), 4);
        let columns = table_columns(&state);
        let linked = |link: &str, source: &str, mode: LinkMode| Some(LinkedValueDefinition {
            link_column: link.into(),
            source_column: source.into(),
            mode: mode as i32,
            overridable: false,
        });
        assert_eq!(columns[2].linked_value, linked("C.Karty", "Nakupna_cena", LinkMode::Copied));
        assert_eq!(columns[3].linked_value, linked("C.Karty", "Balenie", LinkMode::Lookup));
        assert!(columns[2..].iter().all(|column| column.field_type.is_empty()
            && column.link_mode == LinkMode::Lookup as i32));
    }

    #[test]
    fn only_copied_linked_values_are_sent_as_overridable() {
        let mut state = AddTableState::default();
        for (name, field_type, mode) in [
            ("C", "link(Zakazka)", "LOOKUP"),
            ("Cena", "from(C.Cena)", "COPIED"),
            ("Nazov", "from(C.Nazov)", "LOOKUP"),
        ] {
            state.column_name_input = name.into();
            state.column_type_input = field_type.into();
            state.column_link_mode_input = mode.into();
            state.column_overridable_input = "yes".into();
            state.add_column_from_inputs();
        }
        let columns = table_columns(&state);
        assert!(columns[1].linked_value.as_ref().is_some_and(|linked| linked.overridable));
        assert!(columns[2].linked_value.as_ref().is_some_and(|linked| !linked.overridable));
        assert_eq!(state.column_overridable_input, "no");
    }

    #[test]
    fn copied_links_refuse_lookup_linked_values() {
        let mut state = AddTableState::default();
        let mut add = |name: &str, field_type: &str, mode: LinkMode| {
            state.column_name_input = name.into();
            state.column_type_input = field_type.into();
            state.column_link_mode_input = mode.label().into();
            state.add_column_from_inputs()
        };
        add("C", "link(Zakazka)", LinkMode::Copied);
        assert_eq!(
            add("Nazov", "from(C.Nazov)", LinkMode::Lookup),
            Some(crate::tr!("linked-value-mode-needs-copied", "link" => "C"))
        );
        add("Nazov", "from(C.Nazov)", LinkMode::Copied);
        assert_eq!(state.columns.len(), 2);
    }
}
