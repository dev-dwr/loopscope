//pendle api
use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use tracing::warn;

use super::{ApiError, get_text, post_json, read_markets};
use crate::domain::{PendleMarket, Token, normalize_address};

/// The most markets Pendle allows per page.
const LIMIT: usize = 100;

/// Pendle needs a receiver to give a quote. This is a burn address, because we never swap.
const QUOTE_RECEIVER: &str = "0x000000000000000000000000000000000000dEaD";

#[derive(Deserialize)]
struct RawPage {
    total: usize,
    results: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMarket {
    name: String,
    expiry: DateTime<Utc>,
    pt: String,
    underlying_asset: Option<String>,
    #[serde(default)]
    output_tokens: Vec<String>,
    details: Option<RawDetails>,
    market_info: Option<RawMarketInfo>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDetails {
    implied_apy: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMarketInfo {
    conversion_rate: Option<RawConversionRate>,
}

#[derive(Deserialize)]
struct RawConversionRate {
    rate: Option<f64>,
}

#[derive(Deserialize)]
struct RawToken {
    address: String,
    symbol: String,
    decimals: u8,
}

#[derive(Deserialize)]
struct RawPrices {
    prices: HashMap<String, Option<f64>>,
}

#[derive(Deserialize)]
struct RawQuote {
    routes: Vec<RawRoute>,
}

#[derive(Deserialize)]
struct RawRoute {
    outputs: Vec<RawOutput>,
    data: Option<RawRouteData>,
    /// The contract call. Its shape depends on the kind of swap, so it is read loosely.
    #[serde(default, rename = "contractParamInfo")]
    contract: serde_json::Value,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRouteData {
    // Pendle spells it with a capital D.
    #[serde(rename = "priceImpactBreakDown")]
    price_impact: Option<RawPriceImpact>,
    fee: Option<RawFee>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPriceImpact {
    external_price_impact: Option<f64>,
}

#[derive(Deserialize)]
struct RawFee {
    usd: Option<f64>,
}

#[derive(Deserialize)]
struct RawOutput {
    amount: String,
}

/// What I get for a swap.
#[derive(Debug, Clone)]
pub struct Quote {
    /// In the smallest unit.
    pub received: u128,
    /// In USD.
    pub pendle_fee: Option<f64>,
    /// The cost of the part outside Pendle as a fraction, negative when it costs money.
    pub external_impact: Option<f64>,
    /// The token that Pendle takes, after the part outside Pendle. `None` if the quote does not say.
    pub pendle_input: Option<String>,
}

#[derive(Debug)]
pub struct PendlePage {
    pub total: usize,
    /// How many markets the page had, also the ones that could not be read.
    pub received: usize,
    pub markets: Vec<PendleMarket>,
}

/// Markets that can't be read are skipped, but still count as received.
pub fn parse_page(json: &str) -> Result<PendlePage, ApiError> {
    let raw: RawPage = serde_json::from_str(json)?;
    let received = raw.results.len();
    let markets = read_markets("Pendle", "address", raw.results, |market: RawMarket| {
        let details = market.details.unwrap_or_default();
        // Some underlying assets only exist for accounting, and can't be redeemed or swapped.
        let payout_token = market
            .underlying_asset
            .map(|token| normalize_address(&token))
            .filter(|token| {
                let mut outputs = market.output_tokens.iter();
                outputs.any(|output| normalize_address(output) == *token)
            });
        let payout_rate = market
            .market_info
            .and_then(|info| info.conversion_rate)
            .and_then(|conversion| conversion.rate);
        Ok(PendleMarket {
            name: market.name,
            expiry: market.expiry,
            pt: normalize_address(&market.pt),
            pt_yield: details.implied_apy,
            payout_token,
            payout_rate,
        })
    });
    Ok(PendlePage {
        total: raw.total,
        received,
        markets,
    })
}

/// The markets of all pages so far.
#[derive(Debug, Default)]
pub struct PendleList {
    /// Also counts the markets that could not be read.
    pub received: usize,
    pub markets: Vec<PendleMarket>,
}

impl PendleList {
    /// Returns true when the list is complete. Fails if no market of a complete list can be read.
    pub fn add_page(&mut self, page: PendlePage) -> Result<bool, ApiError> {
        if page.received == 0 && self.received < page.total {
            return Err(ApiError::Incomplete {
                api: "Pendle",
                loaded: self.received,
            });
        }
        self.received += page.received;
        self.markets.extend(page.markets);
        let is_complete = self.received >= page.total;
        if is_complete && self.markets.is_empty() {
            return Err(ApiError::NoMarkets { api: "Pendle" });
        }
        Ok(is_complete)
    }
}

/// Loads every page of Ethereum markets.
pub async fn load_markets(http: &reqwest::Client) -> Result<Vec<PendleMarket>, ApiError> {
    let mut list = PendleList::default();
    loop {
        let url = format!(
            "https://api-v2.pendle.finance/core/v2/markets/all?chainId=1&limit={LIMIT}&skip={}",
            list.received
        );
        if list.add_page(parse_page(&get_text(http, &url).await?)?)? {
            return Ok(list.markets);
        }
    }
}

/// Tokens by address.
pub fn parse_tokens(json: &str) -> Result<HashMap<String, Token>, ApiError> {
    let raw: Vec<RawToken> = serde_json::from_str(json)?;
    Ok(raw
        .into_iter()
        .map(|token| {
            let address = normalize_address(&token.address);
            let token = Token {
                symbol: token.symbol,
                decimals: token.decimals,
            };
            (address, token)
        })
        .collect())
}

/// Every Ethereum token that Pendle knows.
pub async fn load_tokens(http: &reqwest::Client) -> Result<HashMap<String, Token>, ApiError> {
    let url = "https://api-v2.pendle.finance/core/v1/1/assets/all";
    parse_tokens(&get_text(http, url).await?)
}

/// USD prices by address. A price of 0 counts as missing, and is left out.
pub fn parse_prices(json: &str) -> Result<HashMap<String, f64>, ApiError> {
    let raw: RawPrices = serde_json::from_str(json)?;
    Ok(raw
        .prices
        .into_iter()
        .filter_map(|(id, price)| Some((normalize_address(&id), price.filter(|p| *p > 0.0)?)))
        .collect())
}

/// The body that asks how much of `to` I get for `amount` of `from`.
/// Uses one aggregator, because each one costs rate limit units.
/// Slippage is required, but it does not change the quoted output.
pub fn quote_request(from: &str, amount: u128, to: &str) -> String {
    json!({
        "receiver": QUOTE_RECEIVER,
        "slippage": 0.01,
        "enableAggregator": true,
        "aggregators": ["kyberswap"],
        "inputs": [{ "token": from, "amount": amount.to_string() }],
        "outputs": [to],
    })
    .to_string()
}

/// Pendle lists the best route first.
pub fn parse_quote(json: &str) -> Result<Quote, ApiError> {
    let raw: RawQuote = serde_json::from_str(json)?;
    let route = raw.routes.into_iter().next().ok_or(ApiError::BadQuote)?;
    let received = route
        .outputs
        .first()
        .and_then(|output| output.amount.parse().ok())
        .ok_or(ApiError::BadQuote)?;
    let pendle_input = pendle_input(&route.contract);
    let data = route.data.unwrap_or_default();
    Ok(Quote {
        received,
        pendle_fee: data.fee.and_then(|fee| fee.usd),
        external_impact: data
            .price_impact
            .and_then(|impact| impact.external_price_impact),
        pendle_input,
    })
}

fn pendle_input(contract: &serde_json::Value) -> Option<String> {
    contract
        .get("contractCallParams")?
        .as_array()?
        .iter()
        .find_map(|param| param.get("tokenMintSy")?.as_str())
        .map(normalize_address)
}

/// Pendle rejects a price request with more ids than this.
const MAX_PRICE_IDS: usize = 20;

/// One URL per request, because Pendle limits the ids in each.
pub fn price_urls(addresses: &BTreeSet<String>) -> Vec<String> {
    let ids: Vec<String> = addresses.iter().map(|a| format!("1-{a}")).collect();
    ids.chunks(MAX_PRICE_IDS)
        .map(|ids| {
            format!(
                "https://api-v2.pendle.finance/core/v1/prices/assets?ids={}",
                ids.join(",")
            )
        })
        .collect()
}

/// Joins the prices of all requests. A failed request is left out with a warning.
pub fn merge_prices(results: Vec<Result<HashMap<String, f64>, ApiError>>) -> HashMap<String, f64> {
    let mut prices = HashMap::new();
    for result in results {
        match result {
            Ok(group) => prices.extend(group),
            Err(error) => warn!("Could not load a group of Pendle prices: {error}"),
        }
    }
    prices
}

/// What can't be loaded is left out.
pub async fn load_prices(
    http: &reqwest::Client,
    addresses: &BTreeSet<String>,
) -> HashMap<String, f64> {
    let requests = price_urls(addresses)
        .into_iter()
        .map(|url| async move { parse_prices(&get_text(http, &url).await?) });
    merge_prices(futures::future::join_all(requests).await)
}

/// Only asks for a quote. Nothing is signed or sent to the chain.
pub async fn load_quote(
    http: &reqwest::Client,
    from: &str,
    amount: u128,
    to: &str,
) -> Result<Quote, ApiError> {
    let url = "https://api-v2.pendle.finance/core/v3/sdk/1/convert";
    let body = quote_request(from, amount, to);
    parse_quote(&post_json(http, url, body).await?)
}
