use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use backend::clients::{ApiError, get_text, http_client, morpho, pendle};
use backend::domain::{PendleMarket, normalize_address};
use chrono::{DateTime, Utc};

const MORPHO_JSON: &str = include_str!("fixtures/morpho.json");
const PENDLE_JSON: &str = include_str!("fixtures/pendle.json");
const TOKEN_JSON: &str = include_str!("fixtures/token.json");

fn pendle_market() -> PendleMarket {
    PendleMarket {
        name: "USDe".to_string(),
        address: "0x01".to_string(),
        expiry: "2027-05-31T00:00:00Z".parse().unwrap(),
        pt: "0xab".to_string(),
        pt_yield: None,
        pool_usd: None,
    }
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

/// Starts a tiny local server that answers one request, and returns its URL.
fn serve_once(status: &'static str, body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]).unwrap();
        let length = body.len();
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        )
        .unwrap();
    });
    url
}

// normalize_address

#[test]
fn address_loses_chain_prefix_and_upper_case() {
    // Arrange
    let raw = "1-0xAB";

    // Act
    let result = normalize_address(raw);

    // Assert
    assert_eq!(result, "0xab");
}

// morpho

#[test]
fn morpho_market_is_read() {
    // Arrange
    let json = MORPHO_JSON;

    // Act
    let markets = morpho::parse_markets(json).unwrap();

    // Assert
    assert_eq!(markets.len(), 1);
    assert_eq!(
        markets[0].market_id,
        "0x00f01e6f516adca8e48311fcbb9e86417ea8b8067d2c584dabb9d10edb220c5d"
    );
    assert_eq!(
        markets[0].loan_token,
        "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"
    );
    assert_eq!(
        markets[0].collateral_token,
        "0x425c0ba61271e6b7a538a4c34a77ed825a81017c"
    );
    assert_eq!(markets[0].max_ltv, 0.915);
}

#[test]
fn morpho_rejects_bad_json() {
    // Arrange
    let json = "{}";

    // Act
    let result = morpho::parse_markets(json);

    // Assert
    assert!(matches!(result, Err(ApiError::Json(_))));
}

#[test]
fn morpho_accepts_999_markets() {
    // Arrange
    let json = morpho_json_with(999);

    // Act
    let markets = morpho::parse_markets(&json).unwrap();

    // Assert
    assert_eq!(markets.len(), 999);
}

#[test]
fn morpho_with_1000_markets_is_incomplete() {
    // Arrange
    let json = morpho_json_with(1000);

    // Act
    let result = morpho::parse_markets(&json);

    // Assert
    assert!(matches!(result, Err(ApiError::Incomplete { .. })));
}

fn morpho_json_with(count: usize) -> String {
    let market =
        r#"{"market_id":"0x1","loan_token":"0x2","collateral_token":"0x3","lltv_wad":"0"}"#;
    format!(r#"{{"data":[{}]}}"#, vec![market; count].join(","))
}

#[test]
fn lltv_becomes_a_fraction() {
    // Arrange
    let wad = "915000000000000000";

    // Act
    let result = morpho::parse_lltv(wad).unwrap();

    // Assert
    assert_eq!(result, 0.915);
}

#[test]
fn lltv_rejects_text_that_is_not_a_whole_number() {
    // Arrange
    let bad_values = ["abc", "0.9", "-1", ""];

    // Act
    let results = bad_values.map(morpho::parse_lltv);

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::BadLltv(_))));
    }
}

#[test]
fn token_is_read() {
    // Arrange
    let json = TOKEN_JSON;

    // Act
    let token = morpho::parse_token(json).unwrap();

    // Assert
    assert_eq!(token.symbol, "USDC");
    assert_eq!(token.decimals, 6);
}

#[test]
fn token_rejects_bad_json() {
    // Arrange
    let json = "{}";

    // Act
    let result = morpho::parse_token(json);

    // Assert
    assert!(matches!(result, Err(ApiError::Json(_))));
}

/// A real response, for which Morpho itself reported a borrow APY of 7.7547%.
#[test]
fn state_is_read_with_its_borrow_apy() {
    // Arrange
    let json = r#"{"data":{"total_supply_assets":"22161174307643","total_borrow_assets":"20275839273844","rate_at_target_per_second_wad":"1635960782"}}"#;

    // Act
    let state = morpho::parse_state(json).unwrap();

    // Assert
    assert_eq!(state.total_supply, 22_161_174_307_643);
    assert_eq!(state.total_borrow, 20_275_839_273_844);
    assert!((state.borrow_apy - 0.077547).abs() < 1e-4);
    assert_eq!(state.rate_at_target, 1.635960782e-9);
}

