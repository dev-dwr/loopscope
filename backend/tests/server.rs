use std::collections::HashMap;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use backend::clients::{ApiError, http_client};
use backend::domain::{
    AverageRate, LoanInfo, MatchedMarket, MorphoMarket, Offer, PendleMarket, Token,
};
use backend::scanner::{Hidden, Scan};
use backend::server::{LoopsResponse, ServerError, router};
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Value, json};
use tower::ServiceExt;

const MARKET_ID: &str = "0x0c93c623fd2a78a20c93c623fd2a78a20c93c623fd2a78a20c93c623fd2a78a2";

async fn get(uri: &str) -> Response {
    let request = Request::get(uri).body(Body::empty()).unwrap();
    router(http_client().unwrap())
        .oneshot(request)
        .await
        .unwrap()
}

async fn body(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

async fn error_message(response: Response) -> String {
    let json: Value = serde_json::from_str(&body(response).await).unwrap();
    json["error"].as_str().unwrap().to_string()
}

fn now() -> DateTime<Utc> {
    "2027-01-01T00:00:00.123456Z".parse().unwrap()
}

/// Only the values that are always known.
fn offer() -> Offer {
    Offer {
        market: MatchedMarket {
            morpho: MorphoMarket {
                market_id: MARKET_ID.to_string(),
                loan_token: "0xa0b8".to_string(),
                collateral_token: "0xaa".to_string(),
                oracle: "0xoracle".to_string(),
                max_ltv: 0.915,
            },
            pendle: PendleMarket {
                name: "siUSD".to_string(),
                address: "0xp1".to_string(),
                expiry: "2027-01-07T00:00:00Z".parse().unwrap(),
                pt: "0xaa".to_string(),
                pt_yield: None,
                payout_token: None,
                payout_rate: None,
            },
        },
        loan: LoanInfo::default(),
        drop_to_liquidation: None,
        entry_cost: None,
        exit_value: None,
        debt_at_expiry: None,
        average_rate: None,
    }
}

fn complete_offer() -> Offer {
    Offer {
        market: MatchedMarket {
            pendle: PendleMarket {
                pt_yield: Some(0.082),
                ..offer().market.pendle
            },
            ..offer().market
        },
        loan: LoanInfo {
            apy_after_loan: Some(0.0466),
            available_usd: Some(320_524.0),
        },
        drop_to_liquidation: Some(0.125),
        entry_cost: Some(6.5),
        exit_value: Some(5_080.0),
        debt_at_expiry: Some(4_005.0),
        average_rate: Some(AverageRate {
            apy: 0.06,
            days: 27.5,
        }),
    }
}

fn tokens() -> HashMap<String, Token> {
    let usdc = Token {
        symbol: "USDC".to_string(),
        decimals: 6,
    };
    let pt = Token {
        symbol: "PT-siUSD-7JAN2027".to_string(),
        decimals: 18,
    };
    HashMap::from([("0xa0b8".to_string(), usdc), ("0xaa".to_string(), pt)])
}

fn scan(offer: Offer, tokens: HashMap<String, Token>) -> Scan {
    Scan {
        offers: vec![offer],
        tokens,
        hidden: Hidden {
            leverage_too_high: 12,
            loan_too_big: 3,
            liquidated: 1,
        },
        now: now(),
    }
}

fn to_json(scan: &Scan) -> Value {
    serde_json::to_value(LoopsResponse::new(scan, 1_000.0, 5.0)).unwrap()
}

#[tokio::test]
async fn health_returns_ok() {
    // Arrange
    let uri = "/api/health";

    // Act
    let response = get(uri).await;

    // Assert
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body(response).await, "ok");
}

#[tokio::test]
async fn bad_inputs_return_400_with_a_clear_message() {
    // Arrange
    let cases = [
        ("", "amount is missing"),
        ("?leverage=5", "amount is missing"),
        ("?amount=1000", "leverage is missing"),
        (
            "?amount=abc&leverage=5",
            "amount must be a number, got \"abc\"",
        ),
        ("?amount=&leverage=5", "amount must be a number, got \"\""),
        (
            "?amount=NaN&leverage=5",
            "amount must be a number, got \"NaN\"",
        ),
        (
            "?amount=1000&leverage=inf",
            "leverage must be a number, got \"inf\"",
        ),
        ("?amount=0&leverage=5", "amount must be above 0, got 0"),
        ("?amount=-1&leverage=5", "amount must be above 0, got -1"),
        (
            "?amount=1000&leverage=0.5",
            "leverage must be 1 or more, got 0.5",
        ),
    ];

    for (query, expected) in cases {
        // Act
        let response = get(&format!("/api/loops{query}")).await;

        // Assert
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(error_message(response).await, expected, "{query}");
    }
}

