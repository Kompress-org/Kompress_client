// src/search/mod.rs

pub mod event;
pub mod grpc;
pub mod state;
pub mod ui;

pub use grpc::SearchGrpc;
pub use ui::*;
