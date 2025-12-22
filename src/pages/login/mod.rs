// src/pages/login/mod.rs

pub mod state;
pub mod ui;
pub mod logic;
pub mod event;
pub mod outcome;

pub use state::*;
pub use ui::render_login;
pub use logic::*;
pub use event::*;
pub use outcome::LoginOutcome;
