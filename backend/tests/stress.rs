use backend::calc::{break_even_apy, debt_at_expiry, profit, profit_at_double_rate};

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

// break_even_apy

/// 10% in half a year is 21% in a year, because 1.1 x 1.1 = 1.21.
#[test]
fn break_even_apy_is_compounded_to_a_year() {
    // Arrange
    let exit_value = 5_400.0;
    let amount = 1_000.0;
    let loan = 4_000.0;

    // Act
    let result = break_even_apy(exit_value, amount, loan, 182.5);

    // Assert
    assert_close(result.unwrap(), 0.21);
}

#[test]
fn profit_at_the_break_even_apy_is_zero() {
    // Arrange
    let (exit_value, amount, loan, days) = (5_080.0, 1_000.0, 4_000.0, 40.5);

    // Act
    let apy = break_even_apy(exit_value, amount, loan, days).unwrap();

    // Assert
    let debt = debt_at_expiry(loan, apy, days);
    assert_close(profit(exit_value, debt, amount), 0.0);
}

#[test]
fn break_even_apy_is_negative_when_even_a_free_loan_loses() {
    // Arrange
    let exit_value = 4_600.0;

    // Act
    let result = break_even_apy(exit_value, 1_000.0, 4_000.0, 365.0);

    // Assert
    assert_close(result.unwrap(), -0.10);
}

#[test]
fn break_even_apy_is_unknown_without_a_loan() {
    // Arrange
    let loan = 0.0;

    // Act
    let result = break_even_apy(1_020.0, 1_000.0, loan, 365.0);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn break_even_apy_is_unknown_when_the_exit_value_is_below_my_amount() {
    // Arrange
    let exit_value = 900.0;

    // Act
    let result = break_even_apy(exit_value, 1_000.0, 4_000.0, 365.0);

    // Assert
    assert_eq!(result, None);
}

// profit_at_double_rate

/// 5% becomes 10%, so the debt is 4,400.
#[test]
fn profit_at_double_rate_doubles_the_apy() {
    // Arrange
    let exit_value = 5_500.0;
    let amount = 1_000.0;
    let loan = 4_000.0;
    let apy = 0.05;

    // Act
    let result = profit_at_double_rate(exit_value, amount, loan, apy, 365.0);

    // Assert
    assert_close(result, 100.0);
}
