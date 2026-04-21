// src/pages/admin/mod.rs

pub mod admin; // full admin panel
pub mod main; // non-admin

pub use admin::{AdminFocus, AdminState};
pub use main::NonAdminState;
