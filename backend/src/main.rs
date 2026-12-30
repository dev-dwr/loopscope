use std::collections::{BTreeSet, HashMap};
use std::error::Error;

use backend::calc::{debt, drop_to_liquidation, ltv};
use backend::clients::{http_client, morpho, pendle};
use backend::domain::{LoanInfo, Offer};
use backend::matcher::{match_markets, select_markets, select_offers, token_addresses};
use backend::table::format_table;
use chrono::Utc;

/// Markets need more than this many days left to be shown.
const MIN_DAYS: u32 = 1;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((amount_usd, leverage)) = parse_args(&args) else {
        stop("Usage: cargo run <amount_usd> <leverage>");
    };
    let loan_usd = debt(amount_usd, leverage).unwrap_or_else(|error| stop(&error.to_string()));
    let my_ltv = ltv(leverage)?;

    let http = http_client()?;
    let morpho_markets = morpho::load_markets(&http).await?;
    let pendle_markets = pendle::load_markets(&http).await?;

    let matches = match_markets(morpho_markets, pendle_markets);

    let now = Utc::now();
    let markets = select_markets(matches, now, MIN_DAYS);

    let mut tokens = HashMap::new();
    for address in token_addresses(&markets) {
        match morpho::load_token(&http, &address).await {
            Ok(token) => {
                tokens.insert(address, token);
            }
            Err(error) => eprintln!("Warning: could not load token {address}: {error}"),
        }
    }

    let mut prices = HashMap::new();
    let loan_tokens: BTreeSet<&String> = markets.iter().map(|m| &m.morpho.loan_token).collect();
    for address in loan_tokens {
        match morpho::load_price(&http, address).await {
            Ok(Some(price)) => {
                prices.insert(address.clone(), price);
            }
            Ok(None) => eprintln!("Warning: Morpho has no price for token {address}"),
            Err(error) => eprintln!("Warning: could not load price of {address}: {error}"),
        }
    }

    let mut offers = Vec::new();
    for market in markets {
        let id = &market.morpho.market_id;
        let loan = match morpho::load_state(&http, id).await {
            Ok(state) => {
                let token = &market.morpho.loan_token;
                let decimals = tokens.get(token).map(|t| t.decimals);
                LoanInfo::new(&state, decimals, prices.get(token).copied(), loan_usd)
            }
            Err(error) => {
                eprintln!("Warning: could not load state of {id}: {error}");
                LoanInfo::default()
            }
        };
        let drop_to_liquidation = drop_to_liquidation(my_ltv, market.morpho.max_ltv).ok();
        offers.push(Offer {
            market,
            loan,
            drop_to_liquidation,
        });
    }

    let selection = select_offers(offers, loan_usd);
    println!("Amount: ${amount_usd}, leverage: {leverage}x, loan: ${loan_usd}");
    println!(
        "{} markets with more than {MIN_DAYS} days left",
        selection.offers.len()
    );
    println!(
        "Hidden: {} leverage too high, {} loan bigger than available\n",
        selection.leverage_too_high, selection.loan_too_big
    );
    print!("{}", format_table(&selection.offers, &tokens, now));
    Ok(())
}

/// The amount and the leverage, or `None` unless there are exactly two numbers.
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
