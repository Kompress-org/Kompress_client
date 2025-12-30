// src/pages/mod.rs

pub mod intro;
pub mod login;
pub mod register;
pub mod forms;
pub mod admin;
pub mod admin_panel;
pub mod router;
pub mod navigation;

pub use router::{Page, Router};
