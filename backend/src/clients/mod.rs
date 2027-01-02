//code shared by the API clients
pub mod archive;
pub mod morpho;
pub mod morpho_averages;
pub mod pendle;
pub mod rpc;

use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use serde::de::DeserializeOwned;
use serde_json::Value;
use thiserror::Error;
use tracing::warn;

const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("unexpected JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("incomplete {api} list: stopped at {loaded} markets")]
    Incomplete { api: &'static str, loaded: usize },
    #[error("no market in the {api} list could be read")]
    NoMarkets { api: &'static str },
    #[error("lltv_wad is not a whole number: {0:?}")]
    BadLltv(String),
    #[error("market state has a value that is not a whole number: {0:?}")]
    BadState(String),
    #[error("oracle price is not a whole number: {0:?}")]
    BadOraclePrice(String),
    #[error("quote has no route or a bad amount")]
    BadQuote,
    #[error("the Ethereum node gave no gas price")]
    BadGasPrice,
}

pub fn http_client() -> Result<reqwest::Client, ApiError> {
    Ok(reqwest::Client::builder().timeout(TIMEOUT).build()?)
}

/// Reads each market of a list on its own. One that can't be read is skipped with a warning,
/// which has the value of `id_field` to find the market.
fn read_markets<Raw: DeserializeOwned, Market>(
    api: &str,
    id_field: &str,
    entries: Vec<Value>,
    convert: impl Fn(Raw) -> Result<Market, ApiError>,
) -> Vec<Market> {
    let mut markets = Vec::new();
    for entry in entries {
        let id = entry.get(id_field).and_then(Value::as_str);
        let id = id.unwrap_or("without an ID").to_string();
        match serde_json::from_value(entry)
            .map_err(ApiError::from)
            .and_then(&convert)
        {
            Ok(market) => markets.push(market),
            Err(error) => warn!("Skipped {api} market {id}: {error}"),
        }
    }
    markets
}

/// Downloads a page. Statuses like 429 and 500 become `ApiError::Http`.
pub async fn get_text(http: &reqwest::Client, url: &str) -> Result<String, ApiError> {
    let response = http.get(url).send().await?.error_for_status()?;
    Ok(response.text().await?)
}

/// Sends a JSON body. Statuses like 429 and 500 become `ApiError::Http`.
pub async fn post_json(
    http: &reqwest::Client,
    url: &str,
    body: String,
) -> Result<String, ApiError> {
    let request = http.post(url).header(CONTENT_TYPE, "application/json");
    let response = request.body(body).send().await?.error_for_status()?;
    Ok(response.text().await?)
}
