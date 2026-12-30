//prints the matched markets as a text table
use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::domain::{MatchedMarket, Offer, Token, days_left};

const HEADER: [&str; 13] = [
    "PT",
    "Loan token",
    "Days left",
    "Max LTV",
    "Drop to liq.",
    "PT yield",
    "Borrow APY",
    "APY after loan",
    "Spread",
    "Available",
    "Pool size",
    "Total supply",
    "Morpho ID",
];

/// A PT that is not in `tokens` is shown by its Pendle name, a loan token by address,
/// missing numbers as "-".
pub fn format_table(
    offers: &[Offer],
    tokens: &HashMap<String, Token>,
    now: DateTime<Utc>,
) -> String {
    let mut rows = vec![HEADER.map(String::from)];
    rows.extend(offers.iter().map(|o| format_row(o, tokens, now)));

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
) -> [String; HEADER.len()] {
    let MatchedMarket { morpho, pendle } = &offer.market;
    let symbol = |address: &String, fallback: &String| match tokens.get(address) {
        Some(token) => token.symbol.clone(),
        None => fallback.clone(),
    };
    let usd = |value: f64| format!("${}", format_amount(value));
    [
        symbol(&morpho.collateral_token, &pendle.name),
        symbol(&morpho.loan_token, &morpho.loan_token),
        days_left(pendle.expiry, now).to_string(),
        format!("{:.1}%", morpho.max_ltv * 100.0),
        or_dash(offer.drop_to_liquidation.map(format_percent)),
        or_dash(pendle.pt_yield.map(format_percent)),
        or_dash(offer.loan.borrow_apy.map(format_percent)),
        or_dash(offer.loan.apy_after_loan.map(format_percent)),
        or_dash(offer.spread().map(format_percent)),
        or_dash(offer.loan.available_usd.map(usd)),
        or_dash(
            pendle
                .pool_usd
                .map(|usd| format!("${:.2}M", usd / 1_000_000.0)),
        ),
        or_dash(offer.loan.total_supply.map(format_amount)),
        morpho.market_id.chars().take(10).collect(),
    ]
}

fn format_percent(fraction: f64) -> String {
    format!("{:.2}%", fraction * 100.0)
}

/// Small markets matter here, so thousands are not rounded to "0.00M".
fn format_amount(amount: f64) -> String {
    if amount >= 1_000_000.0 {
        format!("{:.2}M", amount / 1_000_000.0)
    } else if amount >= 1_000.0 {
        format!("{:.1}K", amount / 1_000.0)
    } else {
        format!("{amount:.2}")
    }
}

fn or_dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "-".to_string())
}
