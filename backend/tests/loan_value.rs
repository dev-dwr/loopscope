use backend::domain::{LoanInfo, MatchedMarket, MorphoMarket, Offer, PendleMarket};
use backend::loan_value::LoanValue;
use backend::yield_tokens::YIELD_TOKENS;
use chrono::NaiveDate;

const AMOUNT: f64 = 1_000.0;
const LEVERAGE: f64 = 5.0;
const DAYS: f64 = 73.0;

/// $1,000 at 5x in a market that lends USDC. The token grows by $100, the swaps cost
/// $4 + $6 and the interest is $50. So the profit is $40 before gas.
fn offer() -> Offer {
    Offer {
        market: MatchedMarket {
            morpho: MorphoMarket {
                market_id: "0x01".to_string(),
                loan_token: "0xa0b8".to_string(),
                collateral_token: "0xaa".to_string(),
                oracle: "0xoracle".to_string(),
                max_ltv: 0.915,
            },
            pendle: PendleMarket {
                name: "strUSD".to_string(),
                expiry: "2027-03-15T00:00:00Z".parse().unwrap(),
                pt: "0xaa".to_string(),
                pt_yield: Some(0.1),
                payout_token: Some("0xaa".to_string()),
                payout_rate: Some(0.98),
            },
        },
        loan: LoanInfo {
            apy_after_loan: Some(0.06),
            available_usd: Some(1_000_000.0),
        },
        drop_to_liquidation: Some(0.125),
        start_swap_cost: Some(0.0),
        entry_cost: Some(4.0),
        entry_parts: None,
        pendle_input: None,
        payout_value: Some(5_096.0),
        exit_value: Some(5_090.0),
        debt_at_expiry: Some(4_050.0),
        average_rate: None,
    }
}

fn value_of(offer: &Offer, gas: f64) -> LoanValue {
    LoanValue::new(offer, AMOUNT, LEVERAGE, DAYS, gas)
}

fn assert_close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("the value is unknown");
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

// Holding without a loan

#[test]
fn holding_earns_my_share_of_the_gain_and_the_swap_costs() {
    // Act
    let value = value_of(&offer(), 5.0);

    // Assert
    assert_close(value.hold_profit, (100.0 - 10.0) / 5.0);
}

#[test]
fn gas_lowers_what_the_loan_adds_but_not_the_hold_profit() {
    // Act
    let without_gas = value_of(&offer(), 0.0);
    let with_gas = value_of(&offer(), 5.0);

    // Assert
    assert_eq!(with_gas.hold_profit, without_gas.hold_profit);
    assert_close(without_gas.loan_adds, 40.0 - 18.0);
    assert_close(with_gas.loan_adds, 40.0 - 5.0 - 18.0);
}

/// Holding never needs the loan token, so its swaps belong only to the loop.
#[test]
fn the_swaps_of_the_loan_token_are_not_part_of_holding() {
    // Arrange
    let mut offer = offer();
    offer.start_swap_cost = Some(10.0);
    offer.entry_cost = Some(-6.0);

    // Act
    let value = value_of(&offer, 0.0);

    // Assert
    assert_close(value.hold_profit, (100.0 - 0.0) / 5.0);
    // 1% of the $1,040 that are left is lost in the last swap.
    assert_close(value.loan_adds, 40.0 - 10.4 - 20.0);
}

#[test]
fn without_a_loan_it_is_the_same_as_holding() {
    // Arrange
    let mut offer = offer();
    offer.payout_value = Some(1_020.0);
    offer.exit_value = Some(1_018.0);
    offer.debt_at_expiry = Some(0.0);

    // Act
    let value = LoanValue::new(&offer, AMOUNT, 1.0, DAYS, 0.0);

    // Assert
    assert_close(value.hold_profit, 18.0);
    assert_close(value.loan_adds, 0.0);
    assert_eq!(value.days_to_beat_holding, None);
}

// Half the yield

