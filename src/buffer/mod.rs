// src/buffer/mod.rs

pub mod functions;
pub mod state;
pub mod ui;

pub use functions::*;
pub use state::{AppView, BufferState};
pub use ui::render_buffer_list;
