use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use tui_pages::CompletionEntry;

pub struct ExchangeRatesCommand;

pub static EXCHANGE_RATES_COMMAND: ExchangeRatesCommand = ExchangeRatesCommand;

impl ContextualCommand for ExchangeRatesCommand {
    fn name(&self) -> &'static str {
        "exchange-rates"
    }

    fn description(&self) -> &'static str {
        "Inspect profile rates, or append a direct currency/source binding"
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
                        "{}: accounting currency {} (immutable), enabled sources: {}, currency bindings: {}. Add with :exchange-rates {} CODE SOURCE [default]",
                        settings.profile_name,
                        settings.accounting_currency,
                        settings.enabled_source_ids.join(", "),
                        currencies,
                        settings.profile_name
                    ))
                })
            }),
            [profile_name, currency, source_id]
            | [profile_name, currency, source_id, "default"] => tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    let make_default = parts.len() == 4;
                    let result = context
                        .grpc
                        .add_profile_currency_source(
                            (*profile_name).to_string(),
                            (*currency).to_string(),
                            (*source_id).to_string(),
                            make_default,
                        )
                        .await?;
                    anyhow::Ok(format!(
                        "Added {}/{} to {}{}",
                        result.currency,
                        source_id,
                        profile_name,
                        if make_default { " as default" } else { "" }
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
