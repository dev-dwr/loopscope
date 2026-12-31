use backend::calc::Gas;

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn gas_costs_are_the_gas_used_at_the_price_of_now() {
    // Arrange
    let gas = Gas {
        price_gwei: 2.0,
        eth_price: 1_500.0,
    };

    // Act
    let costs = [gas.entry_cost(), gas.exit_cost(), gas.total()];

    // Assert
    // 1,430,000 x 2 gwei = 0.00286 ETH
    assert_close(costs[0], 4.29);
    // 1,070,000 x 2 gwei = 0.00214 ETH
    assert_close(costs[1], 3.21);
    assert_close(costs[2], 7.5);
}
