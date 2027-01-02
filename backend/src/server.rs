//! The web server: returns the scan as JSON. Recent results come from the cache.
//! It can also serve the built page.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, SubsecRound, Utc};
use serde::Serialize;
use serde_json::json;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;
use tracing::{error, info};

use crate::cache::ScanCache;
use crate::calc::{Gas, debt, profit_per_year};
use crate::clients::ApiError;
use crate::domain::{Offer, check_inputs, days_left, exact_days_left, parse_number};
use crate::scanner::{Scan, scan};
use crate::yield_server;

pub const DEFAULT_ADDRESS: &str = "127.0.0.1:3000";

#[derive(Clone)]
struct AppState {
    http: reqwest::Client,
    rpc_url: String,
    cache: ScanCache,
}

/// Runs until the program is stopped.
pub async fn serve(
    address: &str,
    http: reqwest::Client,
    rpc_url: String,
    static_dir: Option<PathBuf>,
) -> std::io::Result<()> {
    let listener = TcpListener::bind(address).await?;
    info!("Listening on http://{}", listener.local_addr()?);
    axum::serve(listener, router(http, rpc_url, static_dir)).await
}

/// Serves the files in `static_dir` next to the API, if it is given.
pub fn router(http: reqwest::Client, rpc_url: String, static_dir: Option<PathBuf>) -> Router {
    let cache = ScanCache::new();
    let yield_loops = yield_server::routes(http.clone(), rpc_url.clone(), cache.lock());
    let state = AppState {
        http,
        rpc_url,
        cache,
    };
    let api = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/loops", get(loops))
        // Without this, unknown API addresses would go to the static files.
        .fallback(|| async { StatusCode::NOT_FOUND })
        .with_state(state)
        .merge(yield_loops);
    let app = Router::new().nest("/api", api);
    match static_dir {
        Some(dir) => app.fallback_service(ServeDir::new(dir)),
        None => app,
    }
}

