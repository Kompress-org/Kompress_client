// src/focus_manager/mod.rs

mod target;
mod manager;
mod focusable;
mod intent;
mod query;

pub use target::{FocusTarget, OverlayKind};
pub use manager::{FocusManager, OverlayFocus};
pub use focusable::Focusable;
pub use intent::*;
pub use query::*;
