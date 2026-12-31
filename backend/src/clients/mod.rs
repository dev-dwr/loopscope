//code shared by the API clients
pub mod morpho;
pub mod pendle;
pub mod rpc;

use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use thiserror::Error;

const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("unexpected JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("incomplete {api} list: stopped at {loaded} markets")]
    Incomplete { api: &'static str, loaded: usize },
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
