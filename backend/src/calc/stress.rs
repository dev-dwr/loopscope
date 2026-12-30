//what happens to the profit when the borrow rate changes
use super::profit::{DAYS_PER_YEAR, debt_at_expiry, profit};

/// The borrow APY where the profit is zero, compounded, as a fraction.
/// Negative when I lose money even with a free loan.
/// `None` without a loan, or if the exit value is below my amount.
pub fn break_even_apy(exit_value: f64, amount: f64, loan: f64, days: f64) -> Option<f64> {
    let left_for_debt = exit_value - amount;
    (loan > 0.0 && left_for_debt >= 0.0)
        .then(|| (left_for_debt / loan).powf(DAYS_PER_YEAR / days) - 1.0)
}

/// The profit if the borrow APY is twice as high until expiry.
pub fn profit_at_double_rate(exit_value: f64, amount: f64, loan: f64, apy: f64, days: f64) -> f64 {
    profit(exit_value, debt_at_expiry(loan, apy * 2.0, days), amount)
}
