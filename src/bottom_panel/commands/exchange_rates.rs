use std::collections::HashMap;

use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::services::grpc_client::PostOperation;
use tui_pages::CompletionEntry;

/// Profile table holding one row per foreign currency and rate source.
const CURRENCY_SOURCES_TABLE: &str = "rate_sources";

pub struct ExchangeRatesCommand;

pub static EXCHANGE_RATES_COMMAND: ExchangeRatesCommand = ExchangeRatesCommand;

impl ContextualCommand for ExchangeRatesCommand {
    fn name(&self) -> &'static str {
        "exchange-rates"
    }

    fn description(&self) -> &'static str {
        "Inspect profile rates, or add a direct currency/source record"
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Required
    }

    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        let parts = arguments.split_whitespace().collect::<Vec<_>>();
        if parts.len() <= 1 && !arguments.ends_with(char::is_whitespace) {
            let query = parts.first().copied().unwrap_or_default().to_lowercase();
            return context
                .profile_names
                .iter()
                .filter(|name| name.to_lowercase().starts_with(&query))
                .map(|name| {
                    CompletionEntry::new(name, "Inspect exchange-rate settings")
                        .with_insert_text(format!("{} {name}", self.name()))
                })
                .collect();
        }
        Vec::new()
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let parts = arguments.split_whitespace().collect::<Vec<_>>();
        let message = match parts.as_slice() {
            [profile_name] => tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    let settings = context
                        .grpc
                        .get_profile_exchange_rate_settings((*profile_name).to_string())
                        .await?;
                    let menu = &mut context.state.interaction.data_menu;
                    menu.clear();
                    menu.set_title(crate::tr!("rate-menu-title", "profile" => settings.profile_name.clone()));
                    menu.push(crate::tr!("conversion-info-accounting-currency"), settings.accounting_currency.clone());
                    for item in &settings.foreign_currencies {
                        menu.push(item.currency.clone(), crate::tr!("rate-menu-default", "source" => item.default_source_id.clone()));
                    }
                    let currencies = if settings.foreign_currencies.is_empty() {
                        "none".to_string()
                    } else {
                        settings
                            .foreign_currencies
                            .iter()
                            .map(|item| {
                                let sources = item.sources.iter().map(|source| format!(
                                    "{}{} ({})",
                                    source.source_id,
                                    if source.source_id == item.default_source_id { "*" } else { "" },
                                    if source.coverage_complete { "ready" } else { "backfill pending" }
                                )).collect::<Vec<_>>().join("/");
                                format!("{} [{}]", item.currency, sources)
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    anyhow::Ok(format!(
                        "{}: accounting currency {} (immutable), enabled sources: {}, currency bindings: {}. Add with :exchange-rates {} CODE SOURCE [default]; edit or remove in table {}",
                        settings.profile_name,
                        settings.accounting_currency,
                        settings.enabled_source_ids.join(", "),
                        currencies,
                        settings.profile_name,
                        CURRENCY_SOURCES_TABLE
                    ))
                })
            }),
            [profile_name, currency, source_id]
            | [profile_name, currency, source_id, "default"] => tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    let make_default = parts.len() == 4;
                    let currency = currency.to_uppercase();
                    let schema = context.grpc.get_table_structure(
                        (*profile_name).to_string(), CURRENCY_SOURCES_TABLE.to_string(),
                    ).await?;
                    let data = komp_app::value::convert_and_validate_data(&HashMap::from([
                        ("foreign_currency".to_string(), currency.clone()),
                        ("source_id".to_string(), (*source_id).to_string()),
                        ("is_default".to_string(), make_default.to_string()),
                    ]), &schema).map_err(anyhow::Error::msg)?;
                    context
                        .grpc
                        .post_table_data(
                            (*profile_name).to_string(),
                            CURRENCY_SOURCES_TABLE.to_string(),
                            data,
                            PostOperation::new(),
                        )
                        .await?;
                    let settings = context
                        .grpc
                        .get_profile_exchange_rate_settings((*profile_name).to_string())
                        .await?;
                    let default_source = settings
                        .foreign_currencies
                        .iter()
                        .find(|item| item.currency == currency)
                        .map(|item| item.default_source_id.as_str())
                        .unwrap_or_default();
                    anyhow::Ok(format!(
                        "Added {}/{} to {} (default source: {})",
                        currency, source_id, profile_name, default_source
                    ))
                })
            }),
            _ => Err(anyhow::anyhow!(
                "Usage: exchange-rates PROFILE [FOREIGN_CURRENCY SOURCE [default]]"
            )),
        };
        context.state.interaction.pending_command_message = Some(match message {
            Ok(message) => message,
            Err(error) => format!("Exchange-rate settings failed: {error}"),
        });
        CommandExecutionResult::Handled
    }
}
