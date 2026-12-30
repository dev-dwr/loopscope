//Loop math, debt, LTV

/// How much you borrow, in the loan token.
pub fn debt(amount: f64, leverage: f64) -> f64 {
    amount * (leverage - 1.0)
}

/// Starting LTV. Assumes no swap costs and an oracle price equal to the market price.
pub fn ltv(leverage: f64) -> f64 {
    1.0 - 1.0 / leverage
}

/// The price of one PT in the loan token. `raw` is what Morpho's oracle returns, which has
/// 36 + loan decimals - PT decimals decimals.
pub fn oracle_price(raw: f64, loan_decimals: u8, pt_decimals: u8) -> f64 {
    raw / 10f64.powi(36 + i32::from(loan_decimals) - i32::from(pt_decimals))
}

/// The LTV that Morpho sees after the swap. `loan` and `oracle_price` are in the loan token.
pub fn real_ltv(loan: f64, pt_received: f64, oracle_price: f64) -> f64 {
    loan / (pt_received * oracle_price)
}

/// How far the oracle price can fall before liquidation.
/// Zero or less means the position can already be liquidated.
/// A `max_ltv` of 0 gives minus infinity, or NaN if `ltv` is 0 too.
pub fn drop_to_liquidation(ltv: f64, max_ltv: f64) -> f64 {
    1.0 - ltv / max_ltv
}
