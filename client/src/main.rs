// client/src/main.rs
use client::run_ui;
use dotenvy::dotenv;
use anyhow::Result;
use tracing_subscriber;
use std::env;

#[tokio::main]
async fn main() -> Result<()> {
    if env::var("ENABLE_TRACING").is_ok() {
        tracing_subscriber::fmt::init();
    }

    dotenv().ok();
    run_ui().await
}
