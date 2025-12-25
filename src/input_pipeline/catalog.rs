// src/input_pipeline/catalog.rs

pub const GLOBAL_ACTIONS: &[&str] = &[
    "toggle_sidebar",
    "toggle_buffer_list",
    "open_search",
    "find_file_palette_toggle",
];

pub const BUFFER_ACTIONS: &[&str] = &[
    "next_buffer",
    "previous_buffer",
    "close_buffer",
];

pub const CORE_ACTIONS: &[&str] = &[
    "save",
    "force_quit",
    "save_and_quit",
    "revert",
];

pub const COMMAND_ACTIONS: &[&str] = &[
    "enter_command_mode",
    "exit_command_mode",
    "command_execute",
    "command_backspace",
];

pub const NAVIGATION_ACTIONS: &[&str] = &[
    "nav_up", "nav_down", "nav_left", "nav_right",
    "nav_next", "nav_prev", "nav_select", "nav_esc",
];

pub const CANVAS_ACTIONS: &[&str] = &[
    "nav_up", "nav_down", "nav_left", "nav_right",
    "nav_next", "nav_prev", "nav_select", "nav_esc",
    "save", "revert", "delete_char", "backspace",
];

pub fn is_valid_action(action: &str) -> bool {
    GLOBAL_ACTIONS.contains(&action) ||
    BUFFER_ACTIONS.contains(&action) ||
    CORE_ACTIONS.contains(&action) ||
    COMMAND_ACTIONS.contains(&action) ||
    CANVAS_ACTIONS.contains(&action)
}
