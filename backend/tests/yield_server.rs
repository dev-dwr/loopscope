use std::collections::HashMap;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use backend::calc::Gas;
use backend::clients::{ApiError, http_client, rpc};
use backend::domain::{LoanInfo, MatchedMarket, MorphoMarket, Offer, PendleMarket, Token};
use backend::scanner::{Hidden, Scan};
use backend::server::router;
use backend::yield_loops::{Comparison, YieldScan};
use backend::yield_server::{YieldError, YieldLoopsResponse};
use backend::yield_tokens::YIELD_TOKENS;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn get(uri: &str) -> Response {
    let request = Request::get(uri).body(Body::empty()).unwrap();
    router(http_client().unwrap(), rpc::DEFAULT_URL.to_string(), None)
        .oneshot(request)
        .await
        .unwrap()
}

async fn error_message(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    json["error"].as_str().unwrap().to_string()
}

fn complete_offer() -> Offer {
    Offer {
        market: MatchedMarket {
            morpho: MorphoMarket {
                market_id: "0x01".to_string(),
                loan_token: "0xa0b8".to_string(),
                collateral_token: "0xaa".to_string(),
                oracle: "0xoracle".to_string(),
                max_ltv: 0.915,
            },
            pendle: PendleMarket {
                name: "strUSD".to_string(),
                expiry: "2027-04-01T00:00:00Z".parse().unwrap(),
                pt: "0xaa".to_string(),
                pt_yield: Some(0.1),
                payout_token: Some("0xaa".to_string()),
                payout_rate: Some(0.98),
            },
        },
        loan: LoanInfo {
            apy_after_loan: Some(0.08),
            available_usd: Some(320_524.0),
        },
        drop_to_liquidation: Some(0.125),
        start_swap_cost: Some(1.0),
        entry_cost: Some(-6.0),
        entry_parts: None,
        pendle_input: None,
        payout_value: Some(5_126.0),
        exit_value: Some(5_108.0),
        debt_at_expiry: Some(4_082.0),
        average_rate: None,
    }
}

/// What the scanner gives for a market that it gets no quotes for.
fn offer_without_quotes(pt_yield: Option<f64>, apy_after_loan: Option<f64>) -> Offer {
    let mut offer = complete_offer();
    offer.market.pendle.pt_yield = pt_yield;
    offer.loan.apy_after_loan = apy_after_loan;
    offer.drop_to_liquidation = None;
    offer.entry_cost = None;
    offer.payout_value = None;
    offer.exit_value = None;
    offer
}

fn to_json(offer: Offer) -> Value {
    scan_to_json(&scan_of(vec![offer]))
}

fn scan_to_json(result: &YieldScan) -> Value {
    serde_json::to_value(YieldLoopsResponse::new(result, 1_000.0, 5.0, 90)).unwrap()
}

fn scan_of(offers: Vec<Offer>) -> YieldScan {
    let token = |symbol: &str| Token {
        symbol: symbol.to_string(),
        decimals: 18,
    };
    YieldScan {
        scan: Scan {
            offers,
            tokens: HashMap::from([
                ("0xaa".to_string(), token("strUSD")),
                ("0xa0b8".to_string(), token("DAI")),
            ]),
            gas: Some(Gas {
                price_gwei: 1.0,
                eth_price: 2_000.0,
            }),
            hidden: Hidden {
                leverage_too_high: 1,
                loan_too_big: 2,
                liquidated: 3,
            },
            now: "2027-01-01T00:00:00.123456Z".parse().unwrap(),
        },
        comparisons: HashMap::from([(
            "0x01".to_string(),
            Comparison {
                yields: [Some(0.1), Some(0.11), None],
                borrow_rates: [Some(0.07), Some(0.12), Some(0.09)],
            },
        )]),
    }
}

