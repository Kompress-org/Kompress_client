// src/pages/register/mod.rs

pub mod ui;
pub mod state;
pub mod logic;
pub mod suggestions;
pub mod outcome;

pub use ui::render_register;
pub use logic::*;
pub use state::*;
pub use outcome::RegisterOutcome;
