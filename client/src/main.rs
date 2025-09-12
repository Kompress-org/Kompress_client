// client/src/main.rs
use client::run_ui;
#[cfg(feature = "ui-debug")]
use client::utils::debug_logger::UiDebugWriter;
use dotenvy::dotenv;
use anyhow::Result;
use tracing_subscriber::EnvFilter;
use std::env;

#[tokio::main]
async fn main() -> Result<()> {
    #[cfg(feature = "ui-debug")]
    {
        use std::sync::Once;
        static INIT_LOGGER: Once = Once::new();

        INIT_LOGGER.call_once(|| {
            let writer = UiDebugWriter::new();
            let _ = tracing_subscriber::fmt()
                .with_max_level(tracing::Level::DEBUG)
                .with_target(false)
                .without_time()
                .with_writer(move || writer.clone())
                // Filter out noisy grpc/h2 internals
                .with_env_filter("client=debug,tonic=info,h2=info,tower=info")
                .try_init();

            client::utils::debug_logger::spawn_file_logger();
        });
    }

    #[cfg(not(feature = "ui-debug"))]
    {
        if env::var("ENABLE_TRACING").is_ok() {
            let _ = tracing_subscriber::fmt::try_init();
        }
    }

    dotenv().ok();
    run_ui().await
}
