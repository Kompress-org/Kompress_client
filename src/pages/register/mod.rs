// src/pages/register/mod.rs

pub mod logic;
pub mod outcome;
pub mod state;
pub mod suggestions;
pub mod ui;

pub use logic::*;
pub use outcome::RegisterOutcome;
pub use state::*;
pub use ui::render_register;
