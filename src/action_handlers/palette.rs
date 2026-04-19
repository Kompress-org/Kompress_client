// src/action_handlers/palette.rs

use crate::modes::general::command_navigation::NavigationState;
use crate::state::app::state::AppState;
use common::proto::komp_ac::table_definition::profile_tree_response::Profile;
use std::collections::{BTreeSet, HashMap, HashSet};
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
                let scoped_paths = build_profile_paths(profile);
                debug!(
                    "PaletteHandler: activating with {} scoped paths for profile '{}'",
                    scoped_paths.len(),
                    selected_profile,
                );
                navigation_state.activate_find_file(scoped_paths);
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

fn build_profile_paths(profile: &Profile) -> Vec<String> {
    let table_names: HashSet<String> = profile.tables.iter().map(|table| table.name.clone()).collect();

    let mut dependents: HashMap<String, Vec<String>> = HashMap::new();
    for table in &profile.tables {
        for dependency in &table.depends_on {
            if table_names.contains(dependency) {
                dependents
                    .entry(dependency.clone())
                    .or_default()
                    .push(table.name.clone());
            }
        }
    }

    for children in dependents.values_mut() {
        children.sort();
        children.dedup();
    }

    let mut roots: Vec<String> = profile
        .tables
        .iter()
        .filter(|table| {
            table.depends_on.is_empty()
                || !table
                    .depends_on
                    .iter()
                    .any(|dependency| table_names.contains(dependency))
        })
        .map(|table| table.name.clone())
        .collect();
    roots.sort();
    roots.dedup();

    let mut all_paths = BTreeSet::new();
    let mut visited_tables = HashSet::new();

    for root in &roots {
        let mut stack = HashSet::new();
        collect_paths(root, &dependents, &mut stack, &mut visited_tables, &mut all_paths);
    }

    for table in &profile.tables {
        if !visited_tables.contains(&table.name) {
            all_paths.insert(table.name.clone());
        }
    }

    all_paths.into_iter().collect()
}

fn collect_paths(
    current_path: &str,
    dependents: &HashMap<String, Vec<String>>,
    stack: &mut HashSet<String>,
    visited_tables: &mut HashSet<String>,
    all_paths: &mut BTreeSet<String>,
) {
    let current_table = current_path
        .rsplit('/')
        .next()
        .unwrap_or(current_path)
        .to_string();

    if !stack.insert(current_table.clone()) {
        all_paths.insert(current_path.to_string());
        return;
    }

    visited_tables.insert(current_table.clone());
    all_paths.insert(current_path.to_string());

    if let Some(children) = dependents.get(&current_table) {
        for child in children {
            let next_path = format!("{}/{}", current_path, child);
            collect_paths(&next_path, dependents, stack, visited_tables, all_paths);
        }
    }

    stack.remove(&current_table);
}
