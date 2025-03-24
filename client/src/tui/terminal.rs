// src/tui/terminal.rs

pub mod core;
pub mod grpc_client;
pub mod event_reader;

pub use core::TerminalCore;
pub use grpc_client::GrpcClient;
pub use event_reader::EventReader;
