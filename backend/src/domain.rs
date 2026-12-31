//our own market types, addresses are always normalized
use chrono::{DateTime, Utc};

use crate::calc::{
    EntryParts, apy_from_growth, borrow_apy, break_even_apy, debt_at_expiry, end_swap_cost, profit,
    utilization,
};

/// I start and end every loop with USDC, or with USDT if that is the loan token.
pub const USDC: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";

/// True if I don't need to swap my own money. The address must be normalized.
pub fn is_start_token(address: &str) -> bool {
    address == USDC || address == USDT
}

const SECONDS_PER_DAY: f64 = 24.0 * 60.0 * 60.0;

/// How far back the average borrow rate goes.
const AVERAGE_DAYS: f64 = 30.0;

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

/// The total debt of a market at one moment, in the loan token's smallest unit.
#[derive(Debug, Clone)]
pub struct DebtPoint {
    /// In seconds.
    pub timestamp: i64,
    pub assets: u128,
    pub shares: u128,
}

impl DebtPoint {
    /// What one share of the debt is worth. It only grows by interest.
    /// Morpho adds 1 to the assets and 10^6 to the shares.
    fn share_price(&self) -> f64 {
        (self.assets as f64 + 1.0) / (self.shares as f64 + 1e6)
    }
}

/// The borrow APY of the past, as a fraction. Does not include my loan.
#[derive(Debug, Clone, Copy)]
pub struct AverageRate {
    pub apy: f64,
    /// How many days it covers.
    pub days: f64,
}

impl AverageRate {
    /// Covers about 30 days, or less for a younger market. `history` is oldest first.
    /// The start is skipped while the debt is below one token, where rounding is too big.
    pub fn new(history: &[DebtPoint], decimals: u8) -> Option<Self> {
        let one_token = 10u128.pow(decimals.into());
        let last = history.last()?;
        let days_ago = |p: &DebtPoint| (last.timestamp - p.timestamp) as f64 / SECONDS_PER_DAY;
        let (first, days) = history
            .iter()
            .skip_while(|p| p.assets < one_token)
            .map(|p| (p, days_ago(p)))
            .filter(|(_, days)| *days > 0.0)
            .min_by(|(_, a), (_, b)| {
                let distance = |days: f64| (days - AVERAGE_DAYS).abs();
                distance(*a).total_cmp(&distance(*b))
            })?;
        let growth = last.share_price() / first.share_price();
        Some(AverageRate {
            apy: apy_from_growth(growth, days),
            days,
        })
    }
}

/// A market ready to be shown. All values are in USD, except the drop and the average rate.
#[derive(Debug, Clone)]
pub struct Offer {
    pub market: MatchedMarket,
    pub loan: LoanInfo,
    pub drop_to_liquidation: Option<f64>,
    /// What it costs to swap my own money from USDC into the loan token.
    /// 0 if the loan token is USDC or USDT.
    pub start_swap_cost: Option<f64>,
    pub entry_cost: Option<f64>,
    pub entry_parts: Option<EntryParts>,
    /// The token that Pendle takes for the PT. If it is not the loan token, I swap into it first.
    pub pendle_input: Option<String>,
    /// What the payout is worth at the market price, before I swap it.
    pub payout_value: Option<f64>,
    /// What the payout is worth after I swap it into the loan token.
    pub exit_value: Option<f64>,
    pub debt_at_expiry: Option<f64>,
    pub average_rate: Option<AverageRate>,
}

impl Offer {
    /// PT yield minus the borrow APY after my loan, as a fraction.
    pub fn spread(&self) -> Option<f64> {
        Some(self.market.pendle.pt_yield? - self.loan.apy_after_loan?)
    }

    /// Before gas. `None` if a value that every complete offer has is missing,
    /// even one that the profit does not use.
    pub fn profit(&self, amount_usd: f64) -> Option<f64> {
        self.drop_to_liquidation?;
        self.entry_cost?;
        self.profit_with_debt(self.debt_at_expiry?, amount_usd)
    }

    fn profit_with_debt(&self, debt: f64, amount_usd: f64) -> Option<f64> {
        let exit_value = self.exit_value?;
        let end_swap = end_swap_cost(exit_value - debt, self.start_swap_cost?, amount_usd);
        Some(profit(exit_value, debt, amount_usd) - end_swap)
    }

