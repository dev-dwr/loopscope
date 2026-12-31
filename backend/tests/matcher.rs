use backend::domain::{
    AverageRate, LoanInfo, MarketState, MatchedMarket, MorphoMarket, Offer, PendleMarket, days_left,
};
use backend::matcher::{
    hide_liquidated, match_markets, select_markets, select_offers, sort_by_profit, token_addresses,
};
use chrono::{DateTime, TimeDelta, Utc};

fn now() -> DateTime<Utc> {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

fn morpho(market_id: &str, collateral_token: &str) -> MorphoMarket {
    MorphoMarket {
        market_id: market_id.to_string(),
        loan_token: "0xloan".to_string(),
        collateral_token: collateral_token.to_string(),
        oracle: "0xoracle".to_string(),
        max_ltv: 0.915,
    }
}

fn pendle(address: &str, pt: &str) -> PendleMarket {
    PendleMarket {
        name: "USDe".to_string(),
        address: address.to_string(),
        expiry: now() + TimeDelta::days(30),
        pt: pt.to_string(),
        pt_yield: Some(0.05),
        payout_token: Some("0xpayout".to_string()),
        payout_rate: Some(1.1),
    }
}

fn matched(market_id: &str, time_left: TimeDelta) -> MatchedMarket {
    let mut pendle = pendle("p1", "0xaa");
    pendle.expiry = now() + time_left;
    MatchedMarket {
        morpho: morpho(market_id, "0xaa"),
        pendle,
    }
}

fn market_ids(matches: &[MatchedMarket]) -> Vec<&str> {
    matches
        .iter()
        .map(|m| m.morpho.market_id.as_str())
        .collect()
}

// match_markets

#[test]
fn same_pt_is_matched_and_the_rest_is_dropped() {
    // Arrange
    let morpho = vec![morpho("m1", "0xaa"), morpho("m2", "0xbb")];
    let pendle = vec![pendle("p1", "0xaa"), pendle("p2", "0xcc")];

    // Act
    let result = match_markets(morpho, pendle);

    // Assert
    assert_eq!(market_ids(&result), ["m1"]);
    assert_eq!(result[0].pendle.address, "p1");
}

#[test]
fn different_addresses_give_no_match() {
    // Arrange
    let morpho = vec![morpho("m1", "0xaa")];
    let pendle = vec![pendle("p1", "0xbb")];

    // Act
    let result = match_markets(morpho, pendle);

    // Assert
    assert!(result.is_empty());
}

#[test]
fn every_morpho_market_with_the_same_pt_is_kept() {
    // Arrange
    let morpho = vec![morpho("m1", "0xaa"), morpho("m2", "0xaa")];
    let pendle = vec![pendle("p1", "0xaa")];

    // Act
    let result = match_markets(morpho, pendle);

    // Assert
    assert_eq!(market_ids(&result), ["m1", "m2"]);
}

// select_markets

#[test]
fn exactly_min_days_is_hidden_and_one_hour_more_is_shown() {
    // Arrange
    let five_days = TimeDelta::days(5);
    let matches = vec![
        matched("exactly 5 days", five_days),
        matched("5 days and 1 hour", five_days + TimeDelta::hours(1)),
    ];

    // Act
    let result = select_markets(matches, now(), 5);

    // Assert
    assert_eq!(market_ids(&result), ["5 days and 1 hour"]);
}

#[test]
fn expired_markets_are_hidden_and_the_rest_is_sorted_by_time_left() {
    // Arrange
    let matches = vec![
        matched("late", TimeDelta::days(90)),
        matched("expired", TimeDelta::hours(-1)),
        matched("soon", TimeDelta::days(6)),
    ];

    // Act
    let result = select_markets(matches, now(), 0);

    // Assert
    assert_eq!(market_ids(&result), ["soon", "late"]);
}

// days_left

#[test]
fn days_left_are_rounded_down() {
    // Arrange
    let expiry = now() + TimeDelta::days(7) + TimeDelta::hours(23);

    // Act
    let result = days_left(expiry, now());

    // Assert
    assert_eq!(result, 7);
}

// token_addresses

#[test]
fn each_loan_collateral_and_payout_token_is_listed_once() {
    // Arrange
    let mut matches = ["m1", "m2", "m3"].map(|id| matched(id, TimeDelta::days(30)));
    matches[2].morpho.loan_token = "0xother".to_string();
    matches[2].pendle.payout_token = None;

    // Act
    let result = token_addresses(&matches);

    // Assert
    assert_eq!(
        Vec::from_iter(result),
        ["0xaa", "0xloan", "0xother", "0xpayout"]
    );
}

// select_offers

const LOAN_USD: f64 = 4_000.0;

fn offer(market_id: &str) -> Offer {
    Offer {
        market: matched(market_id, TimeDelta::days(30)),
        loan: LoanInfo::default(),
        drop_to_liquidation: None,
        start_swap_cost: None,
        entry_cost: None,
        entry_parts: None,
        pendle_input: None,
        payout_value: None,
        exit_value: None,
        debt_at_expiry: None,
        average_rate: None,
    }
}

fn offer_ids(offers: &[Offer]) -> Vec<&str> {
    offers
        .iter()
        .map(|o| o.market.morpho.market_id.as_str())
        .collect()
}

#[test]
fn offers_with_too_much_leverage_are_hidden() {
    // Arrange
    let offers = [
        ("negative", Some(-0.01)),
        ("zero", Some(0.0)),
        ("positive", Some(0.01)),
        ("unknown", None),
    ]
    .map(|(id, drop_to_liquidation)| Offer {
        drop_to_liquidation,
        ..offer(id)
    });

    // Act
    let result = select_offers(offers.to_vec(), LOAN_USD);

    // Assert
    assert_eq!(offer_ids(&result.offers), ["positive", "unknown"]);
    assert_eq!(result.leverage_too_high, 2);
    assert_eq!(result.loan_too_big, 0);
}

#[test]
fn offers_with_less_available_than_my_loan_are_hidden() {
    // Arrange
    let offers = [
        ("too small", Some(3_999.99)),
        ("exact", Some(4_000.0)),
        ("unknown", None),
    ]
    .map(|(id, available_usd)| {
        let mut offer = offer(id);
        offer.loan.available_usd = available_usd;
        offer
    });

    // Act
    let result = select_offers(offers.to_vec(), LOAN_USD);

    // Assert
    assert_eq!(offer_ids(&result.offers), ["exact", "unknown"]);
    assert_eq!(result.leverage_too_high, 0);
    assert_eq!(result.loan_too_big, 1);
}

#[test]
fn an_offer_with_both_problems_is_counted_once() {
    // Arrange
    let mut both = offer("both");
    both.drop_to_liquidation = Some(-0.01);
    both.loan.available_usd = Some(0.0);

    // Act
    let result = select_offers(vec![both], LOAN_USD);

    // Assert
    assert_eq!(result.leverage_too_high, 1);
    assert_eq!(result.loan_too_big, 0);
}

// hide_liquidated

#[test]
fn offers_with_a_drop_of_zero_or_less_are_hidden_and_counted() {
    // Arrange
    let drops = [
        ("safe", Some(0.01)),
        ("zero", Some(0.0)),
        ("negative", Some(-0.01)),
        ("unknown", None),
    ];
    let mut offers = drops
        .map(|(id, drop)| {
            let mut offer = offer(id);
            offer.drop_to_liquidation = drop;
            offer
        })
        .to_vec();

    // Act
    let hidden = hide_liquidated(&mut offers);

    // Assert
    assert_eq!(offer_ids(&offers), ["safe", "unknown"]);
    assert_eq!(hidden, 2);
}

// profit

const AMOUNT_USD: f64 = 1_000.0;

/// Every value is known, and the profit is the exit value minus $5,000.
fn complete_offer(market_id: &str, exit_value: f64) -> Offer {
    Offer {
        drop_to_liquidation: Some(0.1),
        start_swap_cost: Some(0.0),
        entry_cost: Some(5.0),
        exit_value: Some(exit_value),
        debt_at_expiry: Some(4_000.0),
        ..offer(market_id)
    }
}

#[test]
fn profit_is_unknown_when_any_value_is_missing() {
    // Arrange
    let complete = complete_offer("complete", 5_030.0);
    let mut incomplete = [(); 4].map(|_| complete.clone());
    incomplete[0].drop_to_liquidation = None;
    incomplete[1].entry_cost = None;
    incomplete[2].exit_value = None;
    incomplete[3].debt_at_expiry = None;

    // Act
    let known = complete.profit(AMOUNT_USD);
    let unknown = incomplete.map(|o| o.profit(AMOUNT_USD));

    // Assert
    assert_eq!(known, Some(30.0));
    assert_eq!(unknown, [None; 4]);
}

/// 5% on $4,000 for a year is a debt of $4,200.
#[test]
fn profit_at_average_rate_uses_the_average_apy() {
    // Arrange
    let offer = Offer {
        average_rate: Some(AverageRate {
            apy: 0.05,
            days: 30.0,
        }),
        ..complete_offer("m1", 5_500.0)
    };

    // Act
    let result = offer.profit_at_average_rate(AMOUNT_USD, LOAN_USD, 365.0, 0.0);

    // Assert
    assert!((result.unwrap() - 300.0).abs() < 1e-6);
}

#[test]
fn profit_at_average_rate_is_unknown_when_the_average_or_the_profit_is() {
    // Arrange
    let no_average = complete_offer("m1", 5_500.0);
    let no_profit = Offer {
        average_rate: Some(AverageRate {
            apy: 0.05,
            days: 30.0,
        }),
        entry_cost: None,
        ..complete_offer("m2", 5_500.0)
    };

    // Act
    let results =
        [no_average, no_profit].map(|o| o.profit_at_average_rate(AMOUNT_USD, LOAN_USD, 365.0, 0.0));

    // Assert
    assert_eq!(results, [None; 2]);
}

#[test]
fn offers_are_sorted_by_profit_and_unknown_goes_last() {
    // Arrange
    let mut offers = vec![
        offer("unknown"),
        complete_offer("loss", 4_990.0),
        complete_offer("high", 5_030.0),
        complete_offer("low", 5_010.0),
    ];

    // Act
    sort_by_profit(&mut offers, AMOUNT_USD);

    // Assert
    assert_eq!(offer_ids(&offers), ["high", "low", "loss", "unknown"]);
}

// LoanInfo

/// Half of 10,000 tokens is borrowed, and the target rate is 4% per year.
fn state(decimals: u32) -> MarketState {
    let one_token = 10u128.pow(decimals);
    MarketState {
        total_supply: 10_000 * one_token,
        total_borrow: 5_000 * one_token,
        borrow_apy: 0.03,
        rate_at_target: 0.04 / (365.0 * 24.0 * 60.0 * 60.0),
    }
}

#[test]
fn available_is_supply_minus_borrow_in_usd() {
    // Arrange
    let state = state(6);

    // Act
    let result = LoanInfo::new(&state, Some(6), Some(0.5), LOAN_USD);

    // Assert
    assert_eq!(result.available_usd, Some(2_500.0));
}

/// $8,000 at $2 is 4,000 tokens, which brings the market to 90% utilization.
#[test]
fn my_loan_raises_the_borrow_apy() {
    // Arrange
    let decimals = [6, 18];

    // Act
    let results = decimals.map(|d| LoanInfo::new(&state(d), Some(d as u8), Some(2.0), 8_000.0));

    // Assert
    for result in results {
        let apy = result.apy_after_loan.unwrap();
        assert!((apy - 0.040811).abs() < 1e-6, "got {apy}");
    }
}

#[test]
fn usd_values_are_unknown_without_decimals_or_a_price() {
    // Arrange
    let cases = [(None, Some(1.0)), (Some(6), None), (Some(6), Some(0.0))];

    // Act
    let results = cases.map(|(decimals, price)| LoanInfo::new(&state(6), decimals, price, 1.0));

    // Assert
    for result in results {
        assert_eq!(result.available_usd, None);
        assert_eq!(result.apy_after_loan, None);
    }
}
