use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::Result;

/// Keeps the active Add Table page in sync with the server: it loads the list
/// of column types and existing profile names, plus the link targets for
/// whichever profile the table will belong to.
///
/// The "effective" profile name drives relations — that is the profile typed
/// into the Profile-name field when creating a table for a new/other profile,
/// or the pre-selected profile otherwise. Picking an existing profile loads
/// its tables exactly as if it had been selected on the admin page.
pub async fn refresh_active_add_table_relations(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    router: &mut Router,
    command_message: &mut String,
) -> Result<bool> {
    let Page::AddTable(page) = &mut router.current else {
        return Ok(false);
    };

    // Read the live editor state without disturbing what the user is typing.
    let (column_types_loaded, profiles_loaded, effective_profile, global, relations_loaded_for) = {
        let data = page.editor.data_provider();
        (
            data.column_types_loaded,
            data.profiles_loaded,
            data.effective_profile_name(),
            data.is_global(),
            data.relations_loaded_for_profile.clone(),
        )
    };

    let needs_column_types = !column_types_loaded;
    let needs_profiles = !profiles_loaded;
    let relation_scope = format!(
        "{}:{effective_profile}",
        if global { "global" } else { "profile" }
    );
    let needs_relations = relations_loaded_for.as_deref() != Some(relation_scope.as_str());
    if !needs_column_types && !needs_profiles && !needs_relations {
        return Ok(false);
    }

    let column_types = if needs_column_types {
        match grpc_client.list_column_types().await {
            Ok(response) => match response.column_types.into_iter()
                .map(crate::pages::add_table::data::ColumnType::try_from)
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(types) => Some(types),
                Err(error) => {
                    *command_message = format!("Failed to load column types: {error}");
                    return Ok(false);
                }
            },
            Err(error) => {
                *command_message = format!("Failed to load column types: {}", error);
                return Ok(false);
            }
        }
    } else {
        None
    };

    // On first load, pull a fresh profile tree for both suggestions and links.
    if needs_profiles {
        match crate::table_scope::load_profile_tree(grpc_client).await {
            Ok(profile_tree) => app_state.profile_tree = profile_tree,
            Err(error) => {
                *command_message = format!("Failed to load profiles: {}", error);
                return Ok(false);
            }
        }
    }

    if let Some(column_types) = column_types {
        page.state_mut().available_column_types = column_types;
        page.state_mut().column_types_loaded = true;
    }

    if needs_profiles {
        page.state_mut().available_profiles = app_state
            .profile_tree
            .profiles
            .iter()
            .filter(|profile| profile.name != app_state.profile_tree.shared_profile_name)
            .map(|profile| profile.name.clone())
            .collect();
        page.state_mut().profiles_loaded = true;
    }

    if needs_relations {
        let existing = !global
            && app_state.profile_tree.profiles.iter().any(|profile| profile.name == effective_profile);
        page.state_mut().owner_rates.clear();
        if existing && let Ok(details) = grpc_client.get_profile_details(effective_profile.clone()).await {
            for table in details.tables {
                let rates = table.columns.into_iter().filter_map(|column| {
                    Some((column.name, column.exchange_rate?))
                }).collect::<Vec<_>>();
                if !rates.is_empty() { page.state_mut().owner_rates.insert(table.name, rates); }
            }
        }
        page.state_mut().profile_accounting_currency = if existing {
            match grpc_client.get_profile_accounting_currency(effective_profile.clone()).await {
                Ok(currency) => currency,
                Err(error) => {
                    *command_message = format!("Failed to load the accounting currency: {error}");
                    return Ok(false);
                }
            }
        } else {
            String::new()
        };
        let global_tables = match grpc_client
            .get_table_catalog(None)
            .await
            .and_then(crate::table_scope::validate_catalog)
        {
            Ok(catalog) => catalog
                .tables
                .into_iter()
                .map(|table| table.name)
                .collect::<Vec<_>>(),
            Err(error) => {
                *command_message = format!("Failed to load global tables: {}", error);
                return Ok(false);
            }
        };
        if global {
            page.state_mut().existing_profile_tables = app_state
                .profile_tree
                .profiles
                .iter()
                .flat_map(|profile| profile.tables.iter())
                .map(|table| table.name.clone())
                .chain(global_tables.iter().cloned())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            page.state_mut().set_available_relation_tables(global_tables);
        } else {
            match app_state
                .profile_tree
                .profiles
                .iter()
                .find(|profile| profile.name == effective_profile)
            {
                // Existing profile: its tables become available link targets,
                // and their names are reserved against duplicate table creation.
                Some(profile) => {
                    let table_names = profile
                        .tables
                        .iter()
                        .filter(|table| table.name != "ledger_accounts")
                        .map(|table| table.name.clone())
                        .collect::<Vec<_>>();
                    page.state_mut().existing_profile_tables = table_names.clone();
                    page.state_mut().set_available_relation_tables(table_names);
                }
                // New profiles can already link to the built-in global profile.
                None => {
                    page.state_mut().existing_profile_tables = global_tables.clone();
                    page.state_mut().set_available_relation_tables(global_tables);
                }
            }
        }
        page.state_mut().relations_loaded_for_profile = Some(relation_scope);
    }

    Ok(true)
}
