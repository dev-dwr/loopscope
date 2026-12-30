//morpho api
use serde::Deserialize;

use super::{ApiError, get_text};
use crate::calc::{borrow_apy, utilization};
use crate::domain::{DebtPoint, MarketState, MorphoMarket, Token, normalize_address};

const LIMIT: usize = 1000;

/// 10^18 means 100%.
const WAD: f64 = 1e18;

#[derive(Deserialize)]
struct RawResponse {
    data: Vec<RawMarket>,
}

#[derive(Deserialize)]
struct RawMarket {
    market_id: String,
    loan_token: String,
    collateral_token: String,
    oracle_address: String,
    lltv_wad: String,
}

#[derive(Deserialize)]
struct RawTokenResponse {
    data: RawToken,
}

#[derive(Deserialize)]
struct RawToken {
    symbol: String,
    decimals: u8,
}

#[derive(Deserialize)]
struct RawStateResponse {
    data: RawState,
}

#[derive(Deserialize)]
struct RawState {
    total_supply_assets: String,
    total_borrow_assets: String,
    rate_at_target_per_second_wad: String,
}

#[derive(Deserialize)]
struct RawPriceResponse {
    data: RawPrice,
}

#[derive(Deserialize)]
struct RawPrice {
    price: Option<f64>,
}

#[derive(Deserialize)]
struct RawOracleResponse {
    data: RawOracle,
}

#[derive(Deserialize)]
struct RawOracle {
    price: Option<String>,
}

#[derive(Deserialize)]
struct RawHistoryResponse {
    data: Vec<RawDebtPoint>,
}

#[derive(Deserialize)]
struct RawDebtPoint {
    timestamp: i64,
    total_borrow_assets: String,
    total_borrow_shares: String,
}

/// A full response means there may be more markets, so it counts as incomplete.
pub fn parse_markets(json: &str) -> Result<Vec<MorphoMarket>, ApiError> {
    let raw: RawResponse = serde_json::from_str(json)?;
    if raw.data.len() >= LIMIT {
        return Err(ApiError::Incomplete {
            api: "Morpho",
            loaded: raw.data.len(),
        });
    }
    raw.data
        .into_iter()
        .map(|market| {
            Ok(MorphoMarket {
                loan_token: normalize_address(&market.loan_token),
                collateral_token: normalize_address(&market.collateral_token),
                oracle: normalize_address(&market.oracle_address),
                max_ltv: parse_lltv(&market.lltv_wad)?,
                market_id: market.market_id,
            })
        })
        .collect()
}

/// Turns "915000000000000000" into 0.915.
pub fn parse_lltv(wad: &str) -> Result<f64, ApiError> {
    let whole: u128 = wad
        .parse()
        .map_err(|_| ApiError::BadLltv(wad.to_string()))?;
    Ok(whole as f64 / WAD)
}

pub fn parse_token(json: &str) -> Result<Token, ApiError> {
    let raw: RawTokenResponse = serde_json::from_str(json)?;
    Ok(Token {
        symbol: raw.data.symbol,
        decimals: raw.data.decimals,
    })
}

pub fn parse_state(json: &str) -> Result<MarketState, ApiError> {
    let raw: RawStateResponse = serde_json::from_str(json)?;
    let total_supply = parse_whole(raw.data.total_supply_assets)?;
    let total_borrow = parse_whole(raw.data.total_borrow_assets)?;
    let rate_at_target = parse_whole(raw.data.rate_at_target_per_second_wad)? as f64 / WAD;
    Ok(MarketState {
        total_supply,
        total_borrow,
        borrow_apy: borrow_apy(utilization(total_borrow, total_supply), rate_at_target),
        rate_at_target,
    })
}

/// The total debt of a market over time, oldest first.
pub fn parse_debt_history(json: &str) -> Result<Vec<DebtPoint>, ApiError> {
    let raw: RawHistoryResponse = serde_json::from_str(json)?;
    raw.data
        .into_iter()
        .map(|point| {
            Ok(DebtPoint {
                timestamp: point.timestamp,
                assets: parse_whole(point.total_borrow_assets)?,
                shares: parse_whole(point.total_borrow_shares)?,
            })
        })
        .collect()
}

fn parse_whole(value: String) -> Result<u128, ApiError> {
    value.parse().map_err(|_| ApiError::BadState(value))
}

/// The price in USD, or `None` if Morpho has no price for the token.
pub fn parse_price(json: &str) -> Result<Option<f64>, ApiError> {
    let raw: RawPriceResponse = serde_json::from_str(json)?;
    Ok(raw.data.price)
}

/// The raw price, not scaled yet. `None` if Morpho has no price or the price is 0.
pub fn parse_oracle_price(json: &str) -> Result<Option<f64>, ApiError> {
    let raw: RawOracleResponse = serde_json::from_str(json)?;
    let Some(text) = raw.data.price else {
        return Ok(None);
    };
    // The price can be bigger than a u128, so it is read as a float.
    let is_whole = text.bytes().all(|b| b.is_ascii_digit());
    match text.parse::<f64>() {
        Ok(price) if is_whole => Ok((price > 0.0).then_some(price)),
        _ => Err(ApiError::BadOraclePrice(text)),
    }
}

pub async fn load_markets(http: &reqwest::Client) -> Result<Vec<MorphoMarket>, ApiError> {
    let url =
        format!("https://api.morpho.org/v0/blue/markets?chain_id=1&listed=true&limit={LIMIT}");
    parse_markets(&get_text(http, &url).await?)
}

pub async fn load_token(http: &reqwest::Client, address: &str) -> Result<Token, ApiError> {
    let url = format!("https://api.morpho.org/v0/tokens/1:{address}");
    parse_token(&get_text(http, &url).await?)
}

pub async fn load_price(http: &reqwest::Client, address: &str) -> Result<Option<f64>, ApiError> {
    let url = format!("https://api.morpho.org/v0/tokens/1:{address}/price");
    parse_price(&get_text(http, &url).await?)
}

pub async fn load_oracle_price(
    http: &reqwest::Client,
    oracle: &str,
) -> Result<Option<f64>, ApiError> {
    let url = format!("https://api.morpho.org/v0/oracles/1:{oracle}/state");
    parse_oracle_price(&get_text(http, &url).await?)
}

pub async fn load_state(http: &reqwest::Client, market_id: &str) -> Result<MarketState, ApiError> {
    let url = format!("https://api.morpho.org/v0/blue/markets/1:{market_id}/state");
    parse_state(&get_text(http, &url).await?)
}

/// One point a day for about the last 30 days, and one for now.
pub async fn load_debt_history(
    http: &reqwest::Client,
    market_id: &str,
) -> Result<Vec<DebtPoint>, ApiError> {
    let url = format!(
        "https://api.morpho.org/v0/blue/markets/1:{market_id}/state/history?lookback=thirty_days"
    );
    parse_debt_history(&get_text(http, &url).await?)
}
