//average borrow rates from the morpho api
use serde::Deserialize;

use super::{ApiError, get_text};
use crate::yields::PeriodApys;

#[derive(Deserialize)]
struct RawResponse {
    data: RawAverages,
}

#[derive(Deserialize)]
struct RawAverages {
    borrow_apy_averages: RawPeriods,
}

#[derive(Deserialize)]
struct RawPeriods {
    #[serde(rename = "7d")]
    week: Option<f64>,
    #[serde(rename = "30d")]
    month: Option<f64>,
    #[serde(rename = "90d")]
    quarter: Option<f64>,
}

/// The average borrow APY of 7, 30 and 90 days. A young market doesn't have all of them.
pub fn parse_borrow_averages(json: &str) -> Result<PeriodApys, ApiError> {
    let raw: RawResponse = serde_json::from_str(json)?;
    let averages = raw.data.borrow_apy_averages;
    Ok([averages.week, averages.month, averages.quarter])
}

pub async fn load_borrow_averages(
    http: &reqwest::Client,
    market_id: &str,
) -> Result<PeriodApys, ApiError> {
    let url = format!("https://api.morpho.org/v0/blue/markets/1:{market_id}/apy-averages");
    parse_borrow_averages(&get_text(http, &url).await?)
}
