use std::error::Error;
use std::io::{IsTerminal, stderr};
use std::path::PathBuf;

use backend::clients::{http_client, rpc};
use backend::server::{DEFAULT_ADDRESS, serve};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;

/// The environment variable with the address of an Ethereum node.
const RPC_VARIABLE: &str = "ETH_RPC_URL";
/// The environment variable with the address to listen on.
const ADDRESS_VARIABLE: &str = "LISTEN_ADDR";
/// The environment variable with the folder of the built page.
const STATIC_VARIABLE: &str = "STATIC_DIR";

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    init_logging();
    let rpc_url = rpc::url_or_default(std::env::var(RPC_VARIABLE).ok());
    let address = variable(ADDRESS_VARIABLE).unwrap_or_else(|| DEFAULT_ADDRESS.to_string());
    let static_dir = variable(STATIC_VARIABLE).map(PathBuf::from);
    serve(&address, http_client()?, rpc_url, static_dir).await?;
    Ok(())
}

/// An empty variable counts as not set.
fn variable(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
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
