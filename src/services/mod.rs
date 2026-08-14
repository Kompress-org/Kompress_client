// services/mod.rs

pub mod auth;
pub mod grpc_client;
pub mod ui_service;

pub use auth::*;
pub use grpc_client::*;
pub use ui_service::*;

const DEFAULT_GRPC_ENDPOINT: &str = "http://[::1]:50051";

fn grpc_endpoint() -> String {
    std::env::var("GRPC_ENDPOINT").unwrap_or_else(|_| DEFAULT_GRPC_ENDPOINT.to_string())
}
