use super::{
    CommandArguments, CommandCompletionContext, CommandExecutionContext, CommandExecutionResult,
    ContextualCommand,
};
use anyhow::{Context, Result, bail};
use common::domain::TableRevision;
use common::proto::kompress::table_definition::{
    self as proto, table_definition_client::TableDefinitionClient,
};
use kompress_app::transport::authenticated_request;
use tui_pages::CompletionEntry;

pub enum ServerCommand {
    Modules,
    TableSettings,
    Errors,
    ErrorAccess,
}
pub static MODULES_COMMAND: ServerCommand = ServerCommand::Modules;
pub static TABLE_SETTINGS_COMMAND: ServerCommand = ServerCommand::TableSettings;
pub static ERRORS_COMMAND: ServerCommand = ServerCommand::Errors;
pub static ERROR_ACCESS_COMMAND: ServerCommand = ServerCommand::ErrorAccess;

impl ContextualCommand for ServerCommand {
    fn name(&self) -> &'static str {
        match self {
            Self::Modules => "modules",
            Self::TableSettings => "table-settings",
            Self::Errors => "errors",
            Self::ErrorAccess => "error-access",
        }
    }
    fn description(&self) -> &'static str {
        match self {
            Self::Modules => {
                "Inspect modules: modules defaults | modules profile NAME; append set MODULE... or allow|revoke MODULE PROVIDER EXPORT VERSION"
            }
            Self::TableSettings => {
                "Inspect table settings: table-settings PROFILE TABLE; edit using the reported revision"
            }
            Self::Errors => "Look up an error UUID, or list [OFFSET] (administrators only)",
            Self::ErrorAccess => {
                "error-access ROLE deny|allow [UUID]; restrictions are enforced by the server"
            }
        }
    }
    fn arguments(&self) -> CommandArguments {
        CommandArguments::Required
    }
    fn complete(
        &self,
        _arguments: &str,
        _context: &CommandCompletionContext<'_>,
    ) -> Vec<CompletionEntry> {
        Vec::new()
    }
    fn execute(
        &self,
        arguments: &str,
        context: &mut CommandExecutionContext<'_>,
    ) -> CommandExecutionResult {
        let result = (|| {
            let args =
                super::shared::parse_arguments(arguments, || "Invalid command arguments".into())
                    .map_err(anyhow::Error::msg)?;
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(self.run(&args, context))
            })
        })();
        let (message, purpose) = match result {
            Ok(message) => (message, None),
            Err(error) => (
                format!("{} failed: {error:#}", self.name()),
                Some(crate::ui::handlers::context::DialogPurpose::ServerRequestFailed),
            ),
        };
        CommandExecutionResult::Action(crate::interaction::action::ResolvedAction::Focus(
            crate::focus_manager::show_dialog(crate::dialog::DialogData {
                title: self.name().into(),
                message,
                buttons: vec!["OK".into()],
                purpose,
                is_loading: false,
            }),
        ))
    }
}

fn positive_id(value: &str) -> Result<i64> {
    let value: i64 = value.parse().context("Expected a positive integer")?;
    anyhow::ensure!(value > 0, "Expected a positive integer");
    Ok(value)
}

fn diagnostic_object(reference: Option<&String>) -> Result<String> {
    Ok(match reference {
        Some(reference) => format!(
            "diagnostics:internal-errors/{}",
            uuid::Uuid::parse_str(reference)?
        ),
        None => "diagnostics:internal-errors".into(),
    })
}

