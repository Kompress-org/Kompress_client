// src/client/components/mod.rs
pub mod form;
pub mod preview_card;
pub mod command_line;
pub mod status_line;

pub use command_line::render_command_line;
pub use form::render_form;
pub use preview_card::render_preview_card;
pub use status_line::render_status_line;
