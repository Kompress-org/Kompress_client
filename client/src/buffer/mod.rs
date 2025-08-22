// src/buffer/mod.rs

pub mod state;
pub mod functions;
pub mod ui;
pub mod logic;

pub use state::{AppView, BufferState};
pub use functions::*;
pub use ui::render_buffer_list;
pub use logic::toggle_buffer_list;
