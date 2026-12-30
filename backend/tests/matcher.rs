use backend::domain::{
    LoanInfo, MarketState, MatchedMarket, MorphoMarket, Offer, PendleMarket, days_left,
};
use backend::matcher::{match_markets, select_markets, select_offers, token_addresses};
use chrono::{DateTime, TimeDelta, Utc};

fn now() -> DateTime<Utc> {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

fn morpho(market_id: &str, collateral_token: &str) -> MorphoMarket {
    MorphoMarket {
        market_id: market_id.to_string(),
        loan_token: "0xloan".to_string(),
        collateral_token: collateral_token.to_string(),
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
        pool_usd: Some(1_000_000.0),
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
fn each_loan_and_collateral_token_is_listed_once() {
    // Arrange
    let mut matches = ["m1", "m2", "m3"].map(|id| matched(id, TimeDelta::days(30)));
    matches[2].morpho.loan_token = "0xother".to_string();

    // Act
    let result = token_addresses(&matches);

    // Assert
    assert_eq!(Vec::from_iter(result), ["0xaa", "0xloan", "0xother"]);
}

// select_offers

fn offer(market_id: &str, borrow_apy: Option<f64>, available_usd: Option<f64>) -> Offer {
    Offer {
        market: matched(market_id, TimeDelta::days(30)),
        loan: LoanInfo {
            total_supply: None,
            borrow_apy,
            available_usd,
        },
    }
}

#[test]
fn small_offers_are_hidden_and_the_rest_is_sorted_by_spread() {
    // Arrange
    let offers = vec![
        offer("unknown", None, None),
        offer("negative", Some(0.09), Some(10_000.0)),
        offer("small", Some(0.01), Some(9_999.99)),
        offer("best", Some(0.02), Some(50_000.0)),
    ];

    // Act
    let result = select_offers(offers, 10_000.0);

    // Assert
    let ids: Vec<&str> = result
        .iter()
        .map(|o| o.market.morpho.market_id.as_str())
        .collect();
    assert_eq!(ids, ["best", "negative", "unknown"]);
}

// LoanInfo

#[test]
fn available_is_supply_minus_borrow_in_usd() {
    // Arrange
    let state = MarketState {
        total_supply: 5_000_000,
        total_borrow: 3_000_000,
        borrow_apy: 0.05,
    };

    // Act
    let known = LoanInfo::new(&state, Some(6), Some(0.5));
    let unknown = LoanInfo::new(&state, None, Some(0.5));

    // Assert
    assert_eq!(known.total_supply, Some(5.0));
    assert_eq!(known.available_usd, Some(1.0));
    assert_eq!(unknown.total_supply, None);
    assert_eq!(unknown.available_usd, None);
}
