//! Returns the yield loops as JSON, at `/api/yield-loops`.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, SubsecRound, Utc};
use serde::Serialize;
use serde_json::json;
use tracing::error;

use crate::cache::ScanLock;
use crate::calc::{Gas, debt, profit_per_year};
use crate::clients::{ApiError, archive};
use crate::domain::{Offer, check_inputs};
use crate::loan_value::{LoanValue, swap_costs};
use crate::server::{ServerError, number};
use crate::yield_cache::YieldCache;
use crate::yield_loops::{YieldScan, scan_yield_loops};
use crate::yield_tokens::YIELD_TOKENS;
use crate::yields::{PERIODS, gaps};

/// The environment variable with the address of an Ethereum node that has old blocks.
const ARCHIVE_VARIABLE: &str = "ARCHIVE_RPC_URL";

const MAX_DAYS: u32 = 365;

#[derive(Clone)]
struct YieldState {
    http: reqwest::Client,
    rpc_url: String,
    archive_url: String,
    cache: YieldCache,
}

/// `lock` is the one of the PT scans.
pub(crate) fn routes(http: reqwest::Client, rpc_url: String, lock: ScanLock) -> Router {
    let state = YieldState {
        http,
        rpc_url,
        archive_url: archive::url_or_default(std::env::var(ARCHIVE_VARIABLE).ok()),
        cache: YieldCache::new(lock),
    };
    Router::new()
        .route("/yield-loops", get(yield_loops))
        .with_state(state)
}

