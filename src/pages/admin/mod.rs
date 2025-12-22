// src/pages/admin/mod.rs

pub mod main;   // non-admin
pub mod admin;  // full admin panel
pub mod outcome;
pub use outcome::AdminOutcome;

pub use main::NonAdminState;
pub use admin::{AdminState, AdminFocus};
