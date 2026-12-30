use backend::calc::{entry_cost, raw_amount};

// raw_amount

#[test]
fn usd_becomes_the_smallest_unit_of_the_token() {
    // Arrange
    let usd = 5_000.0;
    let price = 0.5;

    // Act
    let results = [6, 18].map(|decimals| raw_amount(usd, price, decimals));

    // Assert
    assert_eq!(results[0], Some(10_000_000_000));
    assert_eq!(results[1], Some(10_000_000_000_000_000_000_000));
}

#[test]
fn raw_amount_is_unknown_with_a_bad_price() {
    // Arrange
    let bad_prices = [0.0, -1.0, f64::NAN, f64::INFINITY];

    // Act
    let results = bad_prices.map(|price| raw_amount(5_000.0, price, 6));

    // Assert
    assert_eq!(results, [None; 4]);
}

// entry_cost

/// The numbers of a real quote.
#[test]
fn entry_cost_is_the_swap_size_minus_the_value_of_the_pt() {
    // Arrange
    let swap_usd = 5_000.0;
    let pt_received = 5_161.116919127059;
    let pt_price = 0.9675420451509973;

    // Act
    let result = entry_cost(swap_usd, pt_received, pt_price).unwrap();

    // Assert
    assert!((result - 6.402381).abs() < 1e-6, "got {result}");
}

#[test]
fn entry_cost_is_negative_when_the_pt_is_worth_more_than_the_swap() {
    // Arrange
    let swap_usd = 1_000.0;
    let pt_received = 2_010.0;
    let pt_price = 0.5;

    // Act
    let result = entry_cost(swap_usd, pt_received, pt_price);

    // Assert
    assert_eq!(result, Some(-5.0));
}

#[test]
fn entry_cost_is_unknown_with_a_bad_price() {
    // Arrange
    let bad_prices = [0.0, -1.0, f64::NAN, f64::INFINITY];

    // Act
    let results = bad_prices.map(|price| entry_cost(1_000.0, 1_000.0, price));

    // Assert
    assert_eq!(results, [None; 4]);
}
