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

/// What the entry cost is made of, in USD. Each part can be negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryParts {
    /// The swap from the loan token into the token that Pendle takes.
    pub token_swap: f64,
    pub pendle_fee: f64,
    /// How much my trade moves Pendle's price, without the fee.
    pub price_impact: f64,
}

/// `external_impact` is a fraction from the quote, negative when the swap costs money.
/// The price impact is what remains, because Pendle's own number has the fee in it.
pub fn entry_parts(
    entry_cost: f64,
    swap_usd: f64,
    external_impact: f64,
    pendle_fee: f64,
) -> EntryParts {
    // Not `-external_impact`, which turns 0 into -0.
    let token_swap = 0.0 - external_impact * swap_usd;
    EntryParts {
        token_swap,
        pendle_fee,
        price_impact: entry_cost - token_swap - pendle_fee,
    }
}

fn is_valid(price: f64) -> bool {
    price.is_finite() && price > 0.0
}
