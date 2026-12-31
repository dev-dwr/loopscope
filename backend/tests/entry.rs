use backend::calc::{EntryParts, entry_cost, entry_parts, raw_amount};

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

// entry_parts

/// The numbers of a real quote. Pendle's own price impact there was $4.80, with the fee in it.
#[test]
fn entry_parts_do_not_count_the_fee_twice() {
    // Arrange
    let swap_usd = 5_000.0;
    let cost = 7.626;
    let external_impact = -0.0005664;
    let pendle_fee = 4.558;

    // Act
    let parts = entry_parts(cost, swap_usd, external_impact, pendle_fee);

    // Assert
    assert!((parts.token_swap - 2.832).abs() < 1e-9);
    assert_eq!(parts.pendle_fee, 4.558);
    assert!((parts.price_impact - 0.236).abs() < 1e-9);
}

#[test]
fn entry_parts_add_up_to_the_entry_cost() {
    // Arrange
    let costs = [27.384, 0.0, -3.0];

    // Act
    let parts = costs.map(|cost| entry_parts(cost, 5_000.0, 0.0001, 2.5));

    // Assert
    for (cost, parts) in costs.iter().zip(parts) {
        let sum = parts.token_swap + parts.pendle_fee + parts.price_impact;
        assert!((sum - cost).abs() < 1e-9, "{cost}: {sum}");
    }
}

#[test]
fn token_swap_is_free_without_an_aggregator() {
    // Arrange
    let external_impact = 0.0;

    // Act
    let parts = entry_parts(5.0, 5_000.0, external_impact, 4.0);

    // Assert
    let expected = EntryParts {
        token_swap: 0.0,
        pendle_fee: 4.0,
        price_impact: 1.0,
    };
    assert_eq!(parts, expected);
}
