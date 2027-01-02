use backend::calc::{apy_from_growth, borrow_apy, utilization};

/// 4% per year, as a rate per second.
const RATE_AT_TARGET: f64 = 0.04 / (365.0 * 24.0 * 60.0 * 60.0);

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

// utilization

#[test]
fn utilization_is_the_borrowed_part_of_the_supply() {
    // Arrange
    let borrow = 900;
    let supply = 1_000;

    // Act
    let result = utilization(borrow, supply);

    // Assert
    assert_close(result, 0.9);
}

#[test]
fn utilization_of_an_empty_market_is_zero() {
    // Arrange
    let borrow = 0;
    let supply = 0;

    // Act
    let result = utilization(borrow, supply);

    // Assert
    assert_close(result, 0.0);
}

// borrow_apy

#[test]
fn borrow_apy_at_90_percent_uses_the_target_rate() {
    // Arrange
    let utilization = 0.9;

    // Act
    let result = borrow_apy(utilization, RATE_AT_TARGET);

    // Assert
    assert_close(result, 0.040811);
}

#[test]
fn borrow_apy_at_100_percent_uses_4_times_the_target_rate() {
    // Arrange
    let utilization = 1.0;

    // Act
    let result = borrow_apy(utilization, RATE_AT_TARGET);

    // Assert
    assert_close(result, 0.173511);
}

#[test]
fn borrow_apy_at_0_percent_uses_a_quarter_of_the_target_rate() {
    // Arrange
    let utilization = 0.0;

    // Act
    let result = borrow_apy(utilization, RATE_AT_TARGET);

    // Assert
    assert_close(result, 0.010050);
}

#[test]
fn borrow_apy_at_95_percent_uses_2_5_times_the_target_rate() {
    // Arrange
    let utilization = 0.95;

    // Act
    let result = borrow_apy(utilization, RATE_AT_TARGET);

    // Assert
    assert_close(result, 0.105171);
}

/// A real market, for which Morpho itself reported a borrow APY of 7.7547%.
#[test]
fn borrow_apy_of_a_real_market_is_close_to_what_morpho_reports() {
    // Arrange
    let utilization = utilization(20_275_839_273_844, 22_161_174_307_643);
    let rate_at_target = 1.635960782e-9;

    // Act
    let result = borrow_apy(utilization, rate_at_target);

    // Assert
    assert!((result - 0.077547).abs() < 1e-4, "got {result}");
}

// apy_from_growth

/// 10% in half a year is 21% in a year, because 1.1 x 1.1 = 1.21.
#[test]
fn apy_from_growth_is_compounded_to_a_year() {
    // Arrange
    let growth = 1.1;

    // Act
    let result = apy_from_growth(growth, 182.5);

    // Assert
    assert_close(result, 0.21);
}