fn assert_close(actual: &Value, expected: f64) {
    let actual = actual.as_f64().expect("not a number");
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

// Inputs

#[tokio::test]
async fn days_must_be_a_whole_number_from_1_to_365() {
    for days in ["0", "366", "-1", "1.5", "abc", ""] {
        // Arrange
        let uri = format!("/api/yield-loops?amount=1000&leverage=5&days={days}");

        // Act
        let response = get(&uri).await;

        // Assert
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{days}");
        let message = error_message(response).await;
        assert!(
            message.starts_with("days must be a whole number from 1 to 365"),
            "{message}"
        );
    }
}

#[tokio::test]
async fn every_input_is_needed_and_checked() {
    let cases = [
        ("leverage=5&days=90", "amount is missing"),
        ("amount=1000&days=90", "leverage is missing"),
        ("amount=1000&leverage=5", "days is missing"),
        ("amount=0&leverage=5&days=90", "amount must be above 0"),
        ("amount=1000&leverage=0.5&days=90", "leverage must be 1"),
    ];
    for (query, expected) in cases {
        // Act
        let response = get(&format!("/api/yield-loops?{query}")).await;

        // Assert
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{query}");
        let message = error_message(response).await;
        assert!(message.starts_with(expected), "{message}");
    }
}

#[tokio::test]
async fn a_failed_scan_is_a_bad_gateway() {
    // Arrange
    let error = YieldError::Scan(Arc::new(ApiError::BadQuote));

    // Act
    let response = error.into_response();

    // Assert
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert_eq!(
        error_message(response).await,
        "could not load the markets or the token values"
    );
}

// JSON

#[test]
fn response_has_the_inputs_the_gas_and_the_hidden_counts() {
    // Act
    let json = to_json(complete_offer());

    // Assert
    assert_eq!(json["amount"], 1_000.0);
    assert_eq!(json["leverage"], 5.0);
    assert_eq!(json["days"], 90);
    assert_eq!(json["loan"], 4_000.0);
    assert_eq!(json["scanned_at"], "2027-01-01T00:00:00Z");
    assert_close(&json["gas"]["entry_cost"], 2.86);
    assert_close(&json["gas"]["exit_cost"], 2.14);
    assert_eq!(
        json["hidden"],
        json!({"leverage_too_high": 1, "loan_too_big": 2, "liquidated": 3})
    );
}

/// Only the sum of entry and exit is shown.
#[test]
fn the_gain_minus_all_costs_is_the_profit() {
    // Act
    let json = to_json(complete_offer());

    // Assert
    let row = &json["loops"][0];
    assert_eq!(row["token"], "strUSD");
    assert_eq!(row["loan_token"], "DAI");
    assert_close(&row["yield_gain"], 121.0);
    assert_close(&row["start_swap_cost"], 1.0);
    assert_close(&row["swap_costs"], 12.0);
    assert_close(&row["interest"], 82.0);
    assert_close(&row["end_swap_cost"], 1.026);
    assert_close(&row["profit"], 121.0 - 1.0 - 12.0 - 82.0 - 1.026);
    assert_close(&row["profit_after_gas"], 24.974 - 5.0);
    assert_eq!(row["drop_to_liquidation"], 0.125);
    assert!(row["profit_at_double_rate"].as_f64() < row["profit_after_gas"].as_f64());
    assert!(row.get("entry_cost").is_none());
    assert!(row.get("exit_cost").is_none());
}

#[test]
fn every_period_has_its_yield_rate_and_gap() {
    // Act
    let json = to_json(complete_offer());

    // Assert
    let periods = &json["loops"][0]["periods"];
    assert_eq!(periods[0]["days"], 7);
    assert_eq!(periods[0]["yield"], 0.1);
    assert_eq!(periods[0]["borrow_rate"], 0.07);
    assert_close(&periods[0]["gap"], 0.03);
    assert_eq!(periods[1]["days"], 30);
    assert_close(&periods[1]["gap"], -0.01);
    assert_eq!(
        periods[2],
        json!({"days": 90, "yield": null, "borrow_rate": 0.09, "gap": null})
    );
}

#[test]
fn loan_costs_more_says_why_there_is_no_profit() {
    // Arrange
    let offer = offer_without_quotes(Some(0.05), Some(0.06));

    // Act
    let json = to_json(offer);

    // Assert
    let row = &json["loops"][0];
    assert_eq!(row["loan_costs_more"], true);
    assert_eq!(row["profit"], Value::Null);
    assert_eq!(row["profit_after_gas"], Value::Null);
    assert_eq!(row["swap_costs"], Value::Null);
}

#[test]
fn loan_costs_more_is_false_or_unknown_otherwise() {
    // Arrange
    let cheaper = complete_offer();
    let no_yield = offer_without_quotes(None, Some(0.06));
    let no_rate = offer_without_quotes(Some(0.05), None);

    // Act
    let values =
        [cheaper, no_yield, no_rate].map(|o| to_json(o)["loops"][0]["loan_costs_more"].clone());

    // Assert
    assert_eq!(values, [json!(false), Value::Null, Value::Null]);
}

#[test]
fn every_loop_shows_if_the_loan_is_worth_it() {
    // Act
    let json = to_json(complete_offer());

    // Assert
    let row = &json["loops"][0];
    let hold_profit = (121.0 - 12.0) / 5.0;
    let extra_costs = 1.0 + 12.0 + 1.026 + 5.0 - 12.0 / 5.0;
    let extra_gain = 121.0 * 0.8 - 82.0;
    assert_close(&row["hold_profit"], hold_profit);
    assert_close(&row["loan_adds"], 24.974 - 5.0 - hold_profit);
    assert_close(
        &row["days_to_beat_holding"],
        extra_costs / extra_gain * 90.0,
    );
    assert!(row["profit_at_half_yield"].as_f64() < row["profit_after_gas"].as_f64());
    assert!(row.get("break_even_days").is_none());
}

#[test]
fn loops_are_sorted_by_what_the_loan_adds() {
    // Arrange
    let with_debt = |id: &str, debt: f64| {
        let mut offer = complete_offer();
        offer.market.morpho.market_id = id.to_string();
        offer.debt_at_expiry = Some(debt);
        offer
    };
    let mut unknown = offer_without_quotes(Some(0.05), Some(0.06));
    unknown.market.morpho.market_id = "unknown".to_string();
    let offers = vec![
        unknown,
        with_debt("worst", 4_200.0),
        with_debt("best", 4_050.0),
        with_debt("middle", 4_082.0),
    ];

    // Act
    let json = scan_to_json(&scan_of(offers));

    // Assert
    let loops = json["loops"].as_array().unwrap();
    let ids: Vec<_> = loops.iter().map(|row| &row["market_id"]).collect();
    assert_eq!(ids, ["best", "middle", "worst", "unknown"]);
}

#[test]
fn without_quotes_the_value_of_the_loan_is_null() {
    // Act
    let json = to_json(offer_without_quotes(Some(0.05), Some(0.06)));

    // Assert
    for field in [
        "hold_profit",
        "loan_adds",
        "profit_at_half_yield",
        "days_to_beat_holding",
    ] {
        assert_eq!(json["loops"][0].get(field), Some(&Value::Null), "{field}");
    }
}

#[test]
fn without_gas_the_value_of_the_loan_is_before_gas() {
    // Arrange
    let mut result = scan_of(vec![complete_offer()]);
    result.scan.gas = None;

    // Act
    let json = scan_to_json(&result);

    // Assert
    let row = &json["loops"][0];
    assert_eq!(row["profit_after_gas"], Value::Null);
    assert_close(&row["loan_adds"], 24.974 - 21.8);
}

#[test]
fn the_exit_wait_is_the_one_of_the_token() {
    // Arrange
    let token = &YIELD_TOKENS[5];
    let mut known = complete_offer();
    known.market.pendle.pt = token.address.to_string();

    // Act
    let values =
        [known, complete_offer()].map(|offer| to_json(offer)["loops"][0]["exit_wait"].clone());

    // Assert
    assert_eq!(values, [json!(token.exit_wait), Value::Null]);
}
