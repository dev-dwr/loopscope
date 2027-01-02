use backend::domain::{MorphoMarket, exact_days_left};
use backend::yield_loops::as_matched_market;
use backend::yield_tokens::YIELD_TOKENS;
use chrono::{DateTime, Utc};

fn now() -> DateTime<Utc> {
    "2027-01-01T00:00:00.123456Z".parse().unwrap()
}

fn morpho_market() -> MorphoMarket {
    MorphoMarket {
        market_id: "0x01".to_string(),
        loan_token: "0xa0b8".to_string(),
        collateral_token: YIELD_TOKENS[0].address.to_string(),
        oracle: "0xoracle".to_string(),
        max_ltv: 0.915,
    }
}

fn assert_close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("the value is unknown");
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn the_token_is_its_own_pt_and_payout() {
    // Arrange
    let token = &YIELD_TOKENS[0];

    // Act
    let market = as_matched_market(token, morpho_market(), Some(0.05), now(), 90);

    // Assert
    assert_eq!(market.pendle.name, token.symbol);
    assert_eq!(market.pendle.pt, token.address);
    assert_eq!(market.pendle.payout_token.as_deref(), Some(token.address));
    assert_eq!(market.morpho.market_id, "0x01");
}

#[test]
fn the_expiry_is_exactly_the_days_from_now() {
    // Arrange
    let token = &YIELD_TOKENS[0];

    // Act
    let days = [1, 90, 365].map(|days| {
        let market = as_matched_market(token, morpho_market(), None, now(), days);
        exact_days_left(market.pendle.expiry, now())
    });

    // Assert
    assert_eq!(days, [1.0, 90.0, 365.0]);
}

/// One payout token costs less than one token of today, because the token grows.
#[test]
fn the_payout_rate_is_one_over_the_growth() {
    // Arrange
    let token = &YIELD_TOKENS[0];

    // Act
    let year = as_matched_market(token, morpho_market(), Some(0.25), now(), 365);
    let half = as_matched_market(token, morpho_market(), Some(0.25), now(), 73);

    // Assert
    assert_close(year.pendle.pt_yield, 0.25);
    assert_close(year.pendle.payout_rate, 0.8);
    assert_close(half.pendle.payout_rate, 1.25_f64.powf(-0.2));
}

#[test]
fn without_a_yield_the_payout_rate_is_unknown() {
    // Arrange
    let token = &YIELD_TOKENS[0];

    // Act
    let market = as_matched_market(token, morpho_market(), None, now(), 90);

    // Assert
    assert_eq!(market.pendle.pt_yield, None);
    assert_eq!(market.pendle.payout_rate, None);
}