    /// An estimate of what it costs to swap what is left back into USDC.
    pub fn end_swap_cost(&self, amount_usd: f64) -> Option<f64> {
        let start_swap_cost = self.start_swap_cost?;
        if start_swap_cost == 0.0 {
            return Some(0.0);
        }
        let left = self.exit_value? - self.debt_at_expiry?;
        Some(end_swap_cost(left, start_swap_cost, amount_usd))
    }

    /// What I lose when I swap the payout into the loan token.
    /// Negative when the swap pays more than the market price.
    pub fn exit_cost(&self) -> Option<f64> {
        Some(self.payout_value? - self.exit_value?)
    }

    pub fn interest(&self, loan_usd: f64) -> Option<f64> {
        Some(self.debt_at_expiry? - loan_usd)
    }

    /// How much more the payout is worth than the PT I bought.
    pub fn pt_gain(&self, amount_usd: f64, loan_usd: f64) -> Option<f64> {
        let pt_value = amount_usd - self.start_swap_cost? + loan_usd - self.entry_cost?;
        Some(self.payout_value? - pt_value)
    }

    /// The borrow APY where nothing is left of the profit after `gas_usd`.
    /// `None` if the profit is unknown, or if no borrow APY gives a profit of zero.
    pub fn break_even_apy(
        &self,
        amount_usd: f64,
        loan_usd: f64,
        days: f64,
        gas_usd: f64,
    ) -> Option<f64> {
        self.profit(amount_usd)?;
        let kept = 1.0 - self.start_swap_cost? / amount_usd;
        if kept <= 0.0 {
            return None;
        }
        // The swap at the end takes its percent from this, so it must be more than I need.
        let needed = (amount_usd + gas_usd) / kept;
        break_even_apy(self.exit_value?, needed, loan_usd, days)
    }

    /// After `gas_usd`. `None` if the profit is unknown.
    pub fn profit_at_double_rate(
        &self,
        amount_usd: f64,
        loan_usd: f64,
        days: f64,
        gas_usd: f64,
    ) -> Option<f64> {
        let apy = self.loan.apy_after_loan? * 2.0;
        self.profit_at_rate(apy, amount_usd, loan_usd, days, gas_usd)
    }

    /// After `gas_usd`. `None` if the profit or the average rate is unknown.
    pub fn profit_at_average_rate(
        &self,
        amount_usd: f64,
        loan_usd: f64,
        days: f64,
        gas_usd: f64,
    ) -> Option<f64> {
        let apy = self.average_rate?.apy;
        self.profit_at_rate(apy, amount_usd, loan_usd, days, gas_usd)
    }

    fn profit_at_rate(
        &self,
        apy: f64,
        amount_usd: f64,
        loan_usd: f64,
        days: f64,
        gas_usd: f64,
    ) -> Option<f64> {
        self.profit(amount_usd)?;
        let debt = debt_at_expiry(loan_usd, apy, days);
        Some(self.profit_with_debt(debt, amount_usd)? - gas_usd)
    }
}

/// Removes Pendle's "1-" chain prefix and lowercases, so addresses can be compared.
pub fn normalize_address(raw: &str) -> String {
    raw.strip_prefix("1-").unwrap_or(raw).to_lowercase()
}

/// Whole days until expiry, rounded down. Only for showing.
pub fn days_left(expiry: DateTime<Utc>, now: DateTime<Utc>) -> i64 {
    (expiry - now).num_days()
}

/// Days until expiry with the part of the last day. For calculations.
pub fn exact_days_left(expiry: DateTime<Utc>, now: DateTime<Utc>) -> f64 {
    (expiry - now).num_seconds() as f64 / SECONDS_PER_DAY
}

/// `None` if the text is not a finite number.
pub(crate) fn parse_number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|n: &f64| n.is_finite())
}

/// The rules for the amount and the leverage. The error says what is wrong.
pub(crate) fn check_inputs(amount_usd: f64, leverage: f64) -> Result<(), String> {
    if amount_usd <= 0.0 {
        return Err(format!("amount must be above 0, got {amount_usd}"));
    }
    if leverage < 1.0 {
        return Err(format!("leverage must be 1 or more, got {leverage}"));
    }
    Ok(())
}
