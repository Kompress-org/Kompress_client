use common::proto::kompress::table_definition::profile_tree_response::Table;
use std::fmt;

/// System tables belong to the modules; the dynamic ones are the user's own.
pub fn is_system_table(table: &Table) -> bool {
    use common::proto::kompress::table_definition::ManagedTableKind;
    table.table_kind != i32::from(ManagedTableKind::Dynamic)
}

pub fn is_locked_system_table(table: &Table) -> bool {
    use common::proto::kompress::table_definition::ManagedTableKind;
    table.table_kind == i32::from(ManagedTableKind::SystemLocked)
}

fn validate_table_kind(value: i32) -> anyhow::Result<()> {
    use common::proto::kompress::table_definition::ManagedTableKind;
    match ManagedTableKind::try_from(value) {
        Ok(ManagedTableKind::Dynamic
        | ManagedTableKind::SystemEditable
        | ManagedTableKind::SystemLocked) => Ok(()),
        _ => anyhow::bail!("Invalid managed table kind: {value}"),
    }
}

pub fn validate_catalog(
    catalog: common::proto::kompress::table_definition::GetTableCatalogResponse,
) -> anyhow::Result<common::proto::kompress::table_definition::GetTableCatalogResponse> {
    for table in &catalog.tables {
        validate_table_kind(table.table_kind)?;
    }
    Ok(catalog)
}

pub fn validate_profile_details(
    details: common::proto::kompress::table_definition::GetProfileDetailsResponse,
) -> anyhow::Result<common::proto::kompress::table_definition::GetProfileDetailsResponse> {
    for table in &details.tables {
        validate_table_kind(table.table_kind)?;
    }
    Ok(details)
}

pub async fn load_profile_tree(
    grpc: &mut crate::services::grpc_client::GrpcClient,
) -> anyhow::Result<common::proto::kompress::table_definition::ProfileTreeResponse> {
    let mut tree = grpc.get_profile_tree().await?;
    for profile in &tree.profiles {
        for table in &profile.tables {
            validate_table_kind(table.table_kind)?;
        }
    }
    let catalog = validate_catalog(grpc.get_table_catalog(None).await?)?;
    tree.profiles.insert(
        0,
        common::proto::kompress::table_definition::profile_tree_response::Profile {
            name: tree.shared_profile_name.clone(),
            tables: catalog.tables,
        },
    );
    Ok(tree)
}

/// A profile name, in the one spelling the server, the paths and the config
/// file all use. The client never composes one: every name it holds came from
/// the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableScope(String);

impl TableScope {
    /// The profile to browse. With none selected that is the shared profile,
    /// whose name the profile tree reports — the client does not know it.
    pub fn from_selected_profile(profile: Option<&str>, shared_profile: &str) -> Self {
        profile
            .map(str::trim)
            .filter(|profile| !profile.is_empty())
            .map_or_else(
                || Self(shared_profile.to_string()),
                |profile| Self(profile.to_string()),
            )
    }

    pub fn from_path_component(component: &str) -> Self {
        Self(component.to_string())
    }

    pub fn profile_name(&self) -> &str {
        &self.0
    }

    pub fn catalog_profile_name(&self, shared_profile: &str) -> Option<String> {
        (self.0 != shared_profile).then(|| self.0.clone())
    }

    pub fn form_path(&self, table: &str) -> String {
        format!("{}/{}", self.0, table)
    }
}

impl fmt::Display for TableScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug)]
pub struct TableCatalog {
    pub scope: TableScope,
    pub tables: Vec<Table>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_rejects_invalid_table_kinds() {
        use common::proto::kompress::table_definition::{
            GetProfileDetailsResponse, GetTableCatalogResponse, TableDetail,
        };
        for value in [0, -1, 4, 999] {
            assert!(
                validate_catalog(GetTableCatalogResponse {
                    tables: vec![Table {
                        table_kind: value,
                        ..Default::default()
                    }],
                })
                .is_err()
            );
            assert!(
                validate_profile_details(GetProfileDetailsResponse {
                    tables: vec![TableDetail {
                        table_kind: value,
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .is_err()
            );
        }
    }

    #[test]
    fn metadata_preserves_valid_table_kinds() {
        use common::proto::kompress::table_definition::{
            GetProfileDetailsResponse, GetTableCatalogResponse, ManagedTableKind, TableDetail,
        };
        for kind in [
            ManagedTableKind::Dynamic,
            ManagedTableKind::SystemEditable,
            ManagedTableKind::SystemLocked,
        ] {
            let catalog = GetTableCatalogResponse {
                tables: vec![Table {
                    name: "invoices".into(),
                    table_kind: kind.into(),
                    ..Default::default()
                }],
            };
            assert_eq!(validate_catalog(catalog.clone()).unwrap(), catalog);
            let details = GetProfileDetailsResponse {
                tables: vec![TableDetail {
                    name: "invoices".into(),
                    table_kind: kind.into(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            assert_eq!(validate_profile_details(details.clone()).unwrap(), details);
        }
    }

    #[test]
    fn shared_scope_uses_the_global_only_catalog_request() {
        let scope = TableScope::from_selected_profile(None, "server-owned-global");

        assert_eq!(scope.profile_name(), "server-owned-global");
        assert_eq!(scope.catalog_profile_name("server-owned-global"), None);
    }

    #[test]
    fn selected_profile_uses_a_named_catalog_request() {
        let scope = TableScope::from_selected_profile(Some("books"), "server-owned-global");

        assert_eq!(
            scope.catalog_profile_name("server-owned-global"),
            Some("books".to_string())
        );
    }
}
