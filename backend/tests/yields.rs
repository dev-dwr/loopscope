use std::collections::HashSet;

use backend::domain::normalize_address;
use backend::yield_tokens::{CONVERT_TO_ASSETS, ORACLE_PRICE, YIELD_TOKENS};
use backend::yields::{TokenValue, gaps, profit_yield, token_yields};

const SECONDS_PER_DAY: f64 = 86_400.0;

fn assert_close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("the value is unknown");
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

/// The value of a token this many days after the start.
fn value_at(day: f64, value: f64) -> Option<TokenValue> {
    Some(TokenValue {
        timestamp: (day * SECONDS_PER_DAY) as i64,
        value,
    })
}

// token_yields

#[test]
fn yield_is_the_growth_for_a_year() {
    // Arrange
    let now = value_at(100.0, 1.1);
    let past = [
        value_at(93.0, 1.09),
        value_at(70.0, 1.05),
        value_at(10.0, 1.0),
    ];

    // Act
    let yields = token_yields(now, past);

    // Assert
    assert_close(yields[0], (1.1_f64 / 1.09).powf(365.0 / 7.0) - 1.0);
    assert_close(yields[1], (1.1_f64 / 1.05).powf(365.0 / 30.0) - 1.0);
    assert_close(yields[2], 1.1_f64.powf(365.0 / 90.0) - 1.0);
}

/// The block from "7 days ago" is only about 7 days old.
#[test]
fn yield_uses_the_real_time_between_the_blocks() {
    // Arrange
    let now = value_at(7.5, 1.01);
    let past = [value_at(0.0, 1.0), None, None];

    // Act
    let yields = token_yields(now, past);

    // Assert
    assert_close(yields[0], 1.01_f64.powf(365.0 / 7.5) - 1.0);
}

#[test]
fn a_token_that_lost_value_has_a_negative_yield() {
    // Arrange
    let now = value_at(365.0, 0.9);
    let past = [None, None, value_at(0.0, 1.0)];

    // Act
    let yields = token_yields(now, past);

    // Assert
    assert_close(yields[2], -0.1);
}

#[test]
fn a_missing_old_value_only_hides_its_own_period() {
    // Arrange
    let now = value_at(100.0, 1.1);
    let past = [value_at(93.0, 1.09), value_at(70.0, 1.05), None];

    // Act
    let yields = token_yields(now, past);

    // Assert
    assert_eq!(yields.map(|y| y.is_some()), [true, true, false]);
}

#[test]
fn without_a_value_now_every_yield_is_unknown() {
    // Arrange
    let past = [value_at(0.0, 1.0); 3];

    // Act
    let yields = token_yields(None, past);

    // Assert
    assert_eq!(yields, [None; 3]);
}

#[test]
fn without_time_between_the_values_the_yield_is_unknown() {
    // Arrange
    let now = value_at(5.0, 1.1);
    let past = [value_at(5.0, 1.0); 3];

    // Act
    let yields = token_yields(now, past);

    // Assert
    assert_eq!(yields, [None; 3]);
}

// profit_yield

#[test]
fn profit_uses_the_lower_of_7_and_30_days() {
    // Arrange
    let lower_7 = [Some(0.04), Some(0.05), Some(0.06)];
    let lower_30 = [Some(0.05), Some(0.04), Some(0.06)];

    // Act
    let results = [lower_7, lower_30].map(profit_yield);

    // Assert
    assert_eq!(results, [Some(0.04), Some(0.04)]);
}

#[test]
fn profit_ignores_90_days() {
    // Arrange
    let low_90 = [Some(0.05), Some(0.04), Some(0.01)];
    let no_90 = [Some(0.05), Some(0.04), None];

    // Act
    let results = [low_90, no_90].map(profit_yield);

    // Assert
    assert_eq!(results, [Some(0.04), Some(0.04)]);
}

#[test]
fn profit_yield_is_unknown_without_7_or_30_days() {
    // Arrange
    let no_7 = [None, Some(0.04), Some(0.06)];
    let no_30 = [Some(0.05), None, Some(0.06)];

    // Act
    let results = [no_7, no_30].map(profit_yield);

    // Assert
    assert_eq!(results, [None, None]);
}

// gaps

#[test]
fn gap_is_the_yield_minus_the_borrow_rate() {
    // Arrange
    let yields = [Some(0.05), Some(0.04), Some(0.06)];
    let borrow = [Some(0.03), Some(0.06), Some(0.06)];

    // Act
    let gaps = gaps(yields, borrow);

    // Assert
    assert_close(gaps[0], 0.02);
    assert_close(gaps[1], -0.02);
    assert_close(gaps[2], 0.0);
}

#[test]
fn gap_is_unknown_if_one_side_is_missing() {
    // Arrange
    let yields = [None, Some(0.04), None];
    let borrow = [Some(0.03), None, None];

    // Act
    let gaps = gaps(yields, borrow);

    // Assert
    assert_eq!(gaps, [None; 3]);
}

// YIELD_TOKENS

/// Markets are found by address, and those addresses are normalized.
#[test]
fn token_addresses_are_normalized_and_unique() {
    // Act
    let addresses: HashSet<&str> = YIELD_TOKENS.iter().map(|t| t.address).collect();

    // Assert
    assert_eq!(addresses.len(), YIELD_TOKENS.len());
    for address in addresses {
        assert_eq!(address, normalize_address(address));
        assert_eq!(address.len(), 42);
    }
}

#[test]
fn only_reusd_is_read_from_an_oracle() {
    // Act
    let (from_oracle, from_token): (Vec<_>, Vec<_>) = YIELD_TOKENS
        .iter()
        .partition(|t| t.value_call == ORACLE_PRICE);

    // Assert
    assert_eq!(from_oracle.len(), 1);
    assert_eq!(from_oracle[0].symbol, "reUSD");
    for token in from_token {
        assert_eq!(token.value_call, CONVERT_TO_ASSETS);
        assert_eq!(token.value_contract, token.address);
    }
}
