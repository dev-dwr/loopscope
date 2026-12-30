//pendle api
use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::{ApiError, get_text};
use crate::domain::{PendleMarket, normalize_address};

/// The most markets Pendle allows per page.
const LIMIT: usize = 100;

#[derive(Deserialize)]
struct RawPage {
    total: usize,
    results: Vec<RawMarket>,
}

#[derive(Deserialize)]
struct RawMarket {
    name: String,
    address: String,
    expiry: DateTime<Utc>,
    pt: String,
    details: Option<RawDetails>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDetails {
    implied_apy: Option<f64>,
    liquidity: Option<f64>,
}

#[derive(Debug)]
pub struct PendlePage {
    pub total: usize,
    pub markets: Vec<PendleMarket>,
}

pub fn parse_page(json: &str) -> Result<PendlePage, ApiError> {
    let raw: RawPage = serde_json::from_str(json)?;
    let markets = raw
        .results
        .into_iter()
        .map(|market| {
            let details = market.details.unwrap_or_default();
            PendleMarket {
                name: market.name,
                address: normalize_address(&market.address),
                expiry: market.expiry,
                pt: normalize_address(&market.pt),
                pt_yield: details.implied_apy,
                pool_usd: details.liquidity,
            }
        })
        .collect();
    Ok(PendlePage {
        total: raw.total,
        markets,
    })
}

/// Adds a page to the list. Returns true when the list is complete.
pub fn add_page(markets: &mut Vec<PendleMarket>, page: PendlePage) -> Result<bool, ApiError> {
    if page.markets.is_empty() && markets.len() < page.total {
        return Err(ApiError::Incomplete {
            api: "Pendle",
            loaded: markets.len(),
        });
    }
    markets.extend(page.markets);
    Ok(markets.len() >= page.total)
}

/// Loads every page of Ethereum markets.
pub async fn load_markets(http: &reqwest::Client) -> Result<Vec<PendleMarket>, ApiError> {
    let mut markets = Vec::new();
    loop {
        let url = format!(
            "https://api-v2.pendle.finance/core/v2/markets/all?chainId=1&limit={LIMIT}&skip={}",
            markets.len()
        );
        let page = parse_page(&get_text(http, &url).await?)?;
        if add_page(&mut markets, page)? {
            return Ok(markets);
        }
    }
}
