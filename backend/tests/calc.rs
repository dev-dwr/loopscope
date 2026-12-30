use backend::calc::{CalcError, debt, drop_to_liquidation, ltv};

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
    let result = debt(amount, leverage).unwrap();

    // Assert
    assert_close(result, 4_000.0);
}

#[test]
fn debt_is_zero_without_leverage() {
    // Arrange
    let amount = 1_000.0;
    let leverage = 1.0;

    // Act
    let result = debt(amount, leverage).unwrap();

    // Assert
    assert_close(result, 0.0);
}

#[test]
fn debt_rejects_bad_amounts() {
    // Arrange
    let bad_amounts = [0.0, -1.0, f64::NAN, f64::INFINITY];

    // Act
    let results = bad_amounts.map(|amount| debt(amount, 5.0));

    // Assert
    for result in results {
        assert!(matches!(result, Err(CalcError::InvalidAmount(_))));
    }
}

#[test]
fn debt_rejects_bad_leverage() {
    // Arrange
    let bad_leverages = [0.0, 0.99, f64::NAN, f64::INFINITY];

    // Act
    let results = bad_leverages.map(|leverage| debt(1_000.0, leverage));

    // Assert
    for result in results {
        assert!(matches!(result, Err(CalcError::InvalidLeverage(_))));
    }
}

// ltv

#[test]
fn ltv_is_zero_without_leverage() {
    // Arrange
    let leverage = 1.0;

    // Act
    let result = ltv(leverage).unwrap();

    // Assert
    assert_close(result, 0.0);
}

#[test]
fn ltv_is_80_percent_at_5x() {
    // Arrange
    let leverage = 5.0;

    // Act
    let result = ltv(leverage).unwrap();

    // Assert
    assert_close(result, 0.8);
}

#[test]
fn ltv_rejects_bad_leverage() {
    // Arrange
    let bad_leverages = [0.0, 0.99, f64::NAN, f64::INFINITY];

    // Act
    let results = bad_leverages.map(ltv);

    // Assert
    for result in results {
        assert!(matches!(result, Err(CalcError::InvalidLeverage(_))));
    }
}

// drop_to_liquidation

#[test]
fn drop_is_about_12_6_percent_at_5x() {
    // Arrange
    let ltv_at_5x = 0.8;

    // Act
    let result = drop_to_liquidation(ltv_at_5x, MAX_LTV).unwrap();

    // Assert
    assert_close(result, 0.125683);
}

#[test]
fn drop_is_below_3_percent_at_9x() {
    // Arrange
    let ltv_at_9x = 8.0 / 9.0;

    // Act
    let result = drop_to_liquidation(ltv_at_9x, MAX_LTV).unwrap();

    // Assert
    assert_close(result, 0.028537);
}

#[test]
fn drop_is_negative_when_ltv_is_above_the_max() {
    // Arrange
    let ltv_above_max = 0.95;

    // Act
    let result = drop_to_liquidation(ltv_above_max, MAX_LTV).unwrap();

    // Assert
    assert!(result < 0.0);
}

#[test]
fn drop_rejects_bad_ltv() {
    // Arrange
    let bad_ltvs = [-0.1, f64::NAN, f64::INFINITY];

    // Act
    let results = bad_ltvs.map(|ltv| drop_to_liquidation(ltv, MAX_LTV));

    // Assert
    for result in results {
        assert!(matches!(result, Err(CalcError::InvalidLtv(_))));
    }
}

#[test]
fn drop_rejects_bad_max_ltv() {
    // Arrange
    let bad_max_ltvs = [0.0, 1.0, f64::NAN];

    // Act
    let results = bad_max_ltvs.map(|max_ltv| drop_to_liquidation(0.8, max_ltv));

    // Assert
    for result in results {
        assert!(matches!(result, Err(CalcError::InvalidMaxLtv(_))));
    }
}
