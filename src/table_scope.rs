use common::proto::komp_ac::table_definition::profile_tree_response::Table;
use std::fmt;

/// The profile the server stores shared tables in. It is spelled the same
/// everywhere — in paths, in requests, and in the profile name the server
/// reports for a table — so nothing has to translate between spellings.
const GLOBAL_DATA_PROFILE: &str = "__global";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TableScope {
    Global,
    Profile(String),
}

impl TableScope {
    pub fn from_selected_profile(profile: Option<&str>) -> Self {
        profile
            .filter(|profile| !profile.trim().is_empty())
            .map(|profile| Self::Profile(profile.to_string()))
            .unwrap_or(Self::Global)
    }

    pub fn catalog_profile_name(&self) -> Option<String> {
        match self {
            Self::Global => None,
            Self::Profile(profile) => Some(profile.clone()),
        }
    }

    pub fn path_component(&self) -> &str {
        match self {
            Self::Global => GLOBAL_DATA_PROFILE,
            Self::Profile(profile) => profile,
        }
    }

    pub fn from_path_component(component: &str) -> Self {
        if component == GLOBAL_DATA_PROFILE {
            Self::Global
        } else {
            Self::Profile(component.to_string())
        }
    }

    pub fn form_path(&self, table: &str) -> String {
        format!("{}/{}", self.path_component(), table)
    }
}

impl fmt::Display for TableScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Global => formatter.write_str("Global"),
            Self::Profile(profile) => formatter.write_str(profile),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TableCatalog {
    pub scope: TableScope,
    pub tables: Vec<Table>,
}
