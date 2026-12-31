//what is left after I pay back the loan at expiry
pub(super) const DAYS_PER_YEAR: f64 = 365.0;

/// The loan plus the interest until expiry. `apy` is compounded, as a fraction.
pub fn debt_at_expiry(loan: f64, apy: f64, days: f64) -> f64 {
    loan * (1.0 + apy).powf(days / DAYS_PER_YEAR)
}

/// Negative is a loss. Gas is not included.
pub fn profit(exit_value: f64, debt_at_expiry: f64, amount: f64) -> f64 {
    exit_value - debt_at_expiry - amount
}

/// What it costs to swap `left` back into USDC. Uses the same percent as the swap at the start,
/// so it is an estimate. Free if nothing is left.
pub fn end_swap_cost(left: f64, start_swap_cost: f64, amount: f64) -> f64 {
    left.max(0.0) * (start_swap_cost / amount)
}

/// The profit as a fraction of my amount, scaled to a year. Not compounded.
pub fn profit_per_year(profit: f64, amount: f64, days: f64) -> f64 {
    profit / amount * DAYS_PER_YEAR / days
}
