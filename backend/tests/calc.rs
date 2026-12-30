use backend::calc::{debt, drop_to_liquidation, ltv};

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
