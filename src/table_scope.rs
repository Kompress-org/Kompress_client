use common::proto::komp_ac::table_definition::profile_tree_response::Table;
use std::fmt;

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
