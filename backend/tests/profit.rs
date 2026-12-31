use backend::calc::{debt_at_expiry, end_swap_cost, profit, profit_per_year};

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

// debt_at_expiry

#[test]
fn debt_grows_by_the_apy_in_a_year() {
    // Arrange
    let loan = 4_000.0;
    let apy = 0.10;

    // Act
    let result = debt_at_expiry(loan, apy, 365.0);

    // Assert
    assert_close(result, 4_400.0);
}

/// Half a year at 21% is 10%, because 1.1 x 1.1 = 1.21.
#[test]
fn debt_is_compounded_for_a_part_of_a_year() {
    // Arrange
    let loan = 4_000.0;
    let apy = 0.21;

    // Act
    let result = debt_at_expiry(loan, apy, 182.5);

    // Assert
    assert_close(result, 4_400.0);
}

// profit

#[test]
fn profit_is_the_exit_value_minus_the_debt_and_my_amount() {
    // Arrange
    let debt = 4_045.0;
    let amount = 1_000.0;

    // Act
    let results = [5_080.0, 5_000.0].map(|exit_value| profit(exit_value, debt, amount));

    // Assert
    assert_eq!(results, [35.0, -45.0]);
}

// profit_per_year

/// 73 days is a fifth of a year, so 2% becomes 10%.
#[test]
fn profit_per_year_is_a_fraction_of_my_amount() {
    // Arrange
    let amount = 1_000.0;
    let days = 73.0;

    // Act
    let results = [20.0, -20.0].map(|profit| profit_per_year(profit, amount, days));

    // Assert
    assert_close(results[0], 0.10);
    assert_close(results[1], -0.10);
}

// end_swap_cost

/// The first swap cost 2%, so the last one costs 2% of what is left.
#[test]
fn end_swap_costs_the_same_percent_as_the_start_swap() {
    // Arrange
    let left = 1_100.0;
    let amount = 1_000.0;

    // Act
    let results = [20.0, 0.0, -10.0].map(|start_cost| end_swap_cost(left, start_cost, amount));

    // Assert
    assert_close(results[0], 22.0);
    assert_close(results[1], 0.0);
    assert_close(results[2], -11.0);
}

#[test]
fn end_swap_is_free_when_nothing_is_left() {
    // Arrange
    let left = [0.0, -50.0];

    // Act
    let results = left.map(|left| end_swap_cost(left, 20.0, 1_000.0));

    // Assert
    assert_eq!(results, [0.0, 0.0]);
}
