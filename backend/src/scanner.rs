//! Runs the whole scan: loads the markets, matches and filters them, and adds the numbers.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use futures::{StreamExt, stream};
use tracing::{info, warn};

use crate::calc::{
    Gas, debt, debt_at_expiry, drop_to_liquidation, entry_cost, entry_parts, ltv, oracle_price,
    raw_amount, real_ltv,
};
use crate::clients::{ApiError, morpho, pendle, rpc};
use crate::domain::{
    AverageRate, DebtPoint, LoanInfo, MatchedMarket, Offer, Token, USDC, exact_days_left,
    is_start_token,
};
use crate::matcher::{
    hide_liquidated, match_markets, select_markets, select_offers, sort_by_profit, token_addresses,
};

/// Markets need more than this many days left to be shown.
const MIN_DAYS: u32 = 1;

/// How many requests of one kind run at the same time.
const PARALLEL: usize = 5;

/// Has the price of ETH.
const WETH: &str = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";

/// The offers to show, highest profit first, and what is needed to show them.
#[derive(Debug)]
pub struct Scan {
    pub offers: Vec<Offer>,
    /// By address.
    pub tokens: HashMap<String, Token>,
    /// `None` if it could not be loaded, or without a loan, because the gas was only
    /// measured on real loops.
    pub gas: Option<Gas>,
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

/// Fails only if a market list can't be loaded or has no readable market. Other missing values stay unknown.
pub(crate) async fn scan(
    http: &reqwest::Client,
    rpc_url: &str,
    amount_usd: f64,
    leverage: f64,
) -> Result<Scan, ApiError> {
    let matches = load_matches(http).await?;
    let now = Utc::now();
    let markets = select_markets(matches, now, MIN_DAYS);

    Ok(scan_markets(http, rpc_url, markets, now, amount_usd, leverage).await)
}

/// Adds the numbers to any list of markets. Missing values stay unknown.
pub async fn scan_markets(
    http: &reqwest::Client,
    rpc_url: &str,
    markets: Vec<MatchedMarket>,
    now: DateTime<Utc>,
    amount_usd: f64,
    leverage: f64,
) -> Scan {
    let loan_usd = debt(amount_usd, leverage);
    let my_ltv = ltv(leverage);

    info!("Loading tokens, rates and prices");
    let mut addresses = token_addresses(&markets);
    addresses.insert(USDC.to_string());
    let mut tokens = load_tokens(http, addresses).await;
    let prices = load_loan_prices(http, &markets).await;
    let gas = if loan_usd > 0.0 {
        load_gas(http, rpc_url).await
    } else {
        None
    };
    let offers = load_offers(http, markets, &tokens, &prices, now, loan_usd, my_ltv).await;

    let mut selection = select_offers(offers, loan_usd);
    // The simple drop was only for the check above. The real one needs a quote.
    for offer in &mut selection.offers {
        offer.drop_to_liquidation = None;
    }
    add_swaps(http, &mut selection.offers, &tokens, amount_usd, loan_usd).await;
    let liquidated = hide_liquidated(&mut selection.offers);
    add_pendle_inputs(http, &selection.offers, &mut tokens).await;
    add_average_rates(http, &mut selection.offers, &tokens).await;
    sort_by_profit(&mut selection.offers, amount_usd);

    Scan {
        offers: selection.offers,
        tokens,
        gas,
        hidden: Hidden {
            leverage_too_high: selection.leverage_too_high,
            loan_too_big: selection.loan_too_big,
            liquidated,
        },
        now,
    }
}

/// Runs the requests, at most `PARALLEL` at a time. The results keep the order of the requests.
async fn load_all<F: Future>(requests: Vec<F>) -> Vec<F::Output> {
    stream::iter(requests).buffered(PARALLEL).collect().await
}

/// Loads the markets of both APIs at the same time and joins them.
async fn load_matches(http: &reqwest::Client) -> Result<Vec<MatchedMarket>, ApiError> {
    info!("Loading markets");
    let (morpho_markets, pendle_markets) =
        tokio::join!(morpho::load_markets(http), pendle::load_markets(http));

    Ok(match_markets(morpho_markets?, pendle_markets?))
}

/// Loads tokens from Morpho, and the ones it can't give me from Pendle's token list.
async fn load_tokens(
    http: &reqwest::Client,
    addresses: BTreeSet<String>,
) -> HashMap<String, Token> {
    let results = load_all(
        addresses
            .iter()
            .map(|address| morpho::load_token(http, address))
            .collect(),
    )
    .await;

    let mut tokens = HashMap::new();
    let mut missing = Vec::new();
    for (address, result) in addresses.into_iter().zip(results) {
        match result {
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
    let loan_tokens: BTreeSet<&String> = markets.iter().map(|m| &m.morpho.loan_token).collect();
    let results = load_all(
        loan_tokens
            .iter()
            .map(|address| morpho::load_price(http, address))
            .collect(),
    )
    .await;

    let mut prices = HashMap::new();
    for (address, result) in loan_tokens.into_iter().zip(results) {
        match result {
            Ok(Some(price)) => {
                prices.insert(address.clone(), price);
            }
            Ok(None) => warn!("Morpho has no price for token {address}"),
            Err(error) => warn!("Could not load price of {address}: {error}"),
        }
    }
    prices
}

/// Loads the gas price and the ETH price. `None` if one of them can't be loaded.
async fn load_gas(http: &reqwest::Client, rpc_url: &str) -> Option<Gas> {
    let (price_gwei, eth_price) = tokio::join!(
        rpc::load_gas_price(http, rpc_url),
        morpho::load_price(http, WETH)
    );
    let price_gwei = price_gwei
        .inspect_err(|error| warn!("Could not load the gas price: {error}"))
        .ok()?;
    let eth_price = eth_price
        .inspect_err(|error| warn!("Could not load the ETH price: {error}"))
        .ok()?
        .filter(|price| *price > 0.0);
    if eth_price.is_none() {
        warn!("Morpho has no price for ETH");
    }
    Some(Gas {
        price_gwei,
        eth_price: eth_price?,
    })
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
    let results = load_all(
        markets
            .iter()
            .map(|market| morpho::load_state(http, &market.morpho.market_id))
            .collect(),
    )
    .await;

    let mut offers = Vec::new();
    for (market, result) in markets.into_iter().zip(results) {
        let id = &market.morpho.market_id;
        let loan = match result {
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
        let start_swap_cost = is_start_token(&market.morpho.loan_token).then_some(0.0);
        offers.push(Offer {
            market,
            loan,
            drop_to_liquidation: Some(drop_to_liquidation),
            start_swap_cost,
            entry_cost: None,
            entry_parts: None,
            pendle_input: None,
            payout_value: None,
            exit_value: None,
            debt_at_expiry,
            average_rate: None,
        });
    }
    offers
}

/// Quotes the swap of my own money, the swap into the PT and the one out of its payout,
/// one at a time.
/// Also sets the real drop to liquidation. Only for offers with a positive spread.
/// What can't be loaded stays unknown.
async fn add_swaps(
    http: &reqwest::Client,
    offers: &mut [Offer],
    tokens: &HashMap<String, Token>,
    amount_usd: f64,
    loan_usd: f64,
) {
    let mut offers: Vec<&mut Offer> = offers
        .iter_mut()
        .filter(|o| o.spread().is_some_and(|spread| spread > 0.0))
        .collect();
    if offers.is_empty() {
        return;
    }

    let addresses: BTreeSet<String> = offers
        .iter()
        .flat_map(|o| {
            [&o.market.morpho.loan_token, &o.market.pendle.pt]
                .into_iter()
                .chain(&o.market.pendle.payout_token)
        })
        .cloned()
        .chain([USDC.to_string()])
        .collect();
    let prices = pendle::load_prices(http, &addresses).await;
    for address in addresses.iter().filter(|a| !prices.contains_key(*a)) {
        warn!("No Pendle price for token {address}");
    }
    if prices.is_empty() {
        return;
    }

    let oracle_prices = load_oracle_prices(http, &offers).await;
    let total = offers.len();
    // My own money after the first swap, by loan token. Markets can share a loan token.
    let mut own_money: HashMap<String, Option<f64>> = HashMap::new();
    for (index, (offer, raw_price)) in offers.iter_mut().zip(oracle_prices).enumerate() {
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
        let own_usd = match own_money.get(loan_token) {
            Some(&own_usd) => own_usd,
            None => {
                let own_usd = swap_own_money(http, tokens, &prices, amount_usd, loan_token).await;
                own_money.insert(loan_token.clone(), own_usd);
                own_usd
            }
        };
        let Some(own_usd) = own_usd else {
            continue;
        };
        offer.start_swap_cost = Some(amount_usd - own_usd);
        let swap_usd = own_usd + loan_usd;
        let amount = (swap_usd, loan_price);
        let Some(entry) = quote_swap(http, tokens, loan_token, amount, pt).await else {
            continue;
        };
        let pt_received = entry.received;
        offer.drop_to_liquidation = pt_oracle_price(tokens, offer, raw_price)
            .map(|price| real_ltv(loan_usd / loan_price, pt_received, price))
            .map(|ltv| drop_to_liquidation(ltv, offer.market.morpho.max_ltv));
        let pt_price = prices.get(pt).copied();
        offer.entry_cost = pt_price.and_then(|p| entry_cost(swap_usd, pt_received, p));
        offer.entry_parts = offer
            .entry_cost
            .zip(entry.external_impact.zip(entry.pendle_fee))
            .map(|(cost, (impact, fee))| entry_parts(cost, swap_usd, impact, fee));
        offer.pendle_input = entry.pendle_input;
        offer.payout_value = payout_value(offer, &prices, pt_received);
        offer.exit_value = quote_exit(http, tokens, offer, pt_received)
            .await
            .map(|received| received * loan_price);
    }
}

/// Loads the tokens that Pendle takes, which are only known from the quotes.
async fn add_pendle_inputs(
    http: &reqwest::Client,
    offers: &[Offer],
    tokens: &mut HashMap<String, Token>,
) {
    let missing: BTreeSet<String> = offers
        .iter()
        .filter_map(|offer| offer.pendle_input.clone())
        .filter(|address| !tokens.contains_key(address))
        .collect();
    if !missing.is_empty() {
        tokens.extend(load_tokens(http, missing).await);
    }
}

/// What my own money is worth after I swap it from USDC into the loan token, in USD.
async fn swap_own_money(
    http: &reqwest::Client,
    tokens: &HashMap<String, Token>,
    prices: &HashMap<String, f64>,
    amount_usd: f64,
    loan_token: &str,
) -> Option<f64> {
    if is_start_token(loan_token) {
        return Some(amount_usd);
    }
    let amount = (amount_usd, *prices.get(USDC)?);
    let swap = quote_swap(http, tokens, USDC, amount, loan_token).await?;
    Some(swap.received * prices.get(loan_token)?)
}

/// What the payout is worth at the market price.
fn payout_value(offer: &Offer, prices: &HashMap<String, f64>, pt_received: f64) -> Option<f64> {
    let pendle = &offer.market.pendle;
    let price = prices.get(pendle.payout_token.as_ref()?)?;
    let rate = pendle.payout_rate.filter(|rate| *rate > 0.0)?;
    Some(pt_received / rate * price)
}

/// Loads the average borrow rate of every offer. What can't be loaded stays unknown.
async fn add_average_rates(
    http: &reqwest::Client,
    offers: &mut [Offer],
    tokens: &HashMap<String, Token>,
) {
    info!("Loading average rates");
    let results = load_all(
        offers
            .iter()
            .map(|offer| load_debt_history(http, tokens, offer))
            .collect(),
    )
    .await;

    for (offer, result) in offers.iter_mut().zip(results) {
        let market = &offer.market.morpho;
        let id = &market.market_id;
        let (Some(loan_token), Some(result)) = (tokens.get(&market.loan_token), result) else {
            warn!("No average rate for {id}: unknown loan token");
            continue;
        };
        match result {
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

/// The debt history of the offer's market, or `None` if the loan token is unknown.
async fn load_debt_history(
    http: &reqwest::Client,
    tokens: &HashMap<String, Token>,
    offer: &Offer,
) -> Option<Result<Vec<DebtPoint>, ApiError>> {
    let market = &offer.market.morpho;
    tokens.get(&market.loan_token)?;
    Some(morpho::load_debt_history(http, &market.market_id).await)
}

/// The token's symbol, or its address if the token is unknown.
fn symbol<'a>(tokens: &'a HashMap<String, Token>, address: &'a str) -> &'a str {
    tokens.get(address).map_or(address, |t| &t.symbol)
}

/// Loads the raw oracle price of every offer, in the same order.
async fn load_oracle_prices(
    http: &reqwest::Client,
    offers: &[&mut Offer],
) -> Vec<Result<Option<f64>, ApiError>> {
    load_all(
        offers
            .iter()
            .map(|offer| morpho::load_oracle_price(http, &offer.market.morpho.oracle))
            .collect(),
    )
    .await
}

/// What Morpho's oracle says one PT is worth, in the loan token.
fn pt_oracle_price(
    tokens: &HashMap<String, Token>,
    offer: &Offer,
    raw_price: Result<Option<f64>, ApiError>,
) -> Option<f64> {
    let market = &offer.market.morpho;
    let loan_token = tokens.get(&market.loan_token)?;
    let pt = tokens.get(&market.collateral_token)?;
    match raw_price {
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
    quote_swap(http, tokens, payout_token, (pt_received, rate), loan_token)
        .await
        .map(|swap| swap.received)
}

/// What I get for a swap, in whole tokens. The rest is from the quote.
struct Swap {
    received: f64,
    external_impact: Option<f64>,
    pendle_fee: Option<f64>,
    pendle_input: Option<String>,
}

/// Quotes a swap from one token to another. The amount of `from` is given as a value and the value of one token.
async fn quote_swap(
    http: &reqwest::Client,
    tokens: &HashMap<String, Token>,
    from: &str,
    (value, price): (f64, f64),
    to: &str,
) -> Option<Swap> {
    let (from_token, to_token) = (tokens.get(from)?, tokens.get(to)?);
    let amount = raw_amount(value, price, from_token.decimals)?;
    match pendle::load_quote(http, from, amount, to).await {
        Ok(quote) => Some(Swap {
            received: quote.received as f64 / 10f64.powi(to_token.decimals.into()),
            external_impact: quote.external_impact,
            pendle_fee: quote.pendle_fee,
            pendle_input: quote.pendle_input,
        }),
        Err(error) => {
            warn!(
                "Could not get a quote from {} to {}: {error}",
                from_token.symbol, to_token.symbol
            );
            None
        }
    }
}
