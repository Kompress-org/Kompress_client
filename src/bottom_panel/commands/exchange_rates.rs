use std::collections::HashMap;

use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use crate::services::grpc_client::PostOperation;
use prost_types::{Value, value::Kind};
use tui_pages::CompletionEntry;

/// Profile table holding one row per foreign currency and rate source.
const CURRENCY_SOURCES_TABLE: &str = "currency_rate_sources";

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
                    let text = |value: &str| Value {
                        kind: Some(Kind::StringValue(value.to_string())),
                    };
                    let data = HashMap::from([
                        ("foreign_currency".to_string(), text(&currency)),
                        ("source_id".to_string(), text(*source_id)),
                        (
                            "is_default".to_string(),
                            Value {
                                kind: Some(Kind::BoolValue(make_default)),
                            },
                        ),
                    ]);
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
