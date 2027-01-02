//! Scans loops with yield-bearing stablecoins: loads their yields and markets, and lets
//! the scanner add the numbers.

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use futures::{StreamExt, stream};
use tracing::{info, warn};

use crate::clients::archive::{self, Block};
use crate::clients::{ApiError, morpho, morpho_averages};
use crate::domain::{LoanInfo, MatchedMarket, MorphoMarket, PendleMarket};
use crate::scanner::{Scan, scan_markets};
use crate::yield_tokens::{YIELD_TOKENS, YieldToken};
use crate::yields::{PERIODS, PeriodApys, TokenValue, profit_yield, token_yields};

/// Markets with less than this to borrow are left out. This also saves quotes.
const MIN_AVAILABLE_USD: f64 = 10_000.0;

/// How many markets are loaded at the same time.
const PARALLEL: usize = 5;

const DAYS_PER_YEAR: f64 = 365.0;

#[derive(Debug)]
pub struct YieldScan {
    pub scan: Scan,
    /// By market ID.
    pub comparisons: HashMap<String, Comparison>,
}

/// The past yield of a token and the past borrow rate of one of its markets.
#[derive(Debug, Clone, Copy)]
pub struct Comparison {
    pub yields: PeriodApys,
    pub borrow_rates: PeriodApys,
}

/// Fails only if the market list or the newest block can't be loaded.
/// Other missing values stay unknown.
pub(crate) async fn scan_yield_loops(
    http: &reqwest::Client,
    rpc_url: &str,
    archive_url: &str,
    amount_usd: f64,
    leverage: f64,
    days: u32,
) -> Result<YieldScan, ApiError> {
    info!("Loading yields");
    let all_markets = morpho::load_markets(http).await?;
    let latest = archive::load_latest_block(http, archive_url)
        .await
        .inspect_err(|error| warn!("Could not load the newest block: {error}"))?;
    let past = load_past_blocks(http, archive_url, latest).await;

    let mut found = Vec::new();
    for token in &YIELD_TOKENS {
        let yields = load_yields(http, archive_url, token, latest, past).await;
        let of_token = all_markets
            .iter()
            .filter(|market| market.collateral_token == token.address);
        for market in load_big_markets(http, of_token.cloned().collect()).await {
            found.push((token, market, yields));
        }
    }

    let now = Utc::now();
    let mut comparisons = HashMap::new();
    let mut markets = Vec::new();
    for (token, (market, borrow_rates), yields) in found {
        let comparison = Comparison {
            yields,
            borrow_rates,
        };
        comparisons.insert(market.market_id.clone(), comparison);
        let token_yield = profit_yield(yields);
        markets.push(as_matched_market(token, market, token_yield, now, days));
    }
    let scan = scan_markets(http, rpc_url, markets, now, amount_usd, leverage).await;
    Ok(YieldScan { scan, comparisons })
}

/// The scanner only knows PTs, so this describes the token as a PT that pays out itself.
/// A PT gives `1 / payout_rate` payout tokens at expiry. Here this is the growth of the
/// token until then. So the payout is worth what the token will be worth after `days`, and
/// all costs and the profit are calculated as for a PT.
pub fn as_matched_market(
    token: &YieldToken,
    morpho: MorphoMarket,
    token_yield: Option<f64>,
    now: DateTime<Utc>,
    days: u32,
) -> MatchedMarket {
    let years = f64::from(days) / DAYS_PER_YEAR;
    MatchedMarket {
        morpho,
        pendle: PendleMarket {
            name: token.symbol.to_string(),
            expiry: now + TimeDelta::days(days.into()),
            pt: token.address.to_string(),
            pt_yield: token_yield,
            payout_token: Some(token.address.to_string()),
            payout_rate: token_yield.map(|apy| 1.0 / (1.0 + apy).powf(years)),
        },
    }
}

/// One block for each of the `PERIODS`. What can't be loaded stays unknown.
async fn load_past_blocks(http: &reqwest::Client, url: &str, latest: Block) -> [Option<Block>; 3] {
    let mut blocks = [None; 3];
    for (block, days) in blocks.iter_mut().zip(PERIODS) {
        let number = archive::block_days_ago(latest.number, days);
        *block = archive::load_block(http, url, number)
            .await
            .inspect_err(|error| warn!("Could not load the block of {days} days ago: {error}"))
            .ok();
    }
    blocks
}

/// Loads one value at a time, because the free node refuses too many requests at once.
async fn load_yields(
    http: &reqwest::Client,
    url: &str,
    token: &YieldToken,
    latest: Block,
    past: [Option<Block>; 3],
) -> PeriodApys {
    let value_now = load_token_value(http, url, token, Some(latest)).await;
    let mut old_values = [None; 3];
    for (value, block) in old_values.iter_mut().zip(past) {
        *value = load_token_value(http, url, token, block).await;
    }
    token_yields(value_now, old_values)
}

/// What the token was worth at the block. `None` if that is unknown.
async fn load_token_value(
    http: &reqwest::Client,
    url: &str,
    token: &YieldToken,
    block: Option<Block>,
) -> Option<TokenValue> {
    let Block { number, timestamp } = block?;
    let symbol = token.symbol;
    let value = archive::load_value(http, url, token.value_contract, token.value_call, number)
        .await
        .inspect_err(|error| warn!("Could not load {symbol} at block {number}: {error}"))
        .ok()??;
    Some(TokenValue { timestamp, value })
}

/// The markets with enough to borrow, and their average borrow rates.
async fn load_big_markets(
    http: &reqwest::Client,
    markets: Vec<MorphoMarket>,
) -> Vec<(MorphoMarket, PeriodApys)> {
    let requests = markets
        .into_iter()
        .map(|market| async move { load_big_market(http, market).await });
    let results: Vec<_> = stream::iter(requests).buffered(PARALLEL).collect().await;
    results.into_iter().flatten().collect()
}

/// `None` if the market has too little to borrow, or if that is unknown.
async fn load_big_market(
    http: &reqwest::Client,
    market: MorphoMarket,
) -> Option<(MorphoMarket, PeriodApys)> {
    let id = &market.market_id;
    let available_usd = load_available(http, &market)
        .await
        .inspect_err(|error| warn!("Could not load market {id}: {error}"))
        .ok()?;
    if available_usd.is_none() {
        warn!("Left out market {id}: no price for its loan token");
    }
    available_usd.filter(|usd| *usd >= MIN_AVAILABLE_USD)?;
    let borrow_rates = morpho_averages::load_borrow_averages(http, id)
        .await
        .inspect_err(|error| warn!("Could not load the average rates of {id}: {error}"))
        .unwrap_or_default();
    Some((market, borrow_rates))
}

/// How much I can borrow, in USD. `None` if the loan token has no price.
async fn load_available(
    http: &reqwest::Client,
    market: &MorphoMarket,
) -> Result<Option<f64>, ApiError> {
    let (state, token, price) = tokio::try_join!(
        morpho::load_state(http, &market.market_id),
        morpho::load_token(http, &market.loan_token),
        morpho::load_price(http, &market.loan_token),
    )?;
    Ok(LoanInfo::new(&state, Some(token.decimals), price, 0.0).available_usd)
}
