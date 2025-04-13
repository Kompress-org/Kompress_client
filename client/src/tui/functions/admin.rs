use crate::state::app::state::AppState;

pub fn handle_admin_selection(app_state: &mut AppState) {
    let profiles = &app_state.profile_tree.profiles;
    if !profiles.is_empty() && app_state.general.selected_item < profiles.len() {
        app_state.selected_profile = Some(profiles[app_state.general.selected_item].name.clone());
    }
}
