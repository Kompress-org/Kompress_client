// src/sidebar/mod.rs

pub mod logic;
pub mod ui;

pub use logic::toggle_sidebar;
pub use ui::{calculate_sidebar_layout, render_sidebar};
