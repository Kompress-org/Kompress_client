// src/action_handlers/palette.rs

use crate::modes::general::command_navigation::NavigationState;
use crate::state::app::state::AppState;
use tracing::debug;

pub struct PaletteHandler;

impl PaletteHandler {
    pub fn activate_find_file(state: &AppState, navigation_state: &mut NavigationState) {
        let all_table_paths: Vec<String> = if let Some(selected_profile) =
            state.selected_profile.as_ref()
        {
            state
                .profile_tree
                .profiles
                .iter()
                .find(|profile| &profile.name == selected_profile)
                .into_iter()
                .flat_map(|profile| {
                    profile
                        .tables
                        .iter()
                        .map(move |table| format!("{}/{}", profile.name, table.name))
                })
                .collect()
        } else {
            state
                .profile_tree
                .profiles
                .iter()
                .flat_map(|profile| {
                    profile
                        .tables
                        .iter()
                        .map(move |table| format!("{}/{}", profile.name, table.name))
                })
                .collect()
        };

        debug!(
            "PaletteHandler: activating with {} paths",
            all_table_paths.len()
        );
        navigation_state.activate_find_file(all_table_paths);
    }
}