#[test]
fn at_half_the_yield_the_token_grows_by_half_the_apy() {
    // Act
    let value = value_of(&offer(), 5.0);

    // Assert
    let exit_value = 5_090.0 * (1.05_f64 / 1.1).powf(0.2);
    assert_close(
        value.profit_at_half_yield,
        exit_value - 4_050.0 - 1_000.0 - 5.0,
    );
}

#[test]
fn at_half_the_yield_a_yield_of_zero_changes_nothing() {
    // Arrange
    let mut offer = offer();
    offer.market.pendle.pt_yield = Some(0.0);

    // Act
    let value = value_of(&offer, 5.0);

    // Assert
    assert_close(value.profit_at_half_yield, 35.0);
}

// Days to beat holding

#[test]
fn the_days_are_the_extra_costs_over_the_extra_gain_of_a_day() {
    // Act
    let value = value_of(&offer(), 5.0);

    // Assert
    let extra_costs = 10.0 + 5.0 - 10.0 / 5.0;
    let extra_gain_of_a_day = (100.0 * (1.0 - 1.0 / 5.0) - 50.0) / DAYS;
    assert_close(
        value.days_to_beat_holding,
        extra_costs / extra_gain_of_a_day,
    );
}

/// On that day the loan adds exactly nothing.
#[test]
fn the_days_match_the_sign_of_what_the_loan_adds() {
    // The extra gain is $30 and the extra swap costs are $8.
    for (gas, expected_sign) in [(21.9, 1.0), (22.1, -1.0)] {
        // Act
        let value = value_of(&offer(), gas);

        // Assert
        let days = value.days_to_beat_holding.unwrap();
        assert_eq!((DAYS - days).signum(), expected_sign, "gas {gas}");
        assert_eq!(value.loan_adds.unwrap().signum(), expected_sign);
    }
}

#[test]
fn there_are_no_days_if_the_interest_eats_the_extra_gain() {
    // The extra gain before interest is $80.
    for interest in [80.0, 90.0] {
        // Arrange
        let mut offer = offer();
        offer.debt_at_expiry = Some(4_000.0 + interest);

        // Act
        let value = value_of(&offer, 5.0);

        // Assert
        assert_eq!(value.days_to_beat_holding, None, "interest {interest}");
        assert!(value.loan_adds.unwrap() < 0.0);
    }
}

/// The swaps can pay more than the market price.
#[test]
fn zero_days_if_the_loan_is_better_from_the_first_day() {
    // Arrange
    let mut offer = offer();
    offer.entry_cost = Some(-16.0);
    offer.payout_value = Some(5_116.0);
    offer.exit_value = Some(5_110.0);

    // Act
    let value = value_of(&offer, 5.0);

    // Assert
    assert_eq!(value.days_to_beat_holding, Some(0.0));
    assert!(value.loan_adds.unwrap() > 0.0);
}

// Unknown values

#[test]
fn without_quotes_everything_is_unknown() {
    // Arrange
    let mut offer = offer();
    offer.drop_to_liquidation = None;
    offer.entry_cost = None;
    offer.payout_value = None;
    offer.exit_value = None;

    // Act
    let value = value_of(&offer, 5.0);

    // Assert
    assert_eq!(value.hold_profit, None);
    assert_eq!(value.loan_adds, None);
    assert_eq!(value.profit_at_half_yield, None);
    assert_eq!(value.days_to_beat_holding, None);
}

// Exit waits

#[test]
fn every_exit_wait_ends_with_the_date_of_the_check() {
    for token in &YIELD_TOKENS {
        // Act
        let (text, rest) = token.exit_wait.split_once(" (checked ").unwrap();
        let date: Result<NaiveDate, _> = rest.trim_end_matches(')').parse();

        // Assert
        assert!(!text.is_empty(), "{}", token.symbol);
        assert!(date.is_ok(), "{}: {rest}", token.symbol);
    }
}
