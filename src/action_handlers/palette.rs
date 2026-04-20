// src/action_handlers/palette.rs

use crate::modes::general::command_navigation::NavigationState;
use crate::modes::general::command_navigation::TableDependencyGraph;
use crate::state::app::state::AppState;
use tracing::debug;

pub struct PaletteHandler;

impl PaletteHandler {
    pub fn activate_find_file(state: &AppState, navigation_state: &mut NavigationState) {
        if let Some(selected_profile) = state.selected_profile.as_ref() {
            if let Some(profile) = state
                .profile_tree
                .profiles
                .iter()
                .find(|profile| &profile.name == selected_profile)
            {
                let mut scoped_tree = state.profile_tree.clone();
                scoped_tree.profiles = vec![profile.clone()];

                let graph = TableDependencyGraph::from_profile_tree(&scoped_tree);
                debug!(
                    "PaletteHandler: activating table tree for profile '{}'",
                    selected_profile
                );
                navigation_state.activate_table_tree(graph);
                return;
            }
        }

        let all_table_paths: Vec<String> = state
            .profile_tree
            .profiles
            .iter()
            .flat_map(|profile| {
                profile
                    .tables
                    .iter()
                    .map(move |table| format!("{}/{}", profile.name, table.name))
            })
            .collect();

        debug!(
            "PaletteHandler: activating with {} paths",
            all_table_paths.len()
        );
        navigation_state.activate_find_file(all_table_paths);
    }
}
