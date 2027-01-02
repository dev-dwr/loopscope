//! Shows if a loan is worth it, compared with holding the same token without one.

use crate::calc::debt;
use crate::domain::Offer;

const DAYS_PER_YEAR: f64 = 365.0;

/// Money is in USD. Everything is `None` if the swap costs are unknown.
#[derive(Debug, Clone, Copy)]
pub struct LoanValue {
    /// What my own money earns in the same days without a loan. Its swap costs are an
    /// estimate: my share of the loop's. Gas is left out.
    pub hold_profit: Option<f64>,
    /// The profit of the loop minus `hold_profit`. Negative if the loan makes me less.
    pub loan_adds: Option<f64>,
    /// If the APY of the token falls to half and the borrow rate stays.
    pub profit_at_half_yield: Option<f64>,
    /// From this day on, the loop has earned more than holding. Assumes that the gain and
    /// the interest are the same every day. `None` if that day never comes.
    pub days_to_beat_holding: Option<f64>,
}

impl LoanValue {
    /// `gas_usd` is for the whole loop. Use 0 if it is unknown.
    pub fn new(offer: &Offer, amount_usd: f64, leverage: f64, days: f64, gas_usd: f64) -> Self {
        let hold_profit = hold_profit(offer, amount_usd, leverage);
        let profit = offer.profit(amount_usd).map(|profit| profit - gas_usd);
        Self {
            hold_profit,
            loan_adds: profit.zip(hold_profit).map(|(loop_, hold)| loop_ - hold),
            profit_at_half_yield: profit_at_half_yield(offer, amount_usd, days)
                .map(|profit| profit - gas_usd),
            days_to_beat_holding: days_to_beat_holding(offer, amount_usd, leverage, days, gas_usd),
        }
    }
}

/// The swaps into the token and back.
pub fn swap_costs(offer: &Offer) -> Option<f64> {
    Some(offer.entry_cost? + offer.exit_cost()?)
}

fn hold_profit(offer: &Offer, amount_usd: f64, leverage: f64) -> Option<f64> {
    let gain = offer.pt_gain(amount_usd, debt(amount_usd, leverage))?;
    Some((gain - swap_costs(offer)?) / leverage)
}

/// Before gas. The last swap gets less of the token's value, at the same price as before.
fn profit_at_half_yield(offer: &Offer, amount_usd: f64, days: f64) -> Option<f64> {
    let apy = offer.market.pendle.pt_yield?;
    let less_growth = ((1.0 + apy / 2.0) / (1.0 + apy)).powf(days / DAYS_PER_YEAR);
    let mut at_half = offer.clone();
    at_half.exit_value = Some(offer.exit_value? * less_growth);
    at_half.profit(amount_usd)
}

fn days_to_beat_holding(
    offer: &Offer,
    amount_usd: f64,
    leverage: f64,
    days: f64,
    gas_usd: f64,
) -> Option<f64> {
    offer.profit(amount_usd)?;
    let loan_usd = debt(amount_usd, leverage);
    let swap_costs = swap_costs(offer)?;
    let costs = offer.start_swap_cost? + swap_costs + offer.end_swap_cost(amount_usd)? + gas_usd;

    // What the loop costs and earns on top of holding.
    let extra_costs = costs - swap_costs / leverage;
    let gain = offer.pt_gain(amount_usd, loan_usd)?;
    let extra_gain = gain * (1.0 - 1.0 / leverage) - offer.interest(loan_usd)?;

    (extra_gain > 0.0).then(|| (extra_costs / extra_gain * days).max(0.0))
}
