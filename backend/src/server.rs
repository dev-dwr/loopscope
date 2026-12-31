//! The web server: returns the scan as JSON. Recent results come from the cache.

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
use tokio::net::TcpListener;
use tracing::{error, info};

use crate::cache::ScanCache;
use crate::calc::{debt, profit_per_year};
use crate::clients::ApiError;
use crate::domain::{Offer, Token, check_inputs, days_left, exact_days_left, parse_number};
use crate::scanner::{Scan, scan};

const ADDRESS: &str = "127.0.0.1:3000";

#[derive(Clone)]
struct AppState {
    http: reqwest::Client,
    cache: ScanCache,
}

/// Runs until the program is stopped.
pub async fn serve(http: reqwest::Client) -> std::io::Result<()> {
    let listener = TcpListener::bind(ADDRESS).await?;
    info!("Listening on http://{ADDRESS}");
    axum::serve(listener, router(http)).await
}

pub fn router(http: reqwest::Client) -> Router {
    let state = AppState {
        http,
        cache: ScanCache::new(),
    };
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/loops", get(loops))
        .with_state(state)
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
        .get(amount, leverage, scan(&state.http, amount, leverage))
        .await
        .map_err(ServerError::Scan)?;
    Ok(Json(LoopsResponse::new(&result, amount, leverage)))
}

fn number(query: &HashMap<String, String>, name: &str) -> Result<f64, ServerError> {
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
    hidden: HiddenJson,
    loops: Vec<LoopJson>,
}

#[derive(Debug, Serialize)]
struct HiddenJson {
    leverage_too_high: usize,
    loan_too_big: usize,
    liquidated: usize,
}

/// The values of one loop. Unknown numbers are `null`.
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
    entry_cost: Option<f64>,
    exit_value: Option<f64>,
    debt_at_expiry: Option<f64>,
    profit: Option<f64>,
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
            hidden: HiddenJson {
                leverage_too_high: scan.hidden.leverage_too_high,
                loan_too_big: scan.hidden.loan_too_big,
                liquidated: scan.hidden.liquidated,
            },
            loops: scan
                .offers
                .iter()
                .map(|o| LoopJson::new(o, &scan.tokens, scan.now, amount, loan))
                .collect(),
        }
    }
}

impl LoopJson {
    fn new(
        offer: &Offer,
        tokens: &HashMap<String, Token>,
        now: DateTime<Utc>,
        amount: f64,
        loan: f64,
    ) -> Self {
        let morpho = &offer.market.morpho;
        let pendle = &offer.market.pendle;
        let days = exact_days_left(pendle.expiry, now);
        let profit = offer.profit(amount);
        let symbol = |address: &String, fallback: &String| {
            tokens.get(address).map_or(fallback, |t| &t.symbol).clone()
        };
        Self {
            market_id: morpho.market_id.clone(),
            pt: symbol(&morpho.collateral_token, &pendle.name),
            loan_token: symbol(&morpho.loan_token, &morpho.loan_token),
            expiry: pendle.expiry,
            days_left: days_left(pendle.expiry, now),
            drop_to_liquidation: offer.drop_to_liquidation,
            pt_yield: pendle.pt_yield,
            apy_after_loan: offer.loan.apy_after_loan,
            entry_cost: offer.entry_cost,
            exit_value: offer.exit_value,
            debt_at_expiry: offer.debt_at_expiry,
            profit,
            profit_per_year: profit.map(|p| profit_per_year(p, amount, days)),
            break_even_apy: offer.break_even_apy(amount, loan, days),
            profit_at_double_rate: offer.profit_at_double_rate(amount, loan, days),
            average_apy: offer.average_rate.map(|r| r.apy),
            average_apy_days: offer.average_rate.map(|r| r.days),
            profit_at_average_apy: offer.profit_at_average_rate(amount, loan, days),
        }
    }
}
