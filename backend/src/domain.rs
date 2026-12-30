//our own market types, addresses are always normalized
use chrono::{DateTime, Utc};

use crate::calc::{borrow_apy, break_even_apy, profit, profit_at_double_rate, utilization};

#[derive(Debug, Clone)]
pub struct MorphoMarket {
    pub market_id: String,
    pub loan_token: String,
    pub collateral_token: String,
    /// The contract that prices the collateral in the loan token.
    pub oracle: String,
    pub max_ltv: f64,
}

#[derive(Debug, Clone)]
pub struct PendleMarket {
    pub name: String,
    pub address: String,
    pub expiry: DateTime<Utc>,
    pub pt: String,
    pub pt_yield: Option<f64>,
    /// The token I get for the PT at expiry. `None` if I can't redeem to the underlying asset.
    pub payout_token: Option<String>,
    /// How much PT pays out one payout token.
    pub payout_rate: Option<f64>,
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

/// A market ready to be shown. All values are in USD, except the drop.
#[derive(Debug, Clone)]
pub struct Offer {
    pub market: MatchedMarket,
    pub loan: LoanInfo,
    pub drop_to_liquidation: Option<f64>,
    pub entry_cost: Option<f64>,
    /// What the payout is worth after I swap it into the loan token.
    pub exit_value: Option<f64>,
    pub debt_at_expiry: Option<f64>,
}

impl Offer {
    /// PT yield minus the borrow APY after my loan, as a fraction.
    pub fn spread(&self) -> Option<f64> {
        Some(self.market.pendle.pt_yield? - self.loan.apy_after_loan?)
    }

    /// `None` if any value in the row is missing, even one that the profit does not use.
    pub fn profit(&self, amount_usd: f64) -> Option<f64> {
        self.drop_to_liquidation?;
        self.entry_cost?;
        Some(profit(self.exit_value?, self.debt_at_expiry?, amount_usd))
    }

    /// `None` if the profit is unknown, or if no borrow APY gives a profit of zero.
    pub fn break_even_apy(&self, amount_usd: f64, loan_usd: f64, days: f64) -> Option<f64> {
        self.profit(amount_usd)?;
        break_even_apy(self.exit_value?, amount_usd, loan_usd, days)
    }

    /// `None` if the profit is unknown.
    pub fn profit_at_double_rate(&self, amount_usd: f64, loan_usd: f64, days: f64) -> Option<f64> {
        self.profit(amount_usd)?;
        let apy = self.loan.apy_after_loan?;
        Some(profit_at_double_rate(
            self.exit_value?,
            amount_usd,
            loan_usd,
            apy,
            days,
        ))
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

/// Days until expiry with the part of the last day. For calculations.
pub fn exact_days_left(expiry: DateTime<Utc>, now: DateTime<Utc>) -> f64 {
    (expiry - now).num_seconds() as f64 / (24.0 * 60.0 * 60.0)
}
