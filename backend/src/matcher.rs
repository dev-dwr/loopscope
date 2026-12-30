//! Joins Morpho and Pendle markets by PT address.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, TimeDelta, Utc};

use crate::domain::{MatchedMarket, MorphoMarket, Offer, PendleMarket};

/// Keeps only the markets where the Morpho collateral is a Pendle PT.
pub fn match_markets(morpho: Vec<MorphoMarket>, pendle: Vec<PendleMarket>) -> Vec<MatchedMarket> {
    let by_pt: HashMap<String, PendleMarket> =
        pendle.into_iter().map(|m| (m.pt.clone(), m)).collect();

    morpho
        .into_iter()
        .filter_map(|market| {
            let pendle = by_pt.get(&market.collateral_token)?.clone();
            Some(MatchedMarket {
                pendle,
                morpho: market,
            })
        })
        .collect()
}

/// Keeps markets with more than `min_days` left, soonest expiry first.
pub fn select_markets(
    mut matches: Vec<MatchedMarket>,
    now: DateTime<Utc>,
    min_days: u32,
) -> Vec<MatchedMarket> {
    let min_time = TimeDelta::days(min_days.into());
    matches.retain(|m| m.pendle.expiry - now > min_time);
    matches.sort_by_key(|m| m.pendle.expiry);
    matches
}

/// The loan, collateral and payout token addresses, each one once.
pub fn token_addresses(matches: &[MatchedMarket]) -> BTreeSet<String> {
    matches
        .iter()
        .flat_map(|m| {
            [&m.morpho.loan_token, &m.morpho.collateral_token]
                .into_iter()
                .chain(&m.pendle.payout_token)
        })
        .cloned()
        .collect()
}

/// The offers to show, and how many were hidden for each reason.
#[derive(Debug)]
pub struct Selection {
    pub offers: Vec<Offer>,
    pub leverage_too_high: usize,
    pub loan_too_big: usize,
}

/// Hides offers where the leverage is impossible or I can't borrow `loan_usd`.
/// An offer with both problems counts as leverage too high.
/// Offers with unknown values are kept.
pub fn select_offers(mut offers: Vec<Offer>, loan_usd: f64) -> Selection {
    let leverage_too_high = hide_liquidated(&mut offers);
    let safe = offers.len();
    offers.retain(|o| o.loan.available_usd.is_none_or(|usd| usd >= loan_usd));
    Selection {
        leverage_too_high,
        loan_too_big: safe - offers.len(),
        offers,
    }
}

/// Hides offers where I would be liquidated at once, and returns how many.
/// Offers with an unknown drop are kept.
pub fn hide_liquidated(offers: &mut Vec<Offer>) -> usize {
    let loaded = offers.len();
    offers.retain(|o| o.drop_to_liquidation.is_none_or(|drop| drop > 0.0));
    loaded - offers.len()
}

/// Highest profit first. Offers without a profit go last.
pub fn sort_by_profit(offers: &mut [Offer], amount_usd: f64) {
    let profit = |o: &Offer| o.profit(amount_usd).unwrap_or(f64::NEG_INFINITY);
    offers.sort_by(|a, b| profit(b).total_cmp(&profit(a)));
}
