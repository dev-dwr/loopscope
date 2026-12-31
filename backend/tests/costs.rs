//! The costs of an offer, and the profit after all of them.

use backend::calc::{EntryParts, debt_at_expiry};
use backend::domain::{AverageRate, LoanInfo, MatchedMarket, MorphoMarket, Offer, PendleMarket};

const AMOUNT: f64 = 1_000.0;
const LOAN: f64 = 4_000.0;
const DAYS: f64 = 365.0;
const NO_GAS: f64 = 0.0;

fn assert_close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("the value is unknown");
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

/// A loan token that is not USDC or USDT: swapping my 1,000 into it costs 2%.
/// So 980 + 4,000 goes into the PT, which is then worth 4,970.
fn offer() -> Offer {
    Offer {
        market: MatchedMarket {
            morpho: MorphoMarket {
                market_id: "m1".to_string(),
                loan_token: "0xloan".to_string(),
                collateral_token: "0xaa".to_string(),
                oracle: "0xoracle".to_string(),
                max_ltv: 0.915,
            },
            pendle: PendleMarket {
                name: "apxUSD".to_string(),
                address: "p1".to_string(),
                expiry: "2027-05-20T00:00:00Z".parse().unwrap(),
                pt: "0xaa".to_string(),
                pt_yield: Some(0.1),
                payout_token: Some("0xpayout".to_string()),
                payout_rate: Some(1.0),
            },
        },
        loan: LoanInfo {
            apy_after_loan: Some(0.05),
            available_usd: None,
        },
        drop_to_liquidation: Some(0.1),
        start_swap_cost: Some(20.0),
        entry_cost: Some(10.0),
        entry_parts: Some(EntryParts {
            token_swap: 3.0,
            pendle_fee: 6.0,
            price_impact: 1.0,
        }),
        pendle_input: None,
        payout_value: Some(5_505.0),
        exit_value: Some(5_500.0),
        debt_at_expiry: Some(4_200.0),
        average_rate: Some(AverageRate {
            apy: 0.10,
            days: 30.0,
        }),
    }
}

/// A loan in USDC or USDT.
fn stable_offer() -> Offer {
    Offer {
        start_swap_cost: Some(0.0),
        ..offer()
    }
}

/// 5,500 - 4,200 = 1,300 is left, and 2% of it is 26.
#[test]
fn profit_includes_both_swaps_of_my_own_money() {
    // Arrange
    let offer = offer();

    // Act
    let (end_cost, profit) = (offer.end_swap_cost(AMOUNT), offer.profit(AMOUNT));

    // Assert
    assert_close(end_cost, 26.0);
    assert_close(profit, 274.0);
}

#[test]
fn a_stable_loan_token_has_no_own_swaps() {
    // Arrange
    let offer = stable_offer();

    // Act
    let (end_cost, profit) = (offer.end_swap_cost(AMOUNT), offer.profit(AMOUNT));

    // Assert
    assert_eq!(end_cost, Some(0.0));
    assert_close(profit, 300.0);
}

#[test]
fn profit_is_unknown_without_the_start_swap() {
    // Arrange
    let offer = Offer {
        start_swap_cost: None,
        ..offer()
    };

    // Act
    let profit = offer.profit(AMOUNT);

    // Assert
    assert_eq!(profit, None);
}

/// The list on the page must end at the profit.
#[test]
fn pt_gain_minus_every_cost_is_the_profit() {
    // Arrange
    let offer = offer();

    // Act
    let gain = offer.pt_gain(AMOUNT, LOAN).unwrap();

    // Assert
    let costs = 20.0
        + 10.0
        + offer.exit_cost().unwrap()
        + offer.interest(LOAN).unwrap()
        + offer.end_swap_cost(AMOUNT).unwrap();
    assert_close(Some(gain - costs), offer.profit(AMOUNT).unwrap());
}

#[test]
fn exit_cost_is_negative_when_the_swap_pays_more_than_the_market_price() {
    // Arrange
    let offers = [5_505.0, 5_500.0, 5_499.0].map(|payout| Offer {
        payout_value: Some(payout),
        ..offer()
    });

    // Act
    let costs = offers.map(|offer| offer.exit_cost());

    // Assert
    assert_eq!(costs, [Some(5.0), Some(0.0), Some(-1.0)]);
}

/// The payout price is only for showing the costs.
#[test]
fn profit_is_known_without_the_payout_price() {
    // Arrange
    let offer = Offer {
        payout_value: None,
        ..offer()
    };

    // Act
    let (exit_cost, gain, profit) = (
        offer.exit_cost(),
        offer.pt_gain(AMOUNT, LOAN),
        offer.profit(AMOUNT),
    );

    // Assert
    assert_eq!((exit_cost, gain), (None, None));
    assert_close(profit, 274.0);
}

/// Debt 4,400: 1,100 is left, minus 2% is 1,078, minus my 1,000 and the gas.
#[test]
fn profit_at_other_rates_includes_the_own_swaps_and_the_gas() {
    // Arrange
    let offer = offer();
    let gas = 8.0;

    // Act
    let double = offer.profit_at_double_rate(AMOUNT, LOAN, DAYS, gas);
    let average = offer.profit_at_average_rate(AMOUNT, LOAN, DAYS, gas);

    // Assert
    assert_close(double, 70.0);
    assert_close(average, 70.0);
}

#[test]
fn profit_at_the_break_even_rate_is_zero_after_every_cost() {
    // Arrange
    let gas = 8.0;

    // Act
    let apy = offer().break_even_apy(AMOUNT, LOAN, DAYS, gas).unwrap();

    // Assert
    let at_break_even = Offer {
        debt_at_expiry: Some(debt_at_expiry(LOAN, apy, DAYS)),
        ..offer()
    };
    assert_close(at_break_even.profit(AMOUNT), gas);
}

#[test]
fn break_even_rate_without_gas_or_own_swaps_is_the_same_as_before() {
    // Arrange
    let offer = stable_offer();

    // Act
    let apy = offer.break_even_apy(AMOUNT, LOAN, DAYS, NO_GAS);

    // Assert
    // (5500 - 1000) / 4000 - 1
    assert_close(apy, 0.125);
}

#[test]
fn break_even_rate_is_unknown_when_the_start_swap_takes_everything() {
    // Arrange
    let offer = Offer {
        start_swap_cost: Some(AMOUNT),
        ..offer()
    };

    // Act
    let apy = offer.break_even_apy(AMOUNT, LOAN, DAYS, NO_GAS);

    // Assert
    assert_eq!(apy, None);
}
