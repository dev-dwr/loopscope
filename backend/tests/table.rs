use std::collections::HashMap;

use backend::domain::{LoanInfo, MatchedMarket, MorphoMarket, Offer, PendleMarket, Token};
use backend::table::format_table;
use chrono::{DateTime, TimeDelta, Utc};

fn now() -> DateTime<Utc> {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

fn market() -> MatchedMarket {
    MatchedMarket {
        morpho: MorphoMarket {
            market_id: "0x0c93c623fd2a78a2".to_string(),
            loan_token: "0xa0b8".to_string(),
            collateral_token: "0xaa".to_string(),
            max_ltv: 0.915,
        },
        pendle: PendleMarket {
            name: "siUSD".to_string(),
            address: "0xp1".to_string(),
            expiry: now() + TimeDelta::days(5) + TimeDelta::hours(1),
            pt: "0xaa".to_string(),
            pt_yield: Some(0.08706),
            pool_usd: Some(15_616_427.97),
        },
    }
}

/// The words of the first row under the header and the line.
fn first_row(table: &str) -> Vec<&str> {
    table.lines().nth(2).unwrap().split_whitespace().collect()
}

#[test]
fn row_shows_every_value() {
    // Arrange
    let usdc = Token {
        symbol: "USDC".to_string(),
        decimals: 6,
    };
    let pt = Token {
        symbol: "PT-siUSD-7JAN2027".to_string(),
        decimals: 18,
    };
    let tokens = HashMap::from([("0xa0b8".to_string(), usdc), ("0xaa".to_string(), pt)]);
    let loan = LoanInfo {
        total_supply: Some(4_003_654.0),
        borrow_apy: Some(0.0868),
        apy_after_loan: Some(0.08696),
        available_usd: Some(320_524.0),
    };
    let offer = Offer {
        market: market(),
        loan,
        drop_to_liquidation: Some(0.125683),
    };

    // Act
    let table = format_table(&[offer], &tokens, now());

    // Assert
    assert_eq!(
        first_row(&table),
        [
            "PT-siUSD-7JAN2027",
            "USDC",
            "5",
            "91.5%",
            "12.57%",
            "8.71%",
            "8.68%",
            "8.70%",
            "0.01%",
            "$320.5K",
            "$15.62M",
            "4.00M",
            "0x0c93c623"
        ]
    );
}

#[test]
fn missing_values_show_the_pendle_name_the_loan_address_and_dashes() {
    // Arrange
    let mut market = market();
    market.pendle.pt_yield = None;
    market.pendle.pool_usd = None;
    let offer = Offer {
        market,
        loan: LoanInfo::default(),
        drop_to_liquidation: None,
    };

    // Act
    let table = format_table(&[offer], &HashMap::new(), now());

    // Assert
    assert_eq!(
        first_row(&table),
        [
            "siUSD",
            "0xa0b8",
            "5",
            "91.5%",
            "-",
            "-",
            "-",
            "-",
            "-",
            "-",
            "-",
            "-",
            "0x0c93c623"
        ]
    );
}

#[test]
fn total_supply_has_a_readable_unit() {
    // Arrange
    let cases = [
        (2_887_512.0, "2.89M"),
        (1_000_000.0, "1.00M"),
        (16_899.954097, "16.9K"),
        (0.101, "0.10"),
        (0.0, "0.00"),
    ];

    for (total_supply, expected) in cases {
        let offer = Offer {
            market: market(),
            loan: LoanInfo {
                total_supply: Some(total_supply),
                ..Default::default()
            },
            drop_to_liquidation: None,
        };

        // Act
        let table = format_table(&[offer], &HashMap::new(), now());

        // Assert
        assert_eq!(first_row(&table)[11], expected);
    }
}
