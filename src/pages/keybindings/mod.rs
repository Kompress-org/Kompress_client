// src/pages/keybindings/mod.rs

pub mod report;
pub mod state;
pub mod ui;

pub use report::KeybindingsReport;
pub use state::{KEYBINDINGS_SECTION, KeybindingsPageState};
pub use ui::render_keybindings;
