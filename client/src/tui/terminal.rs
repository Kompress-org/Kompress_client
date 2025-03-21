// src/tui/terminal.rs

pub mod core;
pub mod grpc_client;
pub mod commands;
pub mod events;

pub use core::TerminalCore;
pub use grpc_client::GrpcClient;
pub use commands::CommandHandler;
pub use events::EventHandler;
