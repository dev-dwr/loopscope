//! Runs the whole scan: loads the markets, matches and filters them, and adds the numbers.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use tracing::{info, warn};

use crate::calc::{
    debt, debt_at_expiry, drop_to_liquidation, entry_cost, ltv, oracle_price, raw_amount, real_ltv,
};
use crate::clients::{ApiError, morpho, pendle};
use crate::domain::{AverageRate, LoanInfo, MatchedMarket, Offer, Token, exact_days_left};
use crate::matcher::{
    hide_liquidated, match_markets, select_markets, select_offers, sort_by_profit, token_addresses,
};

/// Markets need more than this many days left to be shown.
pub const MIN_DAYS: u32 = 1;

/// The offers to show, highest profit first, and what is needed to print them.
#[derive(Debug)]
pub struct Scan {
    pub offers: Vec<Offer>,
    /// By address.
    pub tokens: HashMap<String, Token>,
    pub hidden: Hidden,
    /// The time that the days left were counted from.
    pub now: DateTime<Utc>,
}

/// How many offers were hidden for each reason.
#[derive(Debug)]
pub struct Hidden {
    pub leverage_too_high: usize,
    pub loan_too_big: usize,
    /// Liquidated at the oracle price.
    pub liquidated: usize,
}

/// Fails only if a market list can't be loaded. Other missing values stay unknown.
pub async fn scan(
    http: &reqwest::Client,
    amount_usd: f64,
    leverage: f64,
) -> Result<Scan, ApiError> {
    let loan_usd = debt(amount_usd, leverage);
    let my_ltv = ltv(leverage);

    let matches = load_matches(http).await?;
    let now = Utc::now();
    let markets = select_markets(matches, now, MIN_DAYS);

    info!("Loading tokens, rates and prices");
    let tokens = load_tokens(http, token_addresses(&markets)).await;
    let prices = load_loan_prices(http, &markets).await;
    let offers = load_offers(http, markets, &tokens, &prices, now, loan_usd, my_ltv).await;

    let mut selection = select_offers(offers, loan_usd);
    // The simple drop was only for the check above. The real one needs a quote.
    for offer in &mut selection.offers {
        offer.drop_to_liquidation = None;
    }
    add_swaps(http, &mut selection.offers, &tokens, amount_usd, loan_usd).await;
    let liquidated = hide_liquidated(&mut selection.offers);
    add_average_rates(http, &mut selection.offers, &tokens).await;
    sort_by_profit(&mut selection.offers, amount_usd);

    Ok(Scan {
        offers: selection.offers,
        tokens,
        hidden: Hidden {
            leverage_too_high: selection.leverage_too_high,
            loan_too_big: selection.loan_too_big,
            liquidated,
        },
        now,
    })
}

/// Loads the markets of both APIs and joins them.
async fn load_matches(http: &reqwest::Client) -> Result<Vec<MatchedMarket>, ApiError> {
    info!("Loading markets");
    let morpho_markets = morpho::load_markets(http).await?;
    let pendle_markets = pendle::load_markets(http).await?;

    Ok(match_markets(morpho_markets, pendle_markets))
}

/// Loads tokens from Morpho, and the ones it can't give me from Pendle's token list.
async fn load_tokens(
    http: &reqwest::Client,
    addresses: BTreeSet<String>,
) -> HashMap<String, Token> {
    let mut tokens = HashMap::new();
    let mut missing = Vec::new();
    for address in addresses {
        match morpho::load_token(http, &address).await {
            Ok(token) => {
                tokens.insert(address, token);
            }
            Err(error) => missing.push((address, error)),
        }
    }
    if missing.is_empty() {
        return tokens;
    }

    let mut pendle_tokens = pendle::load_tokens(http).await.unwrap_or_else(|error| {
        warn!("Could not load Pendle's token list: {error}");
        HashMap::new()
    });
    for (address, error) in missing {
        match pendle_tokens.remove(&address) {
            Some(token) => {
                tokens.insert(address, token);
            }
            None => warn!("Could not load token {address}: {error}"),
        }
    }
    tokens
}

