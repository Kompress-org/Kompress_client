// src/focus_manager/mod.rs

pub mod target;
mod manager;
mod focusable;
mod intent;
mod query;
mod builder;
pub mod button_macro;

pub use target::{FocusTarget, OverlayKind, KeyMode, ModeHint};
pub use manager::{FocusManager, OverlayFocus};
pub use focusable::Focusable;
pub use intent::*;
pub use query::*;
pub use builder::{PageFocusBuilder, form_page, menu_page};
