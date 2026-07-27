// src/config/storage.rs

pub mod paths;
#[allow(clippy::module_inception)]
pub mod storage;

pub use paths::*;
pub use storage::*;