/// Loads the USD price of every loan token. What can't be loaded is left out.
async fn load_loan_prices(
    http: &reqwest::Client,
    markets: &[MatchedMarket],
) -> HashMap<String, f64> {
    let mut prices = HashMap::new();
    let loan_tokens: BTreeSet<&String> = markets.iter().map(|m| &m.morpho.loan_token).collect();
    for address in loan_tokens {
        match morpho::load_price(http, address).await {
            Ok(Some(price)) => {
                prices.insert(address.clone(), price);
            }
            Ok(None) => warn!("Morpho has no price for token {address}"),
            Err(error) => warn!("Could not load price of {address}: {error}"),
        }
    }
    prices
}

/// Loads the state of every market and makes an offer from it, without the swaps
/// and the average rate.
async fn load_offers(
    http: &reqwest::Client,
    markets: Vec<MatchedMarket>,
    tokens: &HashMap<String, Token>,
    prices: &HashMap<String, f64>,
    now: DateTime<Utc>,
    loan_usd: f64,
    my_ltv: f64,
) -> Vec<Offer> {
    let mut offers = Vec::new();
    for market in markets {
        let id = &market.morpho.market_id;
        let loan = match morpho::load_state(http, id).await {
            Ok(state) => {
                let token = &market.morpho.loan_token;
                let decimals = tokens.get(token).map(|t| t.decimals);
                LoanInfo::new(&state, decimals, prices.get(token).copied(), loan_usd)
            }
            Err(error) => {
                warn!("Could not load state of {id}: {error}");
                LoanInfo::default()
            }
        };
        let drop_to_liquidation = drop_to_liquidation(my_ltv, market.morpho.max_ltv);
        let days = exact_days_left(market.pendle.expiry, now);
        let debt_at_expiry = loan
            .apy_after_loan
            .map(|apy| debt_at_expiry(loan_usd, apy, days));
        offers.push(Offer {
            market,
            loan,
            drop_to_liquidation: Some(drop_to_liquidation),
            entry_cost: None,
            exit_value: None,
            debt_at_expiry,
            average_rate: None,
        });
    }
    offers
}

/// Quotes the swaps into the PT and out of its payout, one at a time.
/// Also sets the real drop to liquidation. Only for offers with a positive spread.
/// What can't be loaded stays unknown.
async fn add_swaps(
    http: &reqwest::Client,
    offers: &mut [Offer],
    tokens: &HashMap<String, Token>,
    amount_usd: f64,
    loan_usd: f64,
) {
    let swap_usd = amount_usd + loan_usd;
    let mut offers: Vec<&mut Offer> = offers
        .iter_mut()
        .filter(|o| o.spread().is_some_and(|spread| spread > 0.0))
        .collect();
    if offers.is_empty() {
        return;
    }

    let addresses: BTreeSet<String> = offers
        .iter()
        .flat_map(|o| [&o.market.morpho.loan_token, &o.market.pendle.pt])
        .cloned()
        .collect();
    let prices = match pendle::load_prices(http, &addresses).await {
        Ok(prices) => prices,
        Err(error) => {
            warn!("Could not load Pendle prices: {error}");
            return;
        }
    };
    for address in addresses.iter().filter(|a| !prices.contains_key(*a)) {
        warn!("Pendle has no price for token {address}");
    }

    let total = offers.len();
    for (index, offer) in offers.iter_mut().enumerate() {
        let loan_token = &offer.market.morpho.loan_token;
        let pt = &offer.market.pendle.pt;
        let Some(&loan_price) = prices.get(loan_token) else {
            continue;
        };
        info!(
            "Getting quote {} of {total}: {}, loan token {}",
            index + 1,
            symbol(tokens, pt),
            symbol(tokens, loan_token)
        );
        let amount = (swap_usd, loan_price);
        let Some(pt_received) = quote_swap(http, tokens, loan_token, amount, pt).await else {
            continue;
        };
        offer.drop_to_liquidation = load_oracle_price(http, tokens, offer)
            .await
            .map(|price| real_ltv(loan_usd / loan_price, pt_received, price))
            .map(|ltv| drop_to_liquidation(ltv, offer.market.morpho.max_ltv));
        let pt_price = prices.get(pt).copied();
        offer.entry_cost = pt_price.and_then(|p| entry_cost(swap_usd, pt_received, p));
        offer.exit_value = quote_exit(http, tokens, offer, pt_received)
            .await
            .map(|received| received * loan_price);
    }
}