#[tokio::test]
async fn failed_scan_returns_502() {
    // Arrange
    let error = ServerError::Scan(Arc::new(ApiError::Incomplete {
        api: "Morpho",
        loaded: 0,
    }));

    // Act
    let response = error.into_response();

    // Assert
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert_eq!(
        error_message(response).await,
        "could not load the markets from Morpho or Pendle"
    );
}

#[test]
fn response_has_the_inputs_the_time_and_the_hidden_counts() {
    // Arrange
    let scan = scan(offer(), tokens());

    // Act
    let mut json = to_json(&scan);

    // Assert
    json.as_object_mut().unwrap().remove("loops");
    assert_eq!(
        json,
        json!({
            "amount": 1000.0,
            "leverage": 5.0,
            "loan": 4000.0,
            "scanned_at": "2027-01-01T00:00:00Z",
            "hidden": { "leverage_too_high": 12, "loan_too_big": 3, "liquidated": 1 },
        })
    );
}

#[test]
fn complete_loop_has_every_value_as_a_plain_number() {
    // Arrange
    let offer = Offer {
        market: MatchedMarket {
            pendle: PendleMarket {
                // Exactly one year, so the yearly profit is easy to check.
                expiry: now() + TimeDelta::days(365),
                ..complete_offer().market.pendle
            },
            ..complete_offer().market
        },
        ..complete_offer()
    };
    let scan = scan(offer, tokens());

    // Act
    let json = to_json(&scan);

    // Assert
    let row = &json["loops"][0];
    assert_eq!(row["market_id"], MARKET_ID);
    assert_eq!(row["pt"], "PT-siUSD-7JAN2027");
    assert_eq!(row["loan_token"], "USDC");
    assert_eq!(row["days_left"], 365);
    assert_eq!(row["drop_to_liquidation"], 0.125);
    assert_eq!(row["pt_yield"], 0.082);
    assert_eq!(row["apy_after_loan"], 0.0466);
    assert_eq!(row["entry_cost"], 6.5);
    assert_eq!(row["exit_value"], 5080.0);
    assert_eq!(row["debt_at_expiry"], 4005.0);
    assert_eq!(row["profit"], 75.0);
    assert_eq!(row["average_apy"], 0.06);
    assert_eq!(row["average_apy_days"], 27.5);
    let close = |key: &str, expected: f64| {
        let actual = row[key].as_f64().unwrap();
        assert!((actual - expected).abs() < 1e-3, "{key}: {actual}");
    };
    // 75 / 1000
    close("profit_per_year", 0.075);
    // (5080 - 1000) / 4000 - 1
    close("break_even_apy", 0.02);
    // 4080 - 4000 * 1.0932
    close("profit_at_double_rate", -292.8);
    // 4080 - 4000 * 1.06
    close("profit_at_average_apy", -160.0);
}

#[test]
fn missing_average_rate_is_null_only_in_its_three_values() {
    // Arrange
    let offer = Offer {
        average_rate: None,
        ..complete_offer()
    };
    let scan = scan(offer, tokens());

    // Act
    let json = to_json(&scan);

    // Assert
    let row = json["loops"][0].as_object().unwrap();
    let mut missing: Vec<&str> = row
        .iter()
        .filter(|(_, value)| value.is_null())
        .map(|(key, _)| key.as_str())
        .collect();
    missing.sort_unstable();
    assert_eq!(
        missing,
        ["average_apy", "average_apy_days", "profit_at_average_apy"]
    );
    assert_eq!(row["profit"], 75.0);
}

#[test]
fn missing_values_are_null_and_names_fall_back() {
    // Arrange
    let scan = scan(offer(), HashMap::new());

    // Act
    let json = to_json(&scan);

    // Assert
    assert_eq!(
        json["loops"][0],
        json!({
            "market_id": MARKET_ID,
            "pt": "siUSD",
            "loan_token": "0xa0b8",
            "expiry": "2027-01-07T00:00:00Z",
            "days_left": 5,
            "drop_to_liquidation": null,
            "pt_yield": null,
            "apy_after_loan": null,
            "entry_cost": null,
            "exit_value": null,
            "debt_at_expiry": null,
            "profit": null,
            "profit_per_year": null,
            "break_even_apy": null,
            "profit_at_double_rate": null,
            "average_apy": null,
            "average_apy_days": null,
            "profit_at_average_apy": null,
        })
    );
}
