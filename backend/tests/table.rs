use std::collections::HashMap;

use backend::domain::{
    AverageRate, LoanInfo, MatchedMarket, MorphoMarket, Offer, PendleMarket, Token,
};
use backend::table::format_table;
use chrono::{DateTime, TimeDelta, Utc};

const AMOUNT_USD: f64 = 1_000.0;
const LOAN_USD: f64 = 4_000.0;

fn now() -> DateTime<Utc> {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

fn offer() -> Offer {
    Offer {
        market: MatchedMarket {
            morpho: MorphoMarket {
                market_id: "0x0c93c623fd2a78a2".to_string(),
                loan_token: "0xa0b8".to_string(),
                collateral_token: "0xaa".to_string(),
                oracle: "0xoracle".to_string(),
                max_ltv: 0.915,
            },
            pendle: PendleMarket {
                name: "siUSD".to_string(),
                address: "0xp1".to_string(),
                expiry: now() + TimeDelta::days(5) + TimeDelta::hours(1),
                pt: "0xaa".to_string(),
                pt_yield: Some(0.08706),
                payout_token: Some("0xbb".to_string()),
                payout_rate: Some(1.1),
            },
        },
        loan: LoanInfo::default(),
        drop_to_liquidation: None,
        entry_cost: None,
        exit_value: None,
        debt_at_expiry: None,
        average_rate: None,
    }
}

/// The words of the first row under the header and the line.
fn first_row(table: &str) -> Vec<&str> {
    table.lines().nth(2).unwrap().split_whitespace().collect()
}

fn tokens() -> HashMap<String, Token> {
    let usdc = Token {
        symbol: "USDC".to_string(),
        decimals: 6,
    };
    let pt = Token {
        symbol: "PT-siUSD-7JAN2027".to_string(),
        decimals: 18,
    };
    HashMap::from([("0xa0b8".to_string(), usdc), ("0xaa".to_string(), pt)])
}

fn complete_offer() -> Offer {
    Offer {
        loan: LoanInfo {
            apy_after_loan: Some(0.08696),
            available_usd: Some(320_524.0),
        },
        drop_to_liquidation: Some(0.125683),
        entry_cost: Some(6.4024),
        exit_value: Some(5_079.77),
        debt_at_expiry: Some(4_004.61),
        average_rate: Some(AverageRate {
            apy: 0.060445,
            days: 27.77,
        }),
        ..offer()
    }
}

#[test]
fn row_shows_every_value() {
    // Arrange
    let offer = complete_offer();

    // Act
    let table = format_table(&[offer], &tokens(), now(), AMOUNT_USD, LOAN_USD);

    // Assert
    assert_eq!(
        first_row(&table),
        [
            "PT-siUSD-7JAN2027",
            "USDC",
            "5",
            "12.57%",
            "8.70%",
            "$6.40",
            "$5079.77",
            "$4004.61",
            "$75.16",
            "544.13%",
            "317.69%",
            "$70.90",
            "6.04%",
            "(28d)",
            "$76.53"
        ]
    );
}

#[test]
fn missing_average_rate_shows_dashes_only_in_its_two_columns() {
    // Arrange
    let offer = Offer {
        average_rate: None,
        ..complete_offer()
    };

    // Act
    let table = format_table(&[offer], &tokens(), now(), AMOUNT_USD, LOAN_USD);

    // Assert
    let row = first_row(&table);
    assert!(!row[..12].contains(&"-"));
    assert_eq!(row[8], "$75.16");
    assert_eq!(row[12..], ["-", "-"]);
}

#[test]
fn missing_values_show_the_pendle_name_the_loan_address_and_dashes() {
    // Arrange
    let offer = offer();

    // Act
    let table = format_table(&[offer], &HashMap::new(), now(), AMOUNT_USD, LOAN_USD);

    // Assert
    assert_eq!(
        first_row(&table),
        [
            "siUSD", "0xa0b8", "5", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-"
        ]
    );
}

#[test]
fn negative_usd_has_the_minus_before_the_dollar() {
    // Arrange
    let offer = Offer {
        entry_cost: Some(-5.0),
        ..offer()
    };

    // Act
    let table = format_table(&[offer], &HashMap::new(), now(), AMOUNT_USD, LOAN_USD);

    // Assert
    assert_eq!(first_row(&table)[5], "-$5.00");
}
