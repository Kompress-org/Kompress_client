#![allow(clippy::uninlined_format_args)]

// client/src/main.rs
use anyhow::Result;
use client::run_ui;
#[cfg(feature = "ui-debug")]
use client::utils::debug_logger::UiDebugWriter;
use dotenvy::dotenv;
use std::env;

#[tokio::main]
async fn main() -> Result<()> {
    #[cfg(feature = "ui-debug")]
    {
        use std::sync::Once;
        static INIT_LOGGER: Once = Once::new();
        let debug_log_path = client::config::storage::ClientPaths::discover()?.ui_debug_log_file();

        INIT_LOGGER.call_once(move || {
            let writer = UiDebugWriter::new();
            let _ = tracing_subscriber::fmt()
                .with_max_level(tracing::Level::DEBUG)
                .with_target(true)
                .without_time()
                .with_writer(move || writer.clone())
                // Filter out noisy grpc/h2 internals
                // .with_env_filter("client=debug,tonic=info,h2=info,tower=info")
                .with_env_filter(
                    env::var("LOG_FILTER").unwrap_or_else(|_| "off,rtec=info".to_string()),
                )
                .try_init();

            client::utils::debug_logger::spawn_file_logger(debug_log_path);
        });
    }

    #[cfg(not(feature = "ui-debug"))]
    {
        if env::var("ENABLE_TRACING").is_ok() {
            let _ = tracing_subscriber::fmt::try_init();
        }
    }

    dotenv().ok();
    if !client::connection_management::prepare().await? {
        return Ok(());
    }
    loop {
        run_ui().await?;
        if !client::connection_management::take_switch_requested() {
            return Ok(());
        }
    }
}
