// src/components/handlers.rs
pub mod form;
pub mod command_line;
pub mod status_line;
pub mod canvas;
pub mod sidebar;
pub mod background;
pub mod intro;
pub mod admin_panel;

pub use command_line::render_command_line;
pub use form::*;
pub use status_line::render_status_line;
pub use canvas::*;
pub use sidebar::*;
pub use background::*;
pub use intro::*;
pub use admin_panel::*;