async fn loops(
    State(state): State<AppState>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<LoopsResponse>, ServerError> {
    let amount = number(&query, "amount")?;
    let leverage = number(&query, "leverage")?;
    check_inputs(amount, leverage).map_err(ServerError::BadInput)?;

    let result = state
        .cache
        .get(
            amount,
            leverage,
            scan(&state.http, &state.rpc_url, amount, leverage),
        )
        .await
        .map_err(ServerError::Scan)?;
    Ok(Json(LoopsResponse::new(&result, amount, leverage)))
}

pub(crate) fn number(query: &HashMap<String, String>, name: &str) -> Result<f64, ServerError> {
    let text = query
        .get(name)
        .ok_or_else(|| ServerError::BadInput(format!("{name} is missing")))?;
    parse_number(text)
        .ok_or_else(|| ServerError::BadInput(format!("{name} must be a number, got {text:?}")))
}

#[derive(Debug)]
pub enum ServerError {
    BadInput(String),
    Scan(Arc<ApiError>),
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::BadInput(message) => (StatusCode::BAD_REQUEST, message),
            Self::Scan(error) => {
                error!("Scan failed: {error}");
                let message = "could not load the markets from Morpho or Pendle";
                (StatusCode::BAD_GATEWAY, message.to_string())
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

/// Money is in USD. APYs and other percentages are fractions.
#[derive(Debug, Serialize)]
pub struct LoopsResponse {
    amount: f64,
    leverage: f64,
    loan: f64,
    scanned_at: DateTime<Utc>,
    /// The same for every loop. `null` if it is unknown.
    gas: Option<GasJson>,
    hidden: HiddenJson,
    loops: Vec<LoopJson>,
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

/// The values of one loop. Unknown numbers are `null`.
/// The profit for a year, at the break-even APY and at other rates is after gas.
/// If the gas is unknown, they are before gas.
#[derive(Debug, Serialize)]
struct LoopJson {
    market_id: String,
    /// The Pendle name if the token is unknown.
    pt: String,
    /// The address if the token is unknown.
    loan_token: String,
    expiry: DateTime<Utc>,
    days_left: i64,
    drop_to_liquidation: Option<f64>,
    pt_yield: Option<f64>,
    apy_after_loan: Option<f64>,
    /// How much the PT grows until expiry. Minus all the costs below, it is the profit.
    pt_gain: Option<f64>,
    /// My own money from USDC into the loan token. 0 if the loan token is USDC or USDT.
    start_swap_cost: Option<f64>,
    /// The sum of the next three values.
    entry_cost: Option<f64>,
    token_swap_cost: Option<f64>,
    /// What the token swap turns the loan token into. `null` if it is unknown or there is no swap.
    token_swap_to: Option<String>,
    pendle_fee: Option<f64>,
    price_impact: Option<f64>,
    exit_cost: Option<f64>,
    interest: Option<f64>,
    /// What is left back into USDC. An estimate from the cost of the first swap.
    end_swap_cost: Option<f64>,
    exit_value: Option<f64>,
    debt_at_expiry: Option<f64>,
    /// Before gas.
    profit: Option<f64>,
    profit_after_gas: Option<f64>,
    profit_per_year: Option<f64>,
    break_even_apy: Option<f64>,
    profit_at_double_rate: Option<f64>,
    average_apy: Option<f64>,
    average_apy_days: Option<f64>,
    profit_at_average_apy: Option<f64>,
}

impl LoopsResponse {
    pub fn new(scan: &Scan, amount: f64, leverage: f64) -> Self {
        let loan = debt(amount, leverage);
        Self {
            amount,
            leverage,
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
            loops: scan
                .offers
                .iter()
                .map(|o| LoopJson::new(o, scan, amount, loan))
                .collect(),
        }
    }
}

impl LoopJson {
    fn new(offer: &Offer, scan: &Scan, amount: f64, loan: f64) -> Self {
        let morpho = &offer.market.morpho;
        let pendle = &offer.market.pendle;
        let days = exact_days_left(pendle.expiry, scan.now);
        let profit = offer.profit(amount);
        let gas = scan.gas.as_ref().map(Gas::total);
        let known_gas = gas.unwrap_or(0.0);
        let parts = offer.entry_parts;
        let symbol = |address: &String, fallback: &String| {
            scan.tokens
                .get(address)
                .map_or(fallback, |t| &t.symbol)
                .clone()
        };
        Self {
            market_id: morpho.market_id.clone(),
            pt: symbol(&morpho.collateral_token, &pendle.name),
            loan_token: symbol(&morpho.loan_token, &morpho.loan_token),
            expiry: pendle.expiry,
            days_left: days_left(pendle.expiry, scan.now),
            drop_to_liquidation: offer.drop_to_liquidation,
            pt_yield: pendle.pt_yield,
            apy_after_loan: offer.loan.apy_after_loan,
            pt_gain: offer.pt_gain(amount, loan),
            start_swap_cost: offer.start_swap_cost,
            entry_cost: offer.entry_cost,
            token_swap_cost: parts.map(|p| p.token_swap),
            token_swap_to: offer
                .pendle_input
                .as_ref()
                .filter(|address| **address != morpho.loan_token)
                .and_then(|address| scan.tokens.get(address))
                .map(|token| token.symbol.clone()),
            pendle_fee: parts.map(|p| p.pendle_fee),
            price_impact: parts.map(|p| p.price_impact),
            exit_cost: offer.exit_cost(),
            interest: offer.interest(loan),
            end_swap_cost: offer.end_swap_cost(amount),
            exit_value: offer.exit_value,
            debt_at_expiry: offer.debt_at_expiry,
            profit,
            profit_after_gas: profit.zip(gas).map(|(p, gas)| p - gas),
            profit_per_year: profit.map(|p| profit_per_year(p - known_gas, amount, days)),
            break_even_apy: offer.break_even_apy(amount, loan, days, known_gas),
            profit_at_double_rate: offer.profit_at_double_rate(amount, loan, days, known_gas),
            average_apy: offer.average_rate.map(|r| r.apy),
            average_apy_days: offer.average_rate.map(|r| r.days),
            profit_at_average_apy: offer.profit_at_average_rate(amount, loan, days, known_gas),
        }
    }
}
