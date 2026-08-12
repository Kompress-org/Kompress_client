use common::proto::komp_ac::table_definition::profile_tree_response::Table;
use std::fmt;

const GLOBAL_DATA_PROFILE: &str = "__global";
const GLOBAL_PATH_COMPONENT: &str = "@global";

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
            Self::Global => GLOBAL_PATH_COMPONENT,
            Self::Profile(profile) => profile,
        }
    }

    pub fn from_path_component(component: &str) -> Self {
        if component == GLOBAL_PATH_COMPONENT {
            Self::Global
        } else {
            Self::Profile(component.to_string())
        }
    }

    pub(crate) fn server_profile_name(&self) -> String {
        match self {
            Self::Global => GLOBAL_DATA_PROFILE.to_string(),
            Self::Profile(profile) => profile.clone(),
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
