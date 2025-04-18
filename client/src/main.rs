// client/src/main.rs
use client::run_ui;
use dotenvy::dotenv;
use anyhow::{anyhow, Result};

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    run_ui().await
}
