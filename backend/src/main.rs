use std::error::Error;
use std::io::{IsTerminal, stderr};

use backend::calc::debt;
use backend::clients::http_client;
use backend::scanner::{MIN_DAYS, scan};
use backend::table::format_table;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    init_logging();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((amount_usd, leverage)) = parse_args(&args) else {
        stop("Usage: cargo run <amount_usd> <leverage>");
    };
    if amount_usd <= 0.0 {
        stop(&format!("amount must be above 0, got {amount_usd}"));
    }
    if leverage < 1.0 {
        stop(&format!("leverage must be 1 or more, got {leverage}"));
    }
    let loan_usd = debt(amount_usd, leverage);

    let http = http_client()?;
    let result = scan(&http, amount_usd, leverage).await?;

    println!("Amount: ${amount_usd}, leverage: {leverage}x, loan: ${loan_usd}");
    println!(
        "{} markets with more than {MIN_DAYS} days left",
        result.offers.len()
    );
    println!(
        "Hidden: {} leverage too high, {} loan bigger than available, {} liquidated at the oracle price\n",
        result.hidden.leverage_too_high, result.hidden.loan_too_big, result.hidden.liquidated
    );
    print!(
        "{}",
        format_table(
            &result.offers,
            &result.tokens,
            result.now,
            amount_usd,
            loan_usd
        )
    );
    println!(
        "\nBefore gas. Uses today's rates and prices, except the rate in the average columns."
    );
    Ok(())
}

/// Logs go to stderr, so stdout has only the table. `RUST_LOG` changes the level.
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

/// The amount and the leverage, or `None` unless there are exactly two finite numbers.
fn parse_args(args: &[String]) -> Option<(f64, f64)> {
    let [amount_usd, leverage] = args else {
        return None;
    };
    let number = |text: &String| text.parse().ok().filter(|n: &f64| n.is_finite());
    Some((number(amount_usd)?, number(leverage)?))
}

fn stop(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}
