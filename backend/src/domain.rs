//our own market types, addresses are always normalized
use chrono::{DateTime, Utc};

use crate::calc::{borrow_apy, utilization};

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
    /// Per second, as a fraction.
    pub rate_at_target: f64,
}

/// What the loan side of a market looks like
#[derive(Debug, Clone, Default)]
pub struct LoanInfo {
    pub total_supply: Option<f64>,
    pub borrow_apy: Option<f64>,
    pub apy_after_loan: Option<f64>,
    pub available_usd: Option<f64>,
}

impl LoanInfo {
    /// `loan_usd` is what I want to borrow. A price of 0 counts as missing.
    pub fn new(
        state: &MarketState,
        decimals: Option<u8>,
        price: Option<f64>,
        loan_usd: f64,
    ) -> Self {
        let price = price.filter(|p| *p > 0.0);
        let one_token = decimals.map(|d| 10f64.powi(d.into()));
        let in_tokens = |raw: u128| one_token.map(|one| raw as f64 / one);
        let available = state.total_supply.saturating_sub(state.total_borrow);
        LoanInfo {
            total_supply: in_tokens(state.total_supply),
            borrow_apy: Some(state.borrow_apy),
            apy_after_loan: one_token.zip(price).map(|(one, price)| {
                let my_loan = (loan_usd / price * one) as u128;
                let borrow = state.total_borrow.saturating_add(my_loan);
                borrow_apy(
                    utilization(borrow, state.total_supply),
                    state.rate_at_target,
                )
            }),
            available_usd: in_tokens(available).zip(price).map(|(a, p)| a * p),
        }
    }
}

/// A market ready to be shown.
#[derive(Debug, Clone)]
pub struct Offer {
    pub market: MatchedMarket,
    pub loan: LoanInfo,
    pub drop_to_liquidation: Option<f64>,
}

impl Offer {
    /// PT yield minus the borrow APY after my loan, as a fraction.
    pub fn spread(&self) -> Option<f64> {
        Some(self.market.pendle.pt_yield? - self.loan.apy_after_loan?)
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