impl ServerCommand {
    async fn run(
        &self,
        args: &[String],
        context: &mut CommandExecutionContext<'_>,
    ) -> Result<String> {
        let token = context
            .grpc
            .auth_token
            .clone()
            .context("Not authenticated")?;
        let mut client = TableDefinitionClient::new(context.grpc.channel.clone());
        match self {
            Self::Modules => {
                let (target, rest) = match args {
                    [scope, rest @ ..] if scope == "defaults" => (
                        proto::module_scope::Target::Defaults(Default::default()),
                        rest,
                    ),
                    [scope, name, rest @ ..] if scope == "profile" => {
                        (proto::module_scope::Target::ProfileName(name.clone()), rest)
                    }
                    _ => bail!(
                        "Usage: modules defaults|profile NAME [set MODULE... | allow|revoke MODULE PROVIDER EXPORT VERSION]"
                    ),
                };
                let scope = Some(proto::ModuleScope {
                    target: Some(target),
                });
                let result = match rest {
                    [] => client
                        .get_module_configuration(authenticated_request(
                            Some(&token),
                            proto::GetModuleConfigurationRequest { scope },
                        )?)
                        .await?
                        .into_inner(),
                    [operation, enabled @ ..] if operation == "set" => client
                        .set_module_configuration(authenticated_request(
                            Some(&token),
                            proto::SetModuleConfigurationRequest {
                                data_access_updates: Vec::new(),
                                accounting_currency: String::new(),
                                scope,
                                enabled_modules: enabled.to_vec(),
                            },
                        )?)
                        .await?
                        .into_inner(),
                    [operation, module, provider, resource, version]
                        if operation == "allow" || operation == "revoke" =>
                    {
                        let export_id = proto::ModuleDataExportId {
                            providing_module: provider.clone(),
                            name: resource.clone(),
                            version: version
                                .parse()
                                .context("Export version must be a positive integer")?,
                        };
                        let current = client
                            .get_module_configuration(authenticated_request(
                                Some(&token),
                                proto::GetModuleConfigurationRequest {
                                    scope: scope.clone(),
                                },
                            )?)
                            .await?
                            .into_inner();
                        if !current.data_access_requests.iter().any(|request| {
                            request.requesting_module == *module
                                && request
                                    .data_export
                                    .as_ref()
                                    .and_then(|export| export.id.as_ref())
                                    == Some(&export_id)
                        }) {
                            bail!(
                                "Module has not requested that export and version; inspect modules profile NAME first"
                            );
                        }
                        client
                            .set_module_configuration(authenticated_request(
                                Some(&token),
                                proto::SetModuleConfigurationRequest {
                                    scope,
                                    enabled_modules: current.selected_modules,
                                    accounting_currency: String::new(),
                                    data_access_updates: vec![proto::ModuleDataAccessUpdate {
                                        requesting_module: module.clone(),
                                        export_id: Some(export_id),
                                        decision: if operation == "allow" {
                                            proto::ModuleDataAccessDecision::Allow.into()
                                        } else {
                                            proto::ModuleDataAccessDecision::Revoke.into()
                                        },
                                    }],
                                },
                            )?)
                            .await?
                            .into_inner()
                    }
                    _ => bail!(
                        "Expected set MODULE..., allow|revoke MODULE PROVIDER EXPORT VERSION, or no operation"
                    ),
                };
                let access = result
                    .data_access_requests
                    .iter()
                    .filter(|request| result.selected_modules.contains(&request.requesting_module))
                    .map(|request| -> Result<String> {
                        let export = request
                            .data_export
                            .as_ref()
                            .context("Missing module data export")?;
                        let id = export
                            .id
                            .as_ref()
                            .context("Missing module data export identity")?;
                        Ok(format!(
                            "\n{} → {}/{}@{}: {} ({})",
                            request.requesting_module,
                            id.providing_module,
                            id.name,
                            id.version,
                            export.description,
                            if request.granted {
                                "allowed"
                            } else {
                                "approval required"
                            }
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?
                    .join("");
                Ok(format!(
                    "Available: {}\nSelected: {}\nEffective: {}{}\nReopen affected forms after changing modules.",
                    result.available_modules.join(", "),
                    result.selected_modules.join(", "),
                    result.effective_modules.join(", "),
                    access,
                ))
            }
            Self::TableSettings => {
                let [profile, table, rest @ ..] = args else {
                    bail!(
                        "Usage: table-settings PROFILE TABLE [required|display|presentation|form-visibility REVISION ...]"
                    )
                };
                if rest.is_empty() {
                    let details = context
                        .grpc
                        .get_profile_details(profile.clone())
                        .await
                        .and_then(crate::table_scope::validate_profile_details)?;
                    let detail = details
                        .tables
                        .iter()
                        .find(|entry| entry.name == *table)
                        .context("Table not found")?;
                    let columns = detail
                        .columns
                        .iter()
                        .map(|column| {
                            let behavior = detail.column_behaviors.get(&column.name);
                            if let Some(child) = &column.child_reference {
                                return format!(
                                    "{}: {} [ch] → {}.{} (hidden_from_forms={})",
                                    behavior.map_or(0, |b| b.column_id),
                                    column.name,
                                    child.table_name,
                                    child.link_column,
                                    behavior.is_some_and(|b| b.hidden_from_forms),
                                );
                            }
                            format!(
                                "{}: {} (required={}{}; read_only={}; hidden_from_forms={})",
                                behavior.map_or(0, |b| b.column_id),
                                column.name,
                                column.required,
                                behavior.filter(|b| !b.required_by.is_empty()).map(|b| format!(", {}", crate::tr!("column-required-by", "columns" => b.required_by.join(", ")))).unwrap_or_default(),
                                behavior.is_some_and(|b| b.read_only),
                                behavior.is_some_and(|b| b.hidden_from_forms),
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    return Ok(format!(
                        "{}.{} revision {} (catalog features: {:?})\n{}\nRow display: {}\nEdits: required REVISION COLUMN_ID true|false; display REVISION [COLUMN...]; presentation REVISION COLUMN_ID=ALIAS... (all columns, including [ch], in order); form-visibility REVISION COLUMN_ID true|false (true hides the column). Reopen affected forms after editing.",
                        profile,
                        table,
                        detail.table_revision,
                        detail.catalog_features,
                        columns,
                        detail.row_display_columns.join(", ")
                    ));
                }
                let operation = TableSetting::parse(rest)?;
                let revision = match operation {
                    TableSetting::Required {
                        revision,
                        column_id,
                        required,
                    } => {
                        let response = client
                            .set_column_required(authenticated_request(
                                Some(&token),
                                proto::SetColumnRequiredRequest {
                                    profile_name: profile.clone(),
                                    table_name: table.clone(),
                                    column_id,
                                    required,
                                    expected_table_revision: revision.get(),
                                },
                            )?)
                            .await?
                            .into_inner();
                        anyhow::ensure!(response.success, "Server refused required setting");
                        response.table_revision
                    }
                    TableSetting::Display { revision, columns } => {
                        let response = client
                            .set_row_display_columns(authenticated_request(
                                Some(&token),
                                proto::SetRowDisplayColumnsRequest {
                                    profile_name: profile.clone(),
                                    table_name: table.clone(),
                                    row_display_columns: columns,
                                    expected_table_revision: revision.get(),
                                },
                            )?)
                            .await?
                            .into_inner();
                        anyhow::ensure!(response.success, "Server refused row display setting");
                        response.table_revision
                    }
                    TableSetting::Presentation { revision, columns } => {
                        let details = context.grpc.get_profile_details(profile.clone()).await
                            .and_then(crate::table_scope::validate_profile_details)?;
                        let detail = details.tables.iter().find(|entry| entry.name == *table)
                            .context("Table not found")?;
                        for column in detail.columns.iter().filter(|column| column.child_reference.is_some()) {
                            let behavior = detail.column_behaviors.get(&column.name)
                                .context("Missing child reference column behavior")?;
                            anyhow::ensure!(columns.iter().any(|entry| entry.column_id == behavior.column_id),
                                "Include child reference '{}' (column ID {}) in the presentation order",
                                column.name, behavior.column_id);
                        }
                        let response = client
                            .set_column_presentation(authenticated_request(
                                Some(&token),
                                proto::SetColumnPresentationRequest {
                                    profile_name: profile.clone(),
                                    table_name: table.clone(),
                                    columns,
                                    expected_table_revision: revision.get(),
                                },
                            )?)
                            .await?
                            .into_inner();
                        anyhow::ensure!(response.success, "Server refused column presentation");
                        response.table_revision
                    }
                    TableSetting::FormVisibility { revision, column_id, hidden_from_forms } => {
                        let response = client
                            .set_column_form_visibility(authenticated_request(
                                Some(&token),
                                proto::SetColumnFormVisibilityRequest {
                                    profile_name: profile.clone(),
                                    table_name: table.clone(),
                                    column_id,
                                    hidden_from_forms,
                                    expected_table_revision: revision.get(),
                                },
                            )?)
                            .await?
                            .into_inner();
                        anyhow::ensure!(response.success, "Server refused form visibility setting");
                        response.table_revision
                    }
                };
                Ok(format!(
                    "Saved {profile}.{table} at revision {revision}. Reopen affected forms to load the new settings."
                ))
            }
            Self::Errors => {
                let mut auth =
                    crate::services::auth::AuthClient::with_channel(context.grpc.channel.clone())
                        .await?;
                match args {
                    [operation, rest @ ..] if operation == "list" && rest.len() <= 1 => {
                        let offset = rest
                            .first()
                            .map(|value| value.parse::<u64>())
                            .transpose()?
                            .unwrap_or(0);
                        let response = auth
                            .list_internal_errors(
                                &token,
                                common::proto::kompress::auth::ListInternalErrorsRequest {
                                    offset,
                                    limit: 20,
                                    ..Default::default()
                                },
                            )
                            .await?;
                        Ok(format!(
                            "{} errors; offset {}\n{}",
                            response.total_count,
                            offset,
                            response
                                .errors
                                .iter()
                                .map(|error| format!(
                                    "{} {} {}",
                                    error.reference_id, error.username, error.grpc_method
                                ))
                                .collect::<Vec<_>>()
                                .join("\n")
                        ))
                    }
                    [reference] => {
                        let reference = uuid::Uuid::parse_str(reference)?.to_string();
                        let error = auth.get_internal_error(&token, reference).await?;
                        Ok(format!(
                            "{}\n{}\n{}",
                            error.reference_id, error.grpc_method, error.detail
                        ))
                    }
                    _ => bail!("Usage: errors UUID | errors list [OFFSET]"),
                }
            }
            Self::ErrorAccess => {
                let [role, operation, rest @ ..] = args else {
                    bail!("Usage: error-access ROLE deny|allow [UUID]")
                };
                anyhow::ensure!(rest.len() <= 1, "Expected at most one UUID");
                let deny = match operation.as_str() {
                    "deny" => true,
                    "allow" => false,
                    _ => bail!("Expected deny or allow"),
                };
                let object = diagnostic_object(rest.first())?;
                let mut auth =
                    crate::services::auth::AuthClient::with_channel(context.grpc.channel.clone())
                        .await?;
                if deny {
                    auth.grant_permission(&token, role.clone(), object, "deny_read".into())
                        .await?;
                } else {
                    auth.revoke_permission(&token, role.clone(), object, "deny_read".into())
                        .await?;
                }
                Ok("Diagnostic restriction updated. Other inherited or global restrictions still apply.".into())
            }
        }
    }
}

enum TableSetting {
    Required {
        revision: TableRevision,
        column_id: i64,
        required: bool,
    },
    Display {
        revision: TableRevision,
        columns: Vec<String>,
    },
    Presentation {
        revision: TableRevision,
        columns: Vec<proto::ColumnPresentation>,
    },
    FormVisibility {
        revision: TableRevision,
        column_id: i64,
        hidden_from_forms: bool,
    },
}

impl TableSetting {
    fn parse(args: &[String]) -> Result<Self> {
        let [operation, revision, values @ ..] = args else {
            bail!("Expected operation and table revision")
        };
        let revision = TableRevision::try_from(positive_id(revision)?)?;
        Ok(match (operation.as_str(), values) {
            ("required", [column, required]) => Self::Required {
                revision,
                column_id: positive_id(column)?,
                required: required.parse().context("Expected true or false")?,
            },
            ("display", columns) => Self::Display {
                revision,
                columns: columns.to_vec(),
            },
            ("form-visibility", [column, hidden]) => Self::FormVisibility {
                revision,
                column_id: positive_id(column)?,
                hidden_from_forms: hidden.parse().context("Expected true or false")?,
            },
            ("presentation", columns) => Self::Presentation {
                revision,
                columns: columns
                    .iter()
                    .map(|column| {
                        let (id, alias) =
                            column.split_once('=').context("Expected COLUMN_ID=ALIAS")?;
                        anyhow::ensure!(!alias.trim().is_empty(), "Alias cannot be empty");
                        Ok(proto::ColumnPresentation {
                            column_id: positive_id(id)?,
                            alias: alias.into(),
                        })
                    })
                    .collect::<Result<_>>()?,
            },
            _ => bail!(
                "Expected required REVISION COLUMN_ID true|false, display REVISION [COLUMN...], presentation REVISION COLUMN_ID=ALIAS..., or form-visibility REVISION COLUMN_ID true|false"
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_reject_invalid_revisions_and_boolean_values() {
        for command in [
            "required 0 3 true",
            "required 2 -1 false",
            "required 2 3 yes",
            "display -1",
            "presentation 1 x=name",
            "presentation 1 3=",
            "form-visibility 1 3 yes",
        ] {
            assert!(
                TableSetting::parse(
                    &command
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                )
                .is_err()
            );
        }
        assert!(
            matches!(TableSetting::parse(&["display".into(), "2".into()]).unwrap(), TableSetting::Display { revision, columns } if revision.get() == 2 && columns.is_empty())
        );
        assert!(matches!(
            TableSetting::parse(&["form-visibility".into(), "2".into(), "3".into(), "true".into()]).unwrap(),
            TableSetting::FormVisibility { revision, column_id: 3, hidden_from_forms: true } if revision.get() == 2
        ));
    }
    #[test]
    fn diagnostic_restrictions_use_canonical_uuid_objects() {
        assert_eq!(
            diagnostic_object(Some(&"550E8400-E29B-41D4-A716-446655440000".into())).unwrap(),
            "diagnostics:internal-errors/550e8400-e29b-41d4-a716-446655440000"
        );
        assert!(diagnostic_object(Some(&"*".into())).is_err());
    }
}
