// client/src/main.rs
use client::run_ui;
use dotenvy::dotenv;
use anyhow::Result;
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    dotenv().ok();
    run_ui().await
}
