use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use backend::calc::{EntryParts, Gas};
use backend::clients::{ApiError, http_client, rpc};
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
    get_from(uri, None).await
}

/// The server also serves the files in `tests/fixtures/static`.
async fn get_with_static_dir(uri: &str) -> Response {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/static");
    get_from(uri, Some(PathBuf::from(dir))).await
}

async fn get_from(uri: &str, static_dir: Option<PathBuf>) -> Response {
    let request = Request::get(uri).body(Body::empty()).unwrap();
    router(
        http_client().unwrap(),
        rpc::DEFAULT_URL.to_string(),
        static_dir,
    )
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
        start_swap_cost: None,
        entry_cost: None,
        entry_parts: None,
        pendle_input: None,
        payout_value: None,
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
        start_swap_cost: Some(0.0),
        entry_cost: Some(6.5),
        entry_parts: Some(EntryParts {
            token_swap: 2.0,
            pendle_fee: 4.0,
            price_impact: 0.5,
        }),
        pendle_input: Some("0xbb".to_string()),
        payout_value: Some(5_079.0),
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
    let usd3 = Token {
        symbol: "USD3".to_string(),
        decimals: 6,
    };
    HashMap::from([
        ("0xa0b8".to_string(), usdc),
        ("0xaa".to_string(), pt),
        ("0xbb".to_string(), usd3),
    ])
}

fn scan(offer: Offer, tokens: HashMap<String, Token>) -> Scan {
    Scan {
        offers: vec![offer],
        tokens,
        gas: None,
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
async fn static_dir_serves_the_page_next_to_the_api() {
    // Act
    let page = get_with_static_dir("/").await;
    let health = get_with_static_dir("/api/health").await;

    // Assert
    assert_eq!(page.status(), StatusCode::OK);
    assert_eq!(page.headers()["content-type"], "text/html");
    assert!(body(page).await.contains("test page"));
    assert_eq!(health.status(), StatusCode::OK);
    assert_eq!(body(health).await, "ok");
}

#[tokio::test]
async fn unknown_addresses_return_404() {
    for uri in ["/api", "/api/", "/api/unknown", "/api/loops/1", "/unknown"] {
        // Act
        let response = get_with_static_dir(uri).await;

        // Assert
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
        assert!(!body(response).await.contains("test page"), "{uri}");
    }
}

#[tokio::test]
async fn without_static_dir_there_is_no_page() {
    // Act
    let response = get("/").await;

    // Assert
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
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
            "gas": null,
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
    assert_eq!(row["start_swap_cost"], 0.0);
    assert_eq!(row["token_swap_cost"], 2.0);
    assert_eq!(row["token_swap_to"], "USD3");
    assert_eq!(row["pendle_fee"], 4.0);
    assert_eq!(row["price_impact"], 0.5);
    assert_eq!(row["exit_cost"], -1.0);
    assert_eq!(row["interest"], 5.0);
    assert_eq!(row["end_swap_cost"], 0.0);
    // 5079 - (5000 - 6.5)
    assert_eq!(row["pt_gain"], 85.5);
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
fn token_swap_has_no_name_when_the_token_is_unknown_or_the_loan_token() {
    // Arrange
    let inputs = [None, Some("0xunknown"), Some("0xa0b8")];

    for input in inputs {
        let offer = Offer {
            pendle_input: input.map(str::to_string),
            ..complete_offer()
        };

        // Act
        let json = to_json(&scan(offer, tokens()));

        // Assert
        assert_eq!(json["loops"][0]["token_swap_to"], Value::Null, "{input:?}");
    }
}

/// 1,000 gwei x 1.43 and 1.07 million gas = 1.43 and 1.07 ETH.
#[test]
fn gas_is_in_every_profit_number_except_the_profit_before_gas() {
    // Arrange
    let mut offer = complete_offer();
    offer.market.pendle.expiry = now() + TimeDelta::days(365);
    let mut scan = scan(offer, tokens());
    scan.gas = Some(Gas {
        price_gwei: 1_000.0,
        eth_price: 10.0,
    });

    // Act
    let json = to_json(&scan);

    // Assert
    let close = |actual: &Value, expected: f64| {
        let number = actual.as_f64().unwrap();
        assert!((number - expected).abs() < 1e-3, "{expected}: {number}");
    };
    close(&json["gas"]["price_gwei"], 1_000.0);
    close(&json["gas"]["eth_price"], 10.0);
    close(&json["gas"]["entry_cost"], 14.3);
    close(&json["gas"]["exit_cost"], 10.7);
    let row = &json["loops"][0];
    close(&row["profit"], 75.0);
    close(&row["profit_after_gas"], 50.0);
    close(&row["profit_per_year"], 0.05);
    // (5080 - 1000 - 25) / 4000 - 1
    close(&row["break_even_apy"], 0.01375);
    close(&row["profit_at_double_rate"], -317.8);
    close(&row["profit_at_average_apy"], -185.0);
}

#[test]
fn missing_average_rate_and_gas_are_null_only_in_their_own_values() {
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
        [
            "average_apy",
            "average_apy_days",
            "profit_after_gas",
            "profit_at_average_apy"
        ]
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
            "pt_gain": null,
            "start_swap_cost": null,
            "entry_cost": null,
            "token_swap_cost": null,
            "token_swap_to": null,
            "pendle_fee": null,
            "price_impact": null,
            "exit_cost": null,
            "interest": null,
            "end_swap_cost": null,
            "exit_value": null,
            "debt_at_expiry": null,
            "profit": null,
            "profit_after_gas": null,
            "profit_per_year": null,
            "break_even_apy": null,
            "profit_at_double_rate": null,
            "average_apy": null,
            "average_apy_days": null,
            "profit_at_average_apy": null,
        })
    );
}
