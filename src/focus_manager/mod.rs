// src/focus_manager/mod.rs

mod builder;
pub mod button_macro;
mod focusable;
mod intent;
mod manager;
mod query;
pub mod target;

pub use builder::PageFocusBuilder;
pub use focusable::Focusable;
pub use intent::*;
pub use manager::{FocusManagerExt, OverlayPayload};
pub use query::*;
pub use target::{FocusTarget, KeyMode, ModeHint, OverlayKind};
