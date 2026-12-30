use std::collections::{BTreeSet, HashMap};
use std::error::Error;

use backend::clients::{http_client, morpho, pendle};
use backend::config::MIN_DAYS;
use backend::domain::{LoanInfo, Offer};
use backend::matcher::{match_markets, select_markets, select_offers, token_addresses};
use backend::table::format_table;
use chrono::Utc;

const MIN_AVAILABLE_USD: f64 = 10_000.0;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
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
                LoanInfo::new(&state, decimals, prices.get(token).copied())
            }
            Err(error) => {
                eprintln!("Warning: could not load state of {id}: {error}");
                LoanInfo::default()
            }
        };
        offers.push(Offer { market, loan });
    }

    let loaded = offers.len();
    let offers = select_offers(offers, MIN_AVAILABLE_USD);
    println!(
        "{} markets with more than {MIN_DAYS} days left ({} hidden: less than ${MIN_AVAILABLE_USD} available to borrow)\n",
        offers.len(),
        loaded - offers.len()
    );
    print!("{}", format_table(&offers, &tokens, now));
    Ok(())
}
