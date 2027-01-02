use std::error::Error;
use std::io::{IsTerminal, stderr};
use std::path::PathBuf;
use std::process::exit;

use backend::clients::{http_client, rpc};
use backend::server::{DEFAULT_ADDRESS, serve};
use tracing::info;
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
    tokio::select! {
        result = serve(&address, http_client()?, rpc_url, static_dir) => result?,
        result = stop_signal() => {
            result?;
            info!("Stopping");
            // Do not wait for a running scan: it can take a minute.
            exit(0);
        }
    }
    Ok(())
}

/// Waits for Ctrl+C (SIGINT) or `docker stop` (SIGTERM). In a container the server
/// is process 1, and Linux ignores these signals there unless the program handles them.
#[cfg(unix)]
async fn stop_signal() -> std::io::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        _ = interrupt.recv() => {}
        _ = terminate.recv() => {}
    }
    Ok(())
}

/// Waits for Ctrl+C.
#[cfg(not(unix))]
async fn stop_signal() -> std::io::Result<()> {
    tokio::signal::ctrl_c().await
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