#[test]
fn state_rejects_bad_values() {
    // Arrange
    let bad_number = r#"{"data":{"total_supply_assets":"1.5","total_borrow_assets":"1","rate_at_target_per_second_wad":"1"}}"#;

    // Act
    let results = [bad_number, "{}"].map(morpho::parse_state);

    // Assert
    assert!(matches!(results[0], Err(ApiError::BadState(_))));
    assert!(matches!(results[1], Err(ApiError::Json(_))));
}

#[test]
fn price_can_be_missing() {
    // Arrange
    let jsons = [r#"{"data":{"price":0.9998}}"#, r#"{"data":{"price":null}}"#];

    // Act
    let prices = jsons.map(|json| morpho::parse_price(json).unwrap());

    // Assert
    assert_eq!(prices, [Some(0.9998), None]);
}

// pendle

#[test]
fn pendle_page_is_read() {
    // Arrange
    let json = PENDLE_JSON;

    // Act
    let page = pendle::parse_page(json).unwrap();

    // Assert
    assert_eq!(page.total, 527);
    assert_eq!(page.markets.len(), 1);
    assert_eq!(page.markets[0].name, "USDe");
    assert_eq!(
        page.markets[0].address,
        "0x00b0d4645233b74fd84f39ea3df52bd0202a1448"
    );
    assert_eq!(
        page.markets[0].expiry,
        "2027-05-31T00:00:00Z".parse::<DateTime<Utc>>().unwrap()
    );
    assert_close(page.markets[0].pt_yield.unwrap(), 0.0550001665723161);
    assert_close(page.markets[0].pool_usd.unwrap(), 14948.464891529753);
    assert_eq!(
        page.markets[0].pt,
        "0x2757eea99c54dcb9e319ae00f08fe841e4574450"
    );
}

#[test]
fn missing_yield_and_pool_are_none() {
    // Arrange
    let details = [
        "",
        r#","details":null"#,
        r#","details":{}"#,
        r#","details":{"impliedApy":null,"liquidity":null}"#,
    ];
    let pages = details.map(|details| {
        format!(
            r#"{{"total":1,"results":[{{"name":"USDe","address":"0x1","expiry":"2027-05-31T00:00:00.000Z","pt":"1-0x2"{details}}}]}}"#
        )
    });

    // Act
    let results = pages.map(|json| pendle::parse_page(&json).unwrap());

    // Assert
    for page in results {
        assert_eq!(page.markets[0].pt_yield, None);
        assert_eq!(page.markets[0].pool_usd, None);
    }
}

#[test]
fn pendle_rejects_bad_json() {
    // Arrange
    let json = "{}";

    // Act
    let result = pendle::parse_page(json);

    // Assert
    assert!(matches!(result, Err(ApiError::Json(_))));
}

#[test]
fn pendle_is_done_only_when_total_is_reached() {
    // Arrange
    let mut markets = Vec::new();
    let pages = [1, 2].map(|_| pendle::PendlePage {
        total: 2,
        markets: vec![pendle_market()],
    });

    // Act
    let done = pages.map(|page| pendle::add_page(&mut markets, page).unwrap());

    // Assert
    assert_eq!(done, [false, true]);
    assert_eq!(markets.len(), 2);
}

#[test]
fn pendle_empty_page_before_total_is_incomplete() {
    // Arrange
    let mut markets = vec![pendle_market()];
    let empty_page = pendle::PendlePage {
        total: 2,
        markets: vec![],
    };

    // Act
    let result = pendle::add_page(&mut markets, empty_page);

    // Assert
    assert!(matches!(result, Err(ApiError::Incomplete { .. })));
}

// get_text

#[tokio::test]
async fn get_text_returns_the_body() {
    // Arrange
    let http = http_client().unwrap();
    let url = serve_once("200 OK", "hello");

    // Act
    let body = get_text(&http, &url).await.unwrap();

    // Assert
    assert_eq!(body, "hello");
}

#[tokio::test]
async fn status_429_and_500_are_http_errors() {
    for (status, code) in [
        ("429 Too Many Requests", 429),
        ("500 Internal Server Error", 500),
    ] {
        // Arrange
        let http = http_client().unwrap();
        let url = serve_once(status, "{}");

        // Act
        let result = get_text(&http, &url).await;

        // Assert
        let Err(ApiError::Http(error)) = result else {
            panic!("expected an HTTP error for {status}");
        };
        assert_eq!(error.status().unwrap().as_u16(), code);
    }
}
