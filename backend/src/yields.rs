//! The real yield of a token, compared with the borrow rate.

use crate::calc::apy_from_growth;

/// How many days back each period goes.
pub const PERIODS: [u64; 3] = [7, 30, 90];

/// One APY for each of the `PERIODS`, as a fraction. `None` if it is unknown.
pub type PeriodApys = [Option<f64>; 3];

const SECONDS_PER_DAY: f64 = 24.0 * 60.0 * 60.0;

/// What a token was worth at one moment. Only values of the same token can be compared.
#[derive(Debug, Clone, Copy)]
pub struct TokenValue {
    /// The time of the block, in seconds.
    pub timestamp: i64,
    pub value: f64,
}

/// The yield since each old value. `past` has one value for each of the `PERIODS`.
pub fn token_yields(now: Option<TokenValue>, past: [Option<TokenValue>; 3]) -> PeriodApys {
    past.map(|old| yield_between(old?, now?))
}

fn yield_between(old: TokenValue, now: TokenValue) -> Option<f64> {
    let days = (now.timestamp - old.timestamp) as f64 / SECONDS_PER_DAY;
    (days > 0.0 && old.value > 0.0).then(|| apy_from_growth(now.value / old.value, days))
}

/// The yield to use for a profit: the lower of 7 and 30 days. 90 days is only for comparison.
pub fn profit_yield([week, month, _]: PeriodApys) -> Option<f64> {
    Some(week?.min(month?))
}

/// Yield minus borrow rate for each period.
pub fn gaps(yields: PeriodApys, borrow_rates: PeriodApys) -> PeriodApys {
    std::array::from_fn(|i| Some(yields[i]? - borrow_rates[i]?))
}
