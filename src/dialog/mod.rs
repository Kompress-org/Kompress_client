// src/dialog/mod.rs

pub mod functions;
pub mod logic;
pub mod state;
pub mod ui;

pub use logic::handle_dialog_input;
pub use state::{DialogResult, DialogState};
pub use ui::render_dialog;
