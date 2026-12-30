//Loop math, debt, LTV

/// How much you borrow, in the loan token.
pub fn debt(amount: f64, leverage: f64) -> f64 {
    amount * (leverage - 1.0)
}

/// Starting LTV. Assumes no swap costs and an oracle price equal to the market price.
pub fn ltv(leverage: f64) -> f64 {
    1.0 - 1.0 / leverage
}

/// How far the oracle price can fall before liquidation.
/// Zero or less means the position can already be liquidated.
/// A `max_ltv` of 0 gives minus infinity, or NaN if `ltv` is 0 too.
pub fn drop_to_liquidation(ltv: f64, max_ltv: f64) -> f64 {
    1.0 - ltv / max_ltv
}
