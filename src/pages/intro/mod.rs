// src/pages/intro/mod.rs

pub mod handler;
pub mod logic;
pub mod state;
pub mod ui;

pub use handler::{handle_intro_nav, handle_intro_table_input};
pub use logic::handle_continue_selected_profile;
pub use state::*;
pub use ui::render_intro;
