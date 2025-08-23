// src/dialog/mod.rs

pub mod ui;
pub mod logic;
pub mod state;
pub mod functions;

pub use ui::render_dialog;
pub use logic::handle_dialog_event;
pub use state::DialogState;
