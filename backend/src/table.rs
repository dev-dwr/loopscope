//prints the matched markets as a text table
use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::calc::profit_per_year;
use crate::domain::{AverageRate, MatchedMarket, Offer, Token, days_left, exact_days_left};

const HEADER: [&str; 14] = [
    "PT",
    "Loan token",
    "Days left",
    "Drop to liq.",
    "APY after loan",
    "Entry cost",
    "Exit value",
    "Debt at expiry",
    "Profit",
    "Per year",
    "Break-even APY",
    "Profit at 2x rate",
    "Avg APY",
    "Profit at avg",
];

/// A PT that is not in `tokens` is shown by its Pendle name, a loan token by address,
/// missing numbers as "-".
pub fn format_table(
    offers: &[Offer],
    tokens: &HashMap<String, Token>,
    now: DateTime<Utc>,
    amount_usd: f64,
    loan_usd: f64,
) -> String {
    let mut rows = vec![HEADER.map(String::from)];
    rows.extend(
        offers
            .iter()
            .map(|o| format_row(o, tokens, now, amount_usd, loan_usd)),
    );

    let mut widths = [0; HEADER.len()];
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    rows.insert(1, widths.map(|width| "-".repeat(width)));

    let mut table = String::new();
    for row in &rows {
        let cells: Vec<String> = row
            .iter()
            .zip(widths)
            .map(|(cell, width)| format!("{cell:<width$}"))
            .collect();
        table.push_str(cells.join("  ").trim_end());
        table.push('\n');
    }
    table
}

fn format_row(
    offer: &Offer,
    tokens: &HashMap<String, Token>,
    now: DateTime<Utc>,
    amount_usd: f64,
    loan_usd: f64,
) -> [String; HEADER.len()] {
    let MatchedMarket { morpho, pendle } = &offer.market;
    let profit = offer.profit(amount_usd);
    let days = exact_days_left(pendle.expiry, now);
    let per_year = profit.map(|p| profit_per_year(p, amount_usd, days));
    let break_even_apy = offer.break_even_apy(amount_usd, loan_usd, days);
    let profit_at_double_rate = offer.profit_at_double_rate(amount_usd, loan_usd, days);
    let profit_at_average_rate = offer.profit_at_average_rate(amount_usd, loan_usd, days);
    let symbol = |address: &String, fallback: &String| match tokens.get(address) {
        Some(token) => token.symbol.clone(),
        None => fallback.clone(),
    };
    [
        symbol(&morpho.collateral_token, &pendle.name),
        symbol(&morpho.loan_token, &morpho.loan_token),
        days_left(pendle.expiry, now).to_string(),
        or_dash(offer.drop_to_liquidation.map(format_percent)),
        or_dash(offer.loan.apy_after_loan.map(format_percent)),
        or_dash(offer.entry_cost.map(format_usd)),
        or_dash(offer.exit_value.map(format_usd)),
        or_dash(offer.debt_at_expiry.map(format_usd)),
        or_dash(profit.map(format_usd)),
        or_dash(per_year.map(format_percent)),
        or_dash(break_even_apy.map(format_percent)),
        or_dash(profit_at_double_rate.map(format_usd)),
        or_dash(offer.average_rate.map(format_average_rate)),
        or_dash(profit_at_average_rate.map(format_usd)),
    ]
}

/// Shows the APY and the days it covers, like "5.83% (28d)".
fn format_average_rate(rate: AverageRate) -> String {
    format!("{} ({:.0}d)", format_percent(rate.apy), rate.days)
}

fn format_percent(fraction: f64) -> String {
    format!("{:.2}%", fraction * 100.0)
}

/// Shows -5 as "-$5.00".
fn format_usd(usd: f64) -> String {
    let sign = if usd < 0.0 { "-" } else { "" };
    format!("{sign}${:.2}", usd.abs())
}

fn or_dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "-".to_string())
}
