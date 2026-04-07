// src/dialog/mod.rs

pub mod functions;
pub mod state;
pub mod ui;

pub use state::{DialogResult, DialogState};
pub use ui::render_dialog;
