use backend::calc::apy_from_growth;
use backend::domain::{AverageRate, DebtPoint};

const DECIMALS: u8 = 6;
const ONE_TOKEN: u128 = 1_000_000;

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

/// `growth` is how much one unit of debt has grown since the market started.
fn point(day: f64, tokens: u128, growth: f64) -> DebtPoint {
    let assets = tokens * ONE_TOKEN;
    DebtPoint {
        timestamp: (day * 86_400.0) as i64,
        assets,
        shares: (assets as f64 / growth * 1e6) as u128,
    }
}

/// The total debt also changes when people borrow or repay. That is not interest.
#[test]
fn average_rate_is_the_growth_of_one_unit_of_debt() {
    // Arrange
    let history = [point(0.0, 1_000, 1.0), point(20.0, 5_000, 1.01)];

    // Act
    let rate = AverageRate::new(&history, DECIMALS).unwrap();

    // Assert
    assert_close(rate.apy, apy_from_growth(1.01, 20.0));
    assert_close(rate.days, 20.0);
}

/// Points are a day apart, so it starts at the one closest to 30 days ago.
#[test]
fn average_rate_covers_the_last_30_days() {
    // Arrange
    let history = [
        point(0.0, 1_000, 1.0),
        point(1.0, 1_000, 1.05),
        point(2.0, 1_000, 1.06),
        point(30.75, 1_000, 1.07),
    ];

    // Act
    let rate = AverageRate::new(&history, DECIMALS).unwrap();

    // Assert
    assert_close(rate.apy, apy_from_growth(1.07 / 1.05, 29.75));
    assert_close(rate.days, 29.75);
}

#[test]
fn average_rate_skips_the_start_with_less_than_one_token_of_debt() {
    // Arrange
    let mut tiny = point(0.0, 1, 1.0);
    tiny.assets -= 1;
    let history = [tiny, point(1.0, 1, 1.0), point(11.0, 1_000, 1.01)];

    // Act
    let rate = AverageRate::new(&history, DECIMALS).unwrap();

    // Assert
    assert_close(rate.days, 10.0);
}

#[test]
fn average_rate_is_unknown_without_two_points() {
    // Arrange
    let one_point = [point(0.0, 1_000, 1.0)];
    let no_debt = [point(0.0, 0, 1.0), point(1.0, 0, 1.0)];

    // Act
    let results = [&[][..], &one_point, &no_debt].map(|h| AverageRate::new(h, DECIMALS));

    // Assert
    assert!(results.iter().all(Option::is_none));
}
