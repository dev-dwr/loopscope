use std::error::Error;
use std::io::{IsTerminal, stderr};

use backend::clients::http_client;
use backend::server::serve;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    init_logging();
    serve(http_client()?).await?;
    Ok(())
}

/// Logs go to stderr. `RUST_LOG` changes the level.
fn init_logging() {
    let filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy();
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(stderr)
        .with_ansi(stderr().is_terminal())
        .init();
}
