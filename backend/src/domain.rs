//our own market types, addresses are always normalized
use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub struct MorphoMarket {
    pub market_id: String,
    pub loan_token: String,
    pub collateral_token: String,
    pub max_ltv: f64,
}

#[derive(Debug, Clone)]
pub struct PendleMarket {
    pub name: String,
    pub address: String,
    pub expiry: DateTime<Utc>,
    pub pt: String,
    pub pt_yield: Option<f64>,
    pub pool_usd: Option<f64>,
}

/// A Morpho market whose collateral is the PT of a Pendle market.
#[derive(Debug, Clone)]
pub struct MatchedMarket {
    pub morpho: MorphoMarket,
    pub pendle: PendleMarket,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub symbol: String,
    pub decimals: u8,
}

/// Amounts are in the loan token's smallest unit.
#[derive(Debug, Clone)]
pub struct MarketState {
    pub total_supply: u128,
    pub total_borrow: u128,
    pub borrow_apy: f64,
}

/// What the loan side of a market looks like
#[derive(Debug, Clone, Default)]
pub struct LoanInfo {
    pub total_supply: Option<f64>,
    pub borrow_apy: Option<f64>,
    pub available_usd: Option<f64>,
}

impl LoanInfo {
    pub fn new(state: &MarketState, decimals: Option<u8>, price: Option<f64>) -> Self {
        let in_tokens = |raw: u128| decimals.map(|d| raw as f64 / 10f64.powi(d.into()));
        let available = state.total_supply.saturating_sub(state.total_borrow);
        LoanInfo {
            total_supply: in_tokens(state.total_supply),
            borrow_apy: Some(state.borrow_apy),
            available_usd: in_tokens(available).zip(price).map(|(a, p)| a * p),
        }
    }
}

/// A market ready to be shown.
#[derive(Debug, Clone)]
pub struct Offer {
    pub market: MatchedMarket,
    pub loan: LoanInfo,
}

impl Offer {
    /// PT yield minus borrow APY, as a fraction.
    pub fn spread(&self) -> Option<f64> {
        Some(self.market.pendle.pt_yield? - self.loan.borrow_apy?)
    }
}

/// Removes Pendle's "1-" chain prefix and lowercases, so addresses can be compared.
pub fn normalize_address(raw: &str) -> String {
    raw.strip_prefix("1-").unwrap_or(raw).to_lowercase()
}

/// Whole days until expiry, rounded down. Only for printing.
pub fn days_left(expiry: DateTime<Utc>, now: DateTime<Utc>) -> i64 {
    (expiry - now).num_days()
}
