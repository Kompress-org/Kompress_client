// src/focus_manager/mod.rs

mod target;
mod manager;
mod focusable;
mod intent;

pub use target::FocusTarget;
pub use manager::FocusManager;
pub use focusable::Focusable;
pub use intent::*;
