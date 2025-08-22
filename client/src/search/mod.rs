// src/search/mod.rs

pub mod state;
pub mod ui;
pub mod event;
pub mod grpc;

pub use ui::*;
pub use grpc::SearchGrpc;
