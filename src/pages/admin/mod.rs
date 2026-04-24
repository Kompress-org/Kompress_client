// src/pages/admin/mod.rs

#[allow(clippy::module_inception)]
pub mod admin; // full admin panel
pub mod main; // non-admin

pub use admin::{AdminFocus, AdminState};
pub use main::NonAdminState;