/// Loads the average borrow rate of every offer. What can't be loaded stays unknown.
async fn add_average_rates(
    http: &reqwest::Client,
    offers: &mut [Offer],
    tokens: &HashMap<String, Token>,
) {
    info!("Loading average rates");
    for offer in offers {
        let market = &offer.market.morpho;
        let id = &market.market_id;
        let Some(loan_token) = tokens.get(&market.loan_token) else {
            warn!("No average rate for {id}: unknown loan token");
            continue;
        };
        match morpho::load_debt_history(http, id).await {
            Ok(history) => {
                offer.average_rate = AverageRate::new(&history, loan_token.decimals);
                if offer.average_rate.is_none() {
                    warn!("Not enough debt history for an average rate of {id}");
                }
            }
            Err(error) => warn!("Could not load the debt history of {id}: {error}"),
        }
    }
}

/// The token's symbol, or its address if the token is unknown.
fn symbol<'a>(tokens: &'a HashMap<String, Token>, address: &'a str) -> &'a str {
    tokens.get(address).map_or(address, |t| &t.symbol)
}

/// What Morpho's oracle says one PT is worth, in the loan token.
async fn load_oracle_price(
    http: &reqwest::Client,
    tokens: &HashMap<String, Token>,
    offer: &Offer,
) -> Option<f64> {
    let market = &offer.market.morpho;
    let loan_token = tokens.get(&market.loan_token)?;
    let pt = tokens.get(&market.collateral_token)?;
    match morpho::load_oracle_price(http, &market.oracle).await {
        Ok(Some(raw)) => Some(oracle_price(raw, loan_token.decimals, pt.decimals)),
        Ok(None) => {
            warn!("Morpho has no oracle price for {}", pt.symbol);
            None
        }
        Err(error) => {
            warn!("Could not load the oracle price of {}: {error}", pt.symbol);
            None
        }
    }
}

/// The loan tokens I get for the PT at expiry, at today's prices.
async fn quote_exit(
    http: &reqwest::Client,
    tokens: &HashMap<String, Token>,
    offer: &Offer,
    pt_received: f64,
) -> Option<f64> {
    let pendle = &offer.market.pendle;
    let loan_token = &offer.market.morpho.loan_token;
    let (Some(payout_token), Some(rate)) = (&pendle.payout_token, pendle.payout_rate) else {
        warn!("No known payout for {}", pendle.name);
        return None;
    };
    if payout_token == loan_token {
        return (rate > 0.0).then_some(pt_received / rate);
    }
    quote_swap(http, tokens, payout_token, (pt_received, rate), loan_token).await
}

/// How many `to` tokens I get. The amount of `from` is given as a value and the value of one token.
async fn quote_swap(
    http: &reqwest::Client,
    tokens: &HashMap<String, Token>,
    from: &str,
    (value, price): (f64, f64),
    to: &str,
) -> Option<f64> {
    let (from_token, to_token) = (tokens.get(from)?, tokens.get(to)?);
    let amount = raw_amount(value, price, from_token.decimals)?;
    match pendle::load_quote(http, from, amount, to).await {
        Ok(raw) => Some(raw as f64 / 10f64.powi(to_token.decimals.into())),
        Err(error) => {
            warn!(
                "Could not get a quote from {} to {}: {error}",
                from_token.symbol, to_token.symbol
            );
            None
        }
    }
}
