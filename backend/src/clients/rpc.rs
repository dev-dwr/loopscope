//ethereum node
use serde::Deserialize;

use super::{ApiError, post_json};

/// Free and without a key.
pub const DEFAULT_URL: &str = "https://ethereum-rpc.publicnode.com";

const WEI_PER_GWEI: f64 = 1e9;

#[derive(Deserialize)]
struct RawResponse {
    result: Option<String>,
}

/// The default if `url` is missing or empty.
pub fn url_or_default(url: Option<String>) -> String {
    url.filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_URL.to_string())
}

/// The gas price in gwei. A price of 0 counts as an error.
pub fn parse_gas_price(json: &str) -> Result<f64, ApiError> {
    let raw: RawResponse = serde_json::from_str(json)?;
    raw.result
        .as_deref()
        .and_then(|text| text.strip_prefix("0x"))
        .and_then(|hex| u128::from_str_radix(hex, 16).ok())
        .filter(|wei| *wei > 0)
        .map(|wei| wei as f64 / WEI_PER_GWEI)
        .ok_or(ApiError::BadGasPrice)
}

/// The errors leave out `url`, because it can have an API key in it.
pub async fn load_gas_price(http: &reqwest::Client, url: &str) -> Result<f64, ApiError> {
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"eth_gasPrice","params":[]}"#;
    let json = post_json(http, url, body.to_string())
        .await
        .map_err(|error| match error {
            ApiError::Http(error) => ApiError::Http(error.without_url()),
            other => other,
        })?;
    parse_gas_price(&json)
}
