//ethereum node that also has old blocks
use serde::Deserialize;
use serde::de::{DeserializeOwned, Error};
use serde_json::{Value, json};

use super::{ApiError, post_json};

/// Free and without a key.
pub const DEFAULT_URL: &str = "https://gateway.tenderly.co/public/mainnet";

/// Ethereum makes a block every 12 seconds. Some are missed, so this is not exact.
const BLOCKS_PER_DAY: u64 = 7200;

/// The hex digits of one number in an answer.
const NUMBER_DIGITS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    pub number: u64,
    /// In seconds.
    pub timestamp: i64,
}

#[derive(Deserialize)]
struct RawResponse<T> {
    result: Option<T>,
    error: Option<RawError>,
}

#[derive(Deserialize)]
struct RawError {
    code: i64,
}

#[derive(Deserialize)]
struct RawBlock {
    number: String,
    timestamp: String,
}

/// The default if `url` is missing or empty.
pub fn url_or_default(url: Option<String>) -> String {
    url.filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_URL.to_string())
}

/// The number of the block from about this many days before `latest`.
pub fn block_days_ago(latest: u64, days: u64) -> u64 {
    latest.saturating_sub(days * BLOCKS_PER_DAY)
}

pub fn parse_block(json: &str) -> Result<Block, ApiError> {
    let raw: RawBlock = parse_result(json)?;
    Ok(Block {
        number: parse_hex(&raw.number)?,
        timestamp: parse_hex(&raw.timestamp)? as i64,
    })
}

/// The value that a contract gave. `None` if the contract did not exist yet or the value is 0.
pub fn parse_value(json: &str) -> Result<Option<f64>, ApiError> {
    let text: String = parse_result(json)?;
    if text == "0x" {
        return Ok(None);
    }
    let digits = text
        .strip_prefix("0x")
        .filter(|digits| digits.len() == NUMBER_DIGITS)
        .ok_or_else(|| bad_answer("the value is not one number"))?;
    // The value can be bigger than a u128, so it is read as a float.
    let value = digits.chars().try_fold(0.0, |value, digit| {
        Some(value * 16.0 + f64::from(digit.to_digit(16)?))
    });
    let value = value.ok_or_else(|| bad_answer("the value is not a hex number"))?;
    Ok((value > 0.0).then_some(value))
}

/// Leaves out the message of an error, because it can have the address of the node in it.
fn parse_result<T: DeserializeOwned>(json: &str) -> Result<T, ApiError> {
    let raw: RawResponse<T> = serde_json::from_str(json)?;
    if let Some(error) = raw.error {
        return Err(bad_answer(&format!("the node gave error {}", error.code)));
    }
    raw.result
        .ok_or_else(|| bad_answer("the node gave no result"))
}

fn parse_hex(text: &str) -> Result<u64, ApiError> {
    text.strip_prefix("0x")
        .and_then(|digits| u64::from_str_radix(digits, 16).ok())
        .ok_or_else(|| bad_answer("the block has a bad number"))
}

fn bad_answer(reason: &str) -> ApiError {
    ApiError::Json(serde_json::Error::custom(reason))
}

/// Asks a contract for its value at a block. `call` is the encoded call.
pub fn value_request(contract: &str, call: &str, block: u64) -> String {
    let params = json!([{ "to": contract, "data": call }, format!("0x{block:x}")]);
    request("eth_call", params)
}

fn request(method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string()
}

pub async fn load_latest_block(http: &reqwest::Client, url: &str) -> Result<Block, ApiError> {
    let body = request("eth_getBlockByNumber", json!(["latest", false]));
    parse_block(&post(http, url, body).await?)
}

pub async fn load_block(http: &reqwest::Client, url: &str, number: u64) -> Result<Block, ApiError> {
    let params = json!([format!("0x{number:x}"), false]);
    parse_block(&post(http, url, request("eth_getBlockByNumber", params)).await?)
}

pub async fn load_value(
    http: &reqwest::Client,
    url: &str,
    contract: &str,
    call: &str,
    block: u64,
) -> Result<Option<f64>, ApiError> {
    parse_value(&post(http, url, value_request(contract, call, block)).await?)
}

/// The errors leave out `url`, because it can have an API key in it.
async fn post(http: &reqwest::Client, url: &str, body: String) -> Result<String, ApiError> {
    post_json(http, url, body)
        .await
        .map_err(|error| match error {
            ApiError::Http(error) => ApiError::Http(error.without_url()),
            other => other,
        })
}
