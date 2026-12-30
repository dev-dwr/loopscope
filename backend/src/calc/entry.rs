//what it costs to swap the loan token into the PT

/// A value as an amount in the token's smallest unit. `price` is what one token is worth. `None` if the price is not above 0.
pub fn raw_amount(value: f64, price: f64, decimals: u8) -> Option<u128> {
    let one_token = 10f64.powi(decimals.into());
    is_valid(price).then_some((value / price * one_token) as u128)
}

/// Swap size minus the value of the PT received, in USD. Gas is not included.
/// Negative when the PT is worth more than the swap. `None` if the price is not above 0.
pub fn entry_cost(swap_usd: f64, pt_received: f64, pt_price: f64) -> Option<f64> {
    is_valid(pt_price).then_some(swap_usd - pt_received * pt_price)
}

fn is_valid(price: f64) -> bool {
    price.is_finite() && price > 0.0
}
