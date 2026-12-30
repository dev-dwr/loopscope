use backend::calc::{debt, drop_to_liquidation, ltv, oracle_price, real_ltv};

const MAX_LTV: f64 = 0.915;

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

// debt

#[test]
fn debt_is_the_borrowed_part() {
    // Arrange
    let amount = 1_000.0;
    let leverage = 5.0;

    // Act
    let result = debt(amount, leverage);

    // Assert
    assert_close(result, 4_000.0);
}

#[test]
fn debt_is_zero_without_leverage() {
    // Arrange
    let amount = 1_000.0;
    let leverage = 1.0;

    // Act
    let result = debt(amount, leverage);

    // Assert
    assert_close(result, 0.0);
}

// ltv

#[test]
fn ltv_is_zero_without_leverage() {
    // Arrange
    let leverage = 1.0;

    // Act
    let result = ltv(leverage);

    // Assert
    assert_close(result, 0.0);
}

#[test]
fn ltv_is_80_percent_at_5x() {
    // Arrange
    let leverage = 5.0;

    // Act
    let result = ltv(leverage);

    // Assert
    assert_close(result, 0.8);
}

// oracle_price

/// Real prices of PT-apxUSD in USDC, PT-apxUSD in apxUSD and PT-USD3 in USDC.
#[test]
fn oracle_price_is_scaled_by_the_decimals_of_both_tokens() {
    // Arrange
    let prices = [
        (9.67595e23, 6, 18),
        (9.76856e35, 18, 18),
        (8.92472e35, 6, 6),
    ];

    // Act
    let results = prices.map(|(raw, loan, pt)| oracle_price(raw, loan, pt));

    // Assert
    assert_close(results[0], 0.967595);
    assert_close(results[1], 0.976856);
    assert_close(results[2], 0.892472);
}

// real_ltv

#[test]
fn real_ltv_is_the_loan_divided_by_the_value_of_the_pt() {
    // Arrange
    let loan = 4_000.0;
    let pt_received = 5_000.0;
    let oracle_price = 0.9;

    // Act
    let result = real_ltv(loan, pt_received, oracle_price);

    // Assert
    assert_close(result, 0.888889);
}

/// The numbers of a real PT-USD3 quote at 5x. The simple LTV gives a drop of 6.98%.
#[test]
fn a_low_oracle_price_leaves_a_smaller_drop() {
    // Arrange
    let loan = 4_000.87;
    let ltv = real_ltv(loan, 5_260.018751, 0.892472);

    // Act
    let result = drop_to_liquidation(ltv, 0.86);

    // Assert
    assert!((result - 0.009).abs() < 1e-3, "got {result}");
}

// drop_to_liquidation

#[test]
fn drop_is_about_12_6_percent_at_5x() {
    // Arrange
    let ltv_at_5x = 0.8;

    // Act
    let result = drop_to_liquidation(ltv_at_5x, MAX_LTV);

    // Assert
    assert_close(result, 0.125683);
}

#[test]
fn drop_is_below_3_percent_at_9x() {
    // Arrange
    let ltv_at_9x = 8.0 / 9.0;

    // Act
    let result = drop_to_liquidation(ltv_at_9x, MAX_LTV);

    // Assert
    assert_close(result, 0.028537);
}

#[test]
fn drop_is_negative_when_ltv_is_above_the_max() {
    // Arrange
    let ltv_above_max = 0.95;

    // Act
    let result = drop_to_liquidation(ltv_above_max, MAX_LTV);

    // Assert
    assert!(result < 0.0);
}