async fn yield_loops(
    State(state): State<YieldState>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<YieldLoopsResponse>, YieldError> {
    let amount = number(&query, "amount")?;
    let leverage = number(&query, "leverage")?;
    check_inputs(amount, leverage).map_err(ServerError::BadInput)?;
    let days = days(&query)?;

    let scan = scan_yield_loops(
        &state.http,
        &state.rpc_url,
        &state.archive_url,
        amount,
        leverage,
        days,
    );
    let result = state
        .cache
        .get(amount, leverage, days, scan)
        .await
        .map_err(YieldError::Scan)?;
    Ok(Json(YieldLoopsResponse::new(
        &result, amount, leverage, days,
    )))
}

fn days(query: &HashMap<String, String>) -> Result<u32, ServerError> {
    let text = query
        .get("days")
        .ok_or_else(|| ServerError::BadInput("days is missing".to_string()))?;
    text.parse()
        .ok()
        .filter(|days| (1..=MAX_DAYS).contains(days))
        .ok_or_else(|| {
            ServerError::BadInput(format!(
                "days must be a whole number from 1 to {MAX_DAYS}, got {text:?}"
            ))
        })
}

#[derive(Debug)]
pub enum YieldError {
    Input(ServerError),
    Scan(Arc<ApiError>),
}

impl From<ServerError> for YieldError {
    fn from(error: ServerError) -> Self {
        Self::Input(error)
    }
}

impl IntoResponse for YieldError {
    fn into_response(self) -> Response {
        match self {
            Self::Input(error) => error.into_response(),
            Self::Scan(error) => {
                error!("Yield scan failed: {error}");
                let message = "could not load the markets or the token values";
                (StatusCode::BAD_GATEWAY, Json(json!({ "error": message }))).into_response()
            }
        }
    }
}

/// Money is in USD. APYs and other percentages are fractions.
#[derive(Debug, Serialize)]
pub struct YieldLoopsResponse {
    amount: f64,
    leverage: f64,
    days: u32,
    loan: f64,
    scanned_at: DateTime<Utc>,
    /// The same for every loop. `null` if it is unknown.
    gas: Option<GasJson>,
    hidden: HiddenJson,
    /// Sorted by `loan_adds`, highest first. Unknown ones are last.
    loops: Vec<YieldLoopJson>,
}

#[derive(Debug, Serialize)]
struct HiddenJson {
    leverage_too_high: usize,
    loan_too_big: usize,
    liquidated: usize,
}

#[derive(Debug, Serialize)]
struct GasJson {
    price_gwei: f64,
    eth_price: f64,
    entry_cost: f64,
    /// An estimate at today's gas price.
    exit_cost: f64,
}

/// The values of one loop. Unknown values are `null`.
/// The profit for a year, at the break-even APY, at the double rate and at half the yield is
/// after gas. So are `loan_adds` and `days_to_beat_holding`.
/// If the gas is unknown, they are before gas.
#[derive(Debug, Serialize)]
struct YieldLoopJson {
    market_id: String,
    token: String,
    /// The address if the token is unknown.
    loan_token: String,
    /// The lower yield of 7 and 30 days. The profit assumes that it stays the same.
    token_yield: Option<f64>,
    apy_after_loan: Option<f64>,
    /// True if `apy_after_loan` is above `token_yield`. Such a loop gets no quotes, so its
    /// costs and its profit are `null`.
    loan_costs_more: Option<bool>,
    drop_to_liquidation: Option<f64>,
    /// How much the token grows. Minus all the costs below, it is the profit.
    yield_gain: Option<f64>,
    /// My own money from USDC into the loan token. 0 if the loan token is USDC or USDT.
    start_swap_cost: Option<f64>,
    /// The swaps into the token and back. Only the sum is meaningful: each one is compared
    /// with Pendle's price of the token. If that price is a bit off, one cost looks too low
    /// and the other too high by about the same amount.
    swap_costs: Option<f64>,
    interest: Option<f64>,
    /// What is left back into USDC. An estimate from the cost of the first swap.
    end_swap_cost: Option<f64>,
    /// Before gas.
    profit: Option<f64>,
    profit_after_gas: Option<f64>,
    profit_per_year: Option<f64>,
    break_even_apy: Option<f64>,
    profit_at_double_rate: Option<f64>,
    profit_at_half_yield: Option<f64>,
    /// What my own money earns in the same days with the same token and no loan.
    hold_profit: Option<f64>,
    /// The profit minus `hold_profit`. Negative if the loan makes me less.
    loan_adds: Option<f64>,
    /// How many days the loop needs to earn more than holding. 0 if it is better from the
    /// first day, `null` if it never is.
    days_to_beat_holding: Option<f64>,
    /// How long it takes to leave without a swap, and when that was checked.
    exit_wait: Option<&'static str>,
    periods: Vec<PeriodJson>,
}

/// The past, without my loan.
#[derive(Debug, Serialize)]
struct PeriodJson {
    days: u64,
    #[serde(rename = "yield")]
    token_yield: Option<f64>,
    borrow_rate: Option<f64>,
    gap: Option<f64>,
}

impl YieldLoopsResponse {
    pub fn new(result: &YieldScan, amount: f64, leverage: f64, days: u32) -> Self {
        let scan = &result.scan;
        let loan = debt(amount, leverage);
        let mut loops: Vec<_> = scan
            .offers
            .iter()
            .map(|offer| YieldLoopJson::new(offer, result, amount, leverage, days.into()))
            .collect();
        let loan_adds = |row: &YieldLoopJson| row.loan_adds.unwrap_or(f64::NEG_INFINITY);
        loops.sort_by(|a, b| loan_adds(b).total_cmp(&loan_adds(a)));
        Self {
            amount,
            leverage,
            days,
            loan,
            scanned_at: scan.now.trunc_subsecs(0),
            gas: scan.gas.map(|gas| GasJson {
                price_gwei: gas.price_gwei,
                eth_price: gas.eth_price,
                entry_cost: gas.entry_cost(),
                exit_cost: gas.exit_cost(),
            }),
            hidden: HiddenJson {
                leverage_too_high: scan.hidden.leverage_too_high,
                loan_too_big: scan.hidden.loan_too_big,
                liquidated: scan.hidden.liquidated,
            },
            loops,
        }
    }
}

impl YieldLoopJson {
    fn new(offer: &Offer, result: &YieldScan, amount: f64, leverage: f64, days: f64) -> Self {
        let loan = debt(amount, leverage);
        let morpho = &offer.market.morpho;
        let profit = offer.profit(amount);
        let gas = result.scan.gas.as_ref().map(Gas::total);
        let known_gas = gas.unwrap_or(0.0);
        let value = LoanValue::new(offer, amount, leverage, days, known_gas);
        let pt = &offer.market.pendle.pt;
        let known_token = YIELD_TOKENS.iter().find(|token| token.address == pt);
        let loan_token = result.scan.tokens.get(&morpho.loan_token);
        Self {
            market_id: morpho.market_id.clone(),
            token: offer.market.pendle.name.clone(),
            loan_token: loan_token.map_or(&morpho.loan_token, |t| &t.symbol).clone(),
            token_yield: offer.market.pendle.pt_yield,
            apy_after_loan: offer.loan.apy_after_loan,
            loan_costs_more: offer.spread().map(|spread| spread < 0.0),
            drop_to_liquidation: offer.drop_to_liquidation,
            yield_gain: offer.pt_gain(amount, loan),
            start_swap_cost: offer.start_swap_cost,
            swap_costs: swap_costs(offer),
            interest: offer.interest(loan),
            end_swap_cost: offer.end_swap_cost(amount),
            profit,
            profit_after_gas: profit.zip(gas).map(|(p, gas)| p - gas),
            profit_per_year: profit.map(|p| profit_per_year(p - known_gas, amount, days)),
            break_even_apy: offer.break_even_apy(amount, loan, days, known_gas),
            profit_at_double_rate: offer.profit_at_double_rate(amount, loan, days, known_gas),
            profit_at_half_yield: value.profit_at_half_yield,
            hold_profit: value.hold_profit,
            loan_adds: value.loan_adds,
            days_to_beat_holding: value.days_to_beat_holding,
            exit_wait: known_token.map(|token| token.exit_wait),
            periods: periods(result, &morpho.market_id),
        }
    }
}

fn periods(result: &YieldScan, market_id: &str) -> Vec<PeriodJson> {
    let Some(comparison) = result.comparisons.get(market_id) else {
        return Vec::new();
    };
    let gaps = gaps(comparison.yields, comparison.borrow_rates);
    (0..PERIODS.len())
        .map(|i| PeriodJson {
            days: PERIODS[i],
            token_yield: comparison.yields[i],
            borrow_rate: comparison.borrow_rates[i],
            gap: gaps[i],
        })
        .collect()
}
