// src/focus_manager/mod.rs

pub mod target;
mod manager;
mod focusable;
mod intent;
mod query;

pub use target::{FocusTarget, OverlayKind, KeyMode, ModeHint};
pub use manager::{FocusManager, OverlayFocus};
pub use focusable::Focusable;
pub use intent::*;
pub use query::*;
