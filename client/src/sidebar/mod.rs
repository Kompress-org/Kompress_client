// src/sidebar/mod.rs

pub mod ui;
pub mod logic;

pub use ui::{calculate_sidebar_layout, render_sidebar};
pub use logic::toggle_sidebar;
