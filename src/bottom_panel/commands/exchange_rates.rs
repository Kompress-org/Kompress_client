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
        "rate-command-description"
    }

    fn completion_description(&self) -> String {
        crate::tr!(self.description())
    }

    fn arguments(&self) -> CommandArguments {
        CommandArguments::Optional
    }

    fn complete(
        &self,
        arguments: &str,
        context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        if let Some(query) = arguments.strip_prefix("refresh ") {
            return context.rate_columns.iter()
                .filter(|name| name.to_lowercase().starts_with(&query.to_lowercase()))
                .map(|name| CompletionEntry::new(name, crate::tr!("record-change-review"))
                    .with_insert_text(format!("{} refresh {name}", self.name())))
                .collect();
        }
        let parts = arguments.split_whitespace().collect::<Vec<_>>();
        if parts.len() <= 1 && !arguments.ends_with(char::is_whitespace) {
            let query = parts.first().copied().unwrap_or_default().to_lowercase();
            let mut suggestions: Vec<_> = context
                .profile_names
                .iter()
                .filter(|name| name.to_lowercase().starts_with(&query))
                .map(|name| {
                    CompletionEntry::new(name, crate::tr!("rate-command-inspect"))
                        .with_insert_text(format!("{} {name}", self.name()))
                })
                .collect();
            if "refresh".starts_with(&query) && !context.rate_columns.is_empty() {
                suggestions.push(CompletionEntry::new("refresh", crate::tr!("conversion-refresh-help"))
                    .with_insert_text(format!("{} refresh ", self.name())));
            }
            return suggestions;
        }
        Vec::new()
    }

    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        if let Some(rate) = arguments.strip_prefix("refresh ").map(str::trim).filter(|name| !name.is_empty()) {
            if let crate::navigation::Page::Form(path) = context.current_page
                && let Some(form) = context.state.form_state_for_path(path)
                && form.id > 0 && !form.is_search && form.journal_id.is_none()
                && form.conversions.iter().any(|entry| entry.rate_column == rate && !entry.accounting && !entry.inherited)
            {
                form.change_review = Some(common::proto::kompress::tables_data::RecordChangeReview {
                    refresh_rate_columns: vec![rate.to_string()], ..Default::default()
                });
                return CommandExecutionResult::Action(crate::interaction::action::ResolvedAction::Keybind(
                    crate::interaction::action::KeybindAction::Save,
                ));
            }
            context.state.interaction.command_message = crate::tr!("conversion-refresh-help");
            return CommandExecutionResult::Handled;
        }
        let selected_profile = context.state.selected_profile.clone();
        let mut parts = arguments.split_whitespace().collect::<Vec<_>>();
        if parts.is_empty() {
            parts.extend(selected_profile.as_deref());
        }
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
                    menu.push(crate::tr!("rate-menu-enabled-sources"), settings.enabled_source_ids.join(", "));
                    for item in &settings.foreign_currencies {
                        menu.push(item.currency.clone(), crate::tr!("rate-menu-default", "source" => item.default_source_id.clone()));
                    }
                    for item in &settings.foreign_currencies {
                        for source in &item.sources {
                            menu.push(format!("{} / {}", item.currency, source.source_id),
                                if source.coverage_complete { crate::tr!("rate-source-ready") } else { crate::tr!("rate-source-pending") });
                        }
                    }
                    anyhow::Ok(crate::tr!("rate-command-shown"))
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
                    let data = kompress_app::value::convert_and_validate_data(&HashMap::from([
                        ("foreign_currency".to_string(), currency.clone()),
                        ("source_id".to_string(), (*source_id).to_string()),
                        ("is_default".to_string(), make_default.to_string()),
                    ]), &schema).map_err(anyhow::Error::msg)?;
                    context
                        .grpc
                        .post_table_data(
                            (*profile_name).to_string(),
                            CURRENCY_SOURCES_TABLE.to_string(),
                            common::cell_input::value_writes(data),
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
                    anyhow::Ok(crate::tr!("rate-command-added",
                        "currency" => currency, "source" => *source_id,
                        "profile" => *profile_name, "default" => default_source))
                })
            }),
            _ => Err(anyhow::anyhow!(crate::tr!("rate-command-usage"))),
        };
        context.state.interaction.command_message = match message {
            Ok(message) => message,
            Err(error) => crate::tr!("rate-command-failed", "error" => error.to_string()),
        };
        CommandExecutionResult::Handled
    }
}
