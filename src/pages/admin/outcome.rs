// src/pages/admin/outcome.rs

// TODO movement decoupling needed
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminOutcome {
    /// Move focus within the UI only
    FocusChanged(String),

    /// Select or activate profile
    ProfileSelected {
        profile_name: String,
    },

    /// Select or activate table
    TableSelected {
        profile_name: String,
        table_name: String,
    },

    /// Show dialog: no profile selected when trying to select table
    ShowTableNeedsProfileDialog,

    /// Route intent, meaning the admin requested sub‑screens
    NavigateToAddTable {
        profile_name: String,
    },
    NavigateToAddTable2 {
        profile_name: String,
    },
    NavigateToAddLogic {
        profile_name: String,
        table_name: String,
    },

    /// No operation
    None,
}
