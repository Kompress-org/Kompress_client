use crate::state::app::state::AppState;
use crate::state::pages::admin::AdminState;

pub fn handle_admin_selection(app_state: &mut AppState, admin_state: &AdminState) {
    let profiles = &app_state.profile_tree.profiles;
    if !profiles.is_empty() && app_state.general.selected_item < profiles.len() {
        app_state.selected_profile = Some(profiles[app_state.general.selected_item].name.clone());
    }
}
