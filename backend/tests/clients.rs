use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use backend::clients::{ApiError, get_text, http_client, morpho, pendle, post_json, rpc};
use backend::domain::{PendleMarket, normalize_address};
use chrono::{DateTime, Utc};

const MORPHO_JSON: &str = include_str!("fixtures/morpho.json");
const PENDLE_JSON: &str = include_str!("fixtures/pendle.json");
const QUOTE_JSON: &str = include_str!("fixtures/quote.json");
const TOKEN_JSON: &str = include_str!("fixtures/token.json");

fn pendle_market() -> PendleMarket {
    PendleMarket {
        name: "USDe".to_string(),
        expiry: "2027-05-31T00:00:00Z".parse().unwrap(),
        pt: "0xab".to_string(),
        pt_yield: None,
        payout_token: None,
        payout_rate: None,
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
    assert_eq!(
        markets[0].oracle,
        "0x2e803b1de0a1b283d2d894f9950c3e77beae7abf"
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

#[test]
fn morpho_skips_markets_that_cannot_be_read() {
    // Arrange
    let good = r#"{"market_id":"good","loan_token":"0x2","collateral_token":"0x3","oracle_address":"0x4","lltv_wad":"0"}"#;
    let bad_lltv = good.replace(r#""lltv_wad":"0""#, r#""lltv_wad":"abc""#);
    let no_oracle = good.replace(r#""oracle_address":"0x4","#, "");
    let json = format!(r#"{{"data":[{bad_lltv},{no_oracle},{{}},null,{good}]}}"#);

    // Act
    let markets = morpho::parse_markets(&json).unwrap();

    // Assert
    assert_eq!(markets.len(), 1);
    assert_eq!(markets[0].market_id, "good");
}

#[test]
fn morpho_without_a_readable_market_is_an_error() {
    // Arrange
    let jsons = [r#"{"data":[]}"#, r#"{"data":[{"market_id":"0x1"}]}"#];

    // Act
    let results = jsons.map(morpho::parse_markets);

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::NoMarkets { .. })));
    }
}

fn morpho_json_with(count: usize) -> String {
    let market = r#"{"market_id":"0x1","loan_token":"0x2","collateral_token":"0x3","oracle_address":"0x4","lltv_wad":"0"}"#;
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

/// A real response.
#[test]
fn state_is_read() {
    // Arrange
    let json = r#"{"data":{"total_supply_assets":"22161174307643","total_borrow_assets":"20275839273844","rate_at_target_per_second_wad":"1635960782"}}"#;

    // Act
    let state = morpho::parse_state(json).unwrap();

    // Assert
    assert_eq!(state.total_supply, 22_161_174_307_643);
    assert_eq!(state.total_borrow, 20_275_839_273_844);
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

/// Shortened from a real response.
#[test]
fn debt_history_is_read() {
    // Arrange
    let json = r#"{"data":[{"timestamp":1796256000,"total_supply_assets":"1001028","total_borrow_assets":"910028","total_borrow_shares":"910000000000"}]}"#;

    // Act
    let history = morpho::parse_debt_history(json).unwrap();

    // Assert
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].timestamp, 1_796_256_000);
    assert_eq!(history[0].assets, 910_028);
    assert_eq!(history[0].shares, 910_000_000_000);
}

#[test]
fn debt_history_rejects_bad_values() {
    // Arrange
    let bad_number =
        r#"{"data":[{"timestamp":1,"total_borrow_assets":"1.5","total_borrow_shares":"1"}]}"#;

    // Act
    let results = [bad_number, "{}"].map(morpho::parse_debt_history);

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

#[test]
fn oracle_price_is_read() {
    // Arrange
    let json = r#"{"data":{"price":"892472000000000000000000000000000000"}}"#;

    // Act
    let price = morpho::parse_oracle_price(json).unwrap();

    // Assert
    assert_eq!(price, Some(8.92472e35));
}

#[test]
fn oracle_price_is_unknown_when_it_is_missing_or_zero() {
    // Arrange
    let jsons = [
        r#"{"data":{}}"#,
        r#"{"data":{"price":null}}"#,
        r#"{"data":{"price":"0"}}"#,
    ];

    // Act
    let prices = jsons.map(|json| morpho::parse_oracle_price(json).unwrap());

    // Assert
    assert_eq!(prices, [None; 3]);
}

#[test]
fn oracle_price_rejects_text_that_is_not_a_whole_number() {
    // Arrange
    let jsons =
        ["abc", "1.5", "-1", "NaN", ""].map(|price| format!(r#"{{"data":{{"price":"{price}"}}}}"#));

    // Act
    let results = jsons.map(|json| morpho::parse_oracle_price(&json));

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::BadOraclePrice(_))));
    }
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
    assert_eq!(page.received, 1);
    assert_eq!(page.markets.len(), 1);
    assert_eq!(page.markets[0].name, "USDe");
    assert_eq!(
        page.markets[0].expiry,
        "2027-05-31T00:00:00Z".parse::<DateTime<Utc>>().unwrap()
    );
    assert_close(page.markets[0].pt_yield.unwrap(), 0.0550001665723161);
    assert_eq!(
        page.markets[0].payout_token.as_deref(),
        Some("0x4c9edd5852cd905f086c759e8383e09bff1e68b3")
    );
    assert_eq!(page.markets[0].payout_rate, Some(1.0));
    assert_eq!(
        page.markets[0].pt,
        "0x2757eea99c54dcb9e319ae00f08fe841e4574450"
    );
}

#[test]
fn missing_yield_and_payout_are_none() {
    // Arrange
    let details = [
        "",
        r#","details":null"#,
        r#","details":{}"#,
        r#","details":{"impliedApy":null},"marketInfo":null"#,
        r#","marketInfo":{}"#,
        r#","marketInfo":{"conversionRate":null}"#,
        r#","marketInfo":{"conversionRate":{"rate":null}}"#,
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
        assert_eq!(page.markets[0].payout_token, None);
        assert_eq!(page.markets[0].payout_rate, None);
    }
}

/// ONyc has an underlying asset that I can't redeem to.
#[test]
fn payout_token_must_be_one_of_the_output_tokens() {
    // Arrange
    let output_tokens = [r#""1-0xcc","1-0xAB""#, r#""1-0xcc""#, ""];
    let pages = output_tokens.map(|tokens| {
        format!(
            r#"{{"total":1,"results":[{{"name":"ONyc","address":"0x1","expiry":"2027-01-14T00:00:00.000Z","pt":"1-0x2","underlyingAsset":"1-0xab","outputTokens":[{tokens}]}}]}}"#
        )
    });

    // Act
    let results = pages.map(|json| pendle::parse_page(&json).unwrap());

    // Assert
    let payouts = results.map(|page| page.markets[0].payout_token.clone());
    assert_eq!(payouts, [Some("0xab".to_string()), None, None]);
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
    let mut list = pendle::PendleList::default();
    let pages = [1, 2].map(|_| pendle::PendlePage {
        total: 2,
        received: 1,
        markets: vec![pendle_market()],
    });

    // Act
    let done = pages.map(|page| list.add_page(page).unwrap());

    // Assert
    assert_eq!(done, [false, true]);
    assert_eq!(list.markets.len(), 2);
}

#[test]
fn pendle_skips_markets_that_cannot_be_read_but_counts_them() {
    // Arrange
    let good =
        r#"{"name":"good","address":"0x1","expiry":"2027-05-31T00:00:00.000Z","pt":"1-0x2"}"#;
    let bad_expiry = good.replace("2027-05-31T00:00:00.000Z", "soon");
    let no_pt = good.replace(r#","pt":"1-0x2""#, "");
    let json = format!(r#"{{"total":5,"results":[{bad_expiry},{no_pt},{{}},null,{good}]}}"#);

    // Act
    let page = pendle::parse_page(&json).unwrap();

    // Assert
    assert_eq!(page.received, 5);
    assert_eq!(page.markets.len(), 1);
    assert_eq!(page.markets[0].name, "good");
}

/// The first page has nothing readable, but the list goes on and is complete.
#[test]
fn pendle_list_is_complete_when_some_markets_cannot_be_read() {
    // Arrange
    let mut list = pendle::PendleList::default();
    let pages = [vec![], vec![pendle_market()]].map(|markets| pendle::PendlePage {
        total: 4,
        received: 2,
        markets,
    });

    // Act
    let done = pages.map(|page| list.add_page(page).unwrap());

    // Assert
    assert_eq!(done, [false, true]);
    assert_eq!(list.received, 4);
    assert_eq!(list.markets.len(), 1);
}

#[test]
fn pendle_without_a_readable_market_is_an_error() {
    // Arrange
    let pages = [0, 2].map(|count| pendle::PendlePage {
        total: count,
        received: count,
        markets: vec![],
    });

    // Act
    let results = pages.map(|page| pendle::PendleList::default().add_page(page));

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::NoMarkets { .. })));
    }
}

#[test]
fn pendle_empty_page_before_total_is_incomplete() {
    // Arrange
    let mut list = pendle::PendleList {
        received: 1,
        markets: vec![pendle_market()],
    };
    let empty_page = pendle::PendlePage {
        total: 2,
        received: 0,
        markets: vec![],
    };

    // Act
    let result = list.add_page(empty_page);

    // Assert
    assert!(matches!(result, Err(ApiError::Incomplete { .. })));
}

// pendle prices and quotes

#[test]
fn prices_are_read_by_normalized_address() {
    // Arrange
    let json = r#"{"prices":{"1-0xAB":0.9675,"1-0xcd":null,"1-0xef":0},"total":3,"skip":0}"#;

    // Act
    let prices = pendle::parse_prices(json).unwrap();

    // Assert
    assert_eq!(prices.len(), 1);
    assert_eq!(prices["0xab"], 0.9675);
}

#[test]
fn prices_of_27_tokens_need_two_requests() {
    // Arrange
    let addresses: BTreeSet<String> = (0..27).map(|i| format!("0x{i:040x}")).collect();

    // Act
    let urls = pendle::price_urls(&addresses);

    // Assert
    let requests: Vec<Vec<&str>> = urls
        .iter()
        .map(|url| url.split_once("?ids=").unwrap().1.split(',').collect())
        .collect();
    let sizes: Vec<usize> = requests.iter().map(Vec::len).collect();
    assert_eq!(sizes, [20, 7]);

    // The sizes add up to 27, so an equal set means no id is lost or repeated.
    let sent: BTreeSet<String> = requests.concat().iter().map(|id| id.to_string()).collect();
    let expected: BTreeSet<String> = addresses.iter().map(|a| format!("1-{a}")).collect();
    assert_eq!(sent, expected);
}

#[test]
fn a_failed_price_request_keeps_the_prices_of_the_others() {
    // Arrange
    let groups = [
        r#"{"prices":{"1-0xaa":1.5}}"#,
        "not json",
        r#"{"prices":{"1-0xbb":2.5}}"#,
    ]
    .map(pendle::parse_prices);

    // Act
    let prices = pendle::merge_prices(groups.into());

    // Assert
    assert_eq!(prices.len(), 2);
    assert_eq!(prices["0xaa"], 1.5);
    assert_eq!(prices["0xbb"], 2.5);
}

#[test]
fn quote_request_has_the_amount_both_tokens_and_only_kyberswap() {
    // Arrange
    let from = "0xloan";
    let to = "0xpt";

    // Act
    let body = pendle::quote_request(from, 5_000_654_435, to);

    // Assert
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["inputs"][0]["token"], "0xloan");
    assert_eq!(json["inputs"][0]["amount"], "5000654435");
    assert_eq!(json["outputs"][0], "0xpt");
    assert_eq!(json["aggregators"], serde_json::json!(["kyberswap"]));
}

#[test]
fn quote_is_the_output_of_the_best_route() {
    // Arrange
    let json = QUOTE_JSON;

    // Act
    let quote = pendle::parse_quote(json).unwrap();

    // Assert
    assert_eq!(quote.received, 5_161_116_919_127_059_139_582);
}

/// Shortened from a real response.
#[test]
fn quote_has_the_fee_and_the_impact_of_the_token_swap() {
    // Arrange
    let json = r#"{"routes":[{"outputs":[{"amount":"5"}],"data":{"priceImpactBreakDown":{"internalPriceImpact":-0.00095,"externalPriceImpact":-0.00056},"fee":{"usd":4.5579}}}]}"#;

    // Act
    let quote = pendle::parse_quote(json).unwrap();

    // Assert
    assert_eq!(quote.pendle_fee, Some(4.5579));
    assert_eq!(quote.external_impact, Some(-0.00056));
}

/// Shortened from a real response.
#[test]
fn quote_names_the_token_that_pendle_takes() {
    // Arrange
    let json = r#"{"routes":[{"outputs":[{"amount":"5"}],"contractParamInfo":{"contractCallParams":["0xdead",{"eps":"1"},{"tokenIn":"0xCD","tokenMintSy":"0xAB"}]}}]}"#;

    // Act
    let quote = pendle::parse_quote(json).unwrap();

    // Assert
    assert_eq!(quote.pendle_input.as_deref(), Some("0xab"));
}

#[test]
fn quote_works_without_the_token_that_pendle_takes() {
    // Arrange
    let contracts = ["null", "{}", r#"{"contractCallParams":["0xdead",{}]}"#];
    let jsons = contracts.map(|c| {
        format!(r#"{{"routes":[{{"outputs":[{{"amount":"5"}}],"contractParamInfo":{c}}}]}}"#)
    });

    // Act
    let quotes = jsons.map(|json| pendle::parse_quote(&json).unwrap());

    // Assert
    for quote in quotes {
        assert_eq!(quote.pendle_input, None);
    }
}

#[test]
fn quote_works_without_the_fee_and_the_impact() {
    // Arrange
    let data = [
        "",
        r#","data":null"#,
        r#","data":{}"#,
        r#","data":{"fee":{}}"#,
    ];
    let jsons = data.map(|d| format!(r#"{{"routes":[{{"outputs":[{{"amount":"5"}}]{d}}}]}}"#));

    // Act
    let quotes = jsons.map(|json| pendle::parse_quote(&json).unwrap());

    // Assert
    for quote in quotes {
        assert_eq!(quote.received, 5);
        assert_eq!(quote.pendle_fee, None);
        assert_eq!(quote.external_impact, None);
    }
}

#[test]
fn quote_rejects_missing_routes_and_bad_amounts() {
    // Arrange
    let jsons = [
        r#"{"routes":[]}"#,
        r#"{"routes":[{"outputs":[]}]}"#,
        r#"{"routes":[{"outputs":[{"amount":"1.5"}]}]}"#,
    ];

    // Act
    let results = jsons.map(pendle::parse_quote);

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::BadQuote)));
    }
}

#[test]
fn prices_and_quote_reject_bad_json() {
    // Arrange
    let json = "{}";

    // Act
    let prices = pendle::parse_prices(json);
    let quote = pendle::parse_quote(json);

    // Assert
    assert!(matches!(prices, Err(ApiError::Json(_))));
    assert!(matches!(quote, Err(ApiError::Json(_))));
}

// pendle tokens

#[test]
fn tokens_are_read_by_normalized_address() {
    // Arrange
    let json = r#"[{"address":"0xAB","symbol":"USDat","decimals":6}]"#;

    // Act
    let tokens = pendle::parse_tokens(json).unwrap();

    // Assert
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens["0xab"].symbol, "USDat");
    assert_eq!(tokens["0xab"].decimals, 6);
}

#[test]
fn tokens_reject_bad_json() {
    // Arrange
    let json = "{}";

    // Act
    let result = pendle::parse_tokens(json);

    // Assert
    assert!(matches!(result, Err(ApiError::Json(_))));
}

// post_json

#[tokio::test]
async fn post_json_returns_the_body() {
    // Arrange
    let http = http_client().unwrap();
    let url = serve_once("201 Created", "hello");

    // Act
    let body = post_json(&http, &url, "{}".to_string()).await.unwrap();

    // Assert
    assert_eq!(body, "hello");
}

#[tokio::test]
async fn post_json_turns_status_429_into_an_http_error() {
    // Arrange
    let http = http_client().unwrap();
    let url = serve_once("429 Too Many Requests", "{}");

    // Act
    let result = post_json(&http, &url, "{}".to_string()).await;

    // Assert
    let Err(ApiError::Http(error)) = result else {
        panic!("expected an HTTP error");
    };
    assert_eq!(error.status().unwrap().as_u16(), 429);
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

// rpc

#[test]
fn gas_price_is_read_in_gwei() {
    // Arrange
    let json = r#"{"jsonrpc":"2.0","id":1,"result":"0x3b9aca00"}"#;

    // Act
    let price = rpc::parse_gas_price(json).unwrap();

    // Assert
    assert_eq!(price, 1.0);
}

#[test]
fn gas_price_rejects_errors_and_bad_values() {
    // Arrange
    let jsons = [
        r#"{"error":{"code":-32602,"message":"no"}}"#,
        r#"{"result":null}"#,
        r#"{"result":"12"}"#,
        r#"{"result":"0xzz"}"#,
        r#"{"result":"0x0"}"#,
    ];

    // Act
    let results = jsons.map(rpc::parse_gas_price);

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::BadGasPrice)));
    }
}

#[test]
fn rpc_url_is_public_node_unless_it_is_set() {
    // Arrange
    let values = [None, Some(""), Some("  "), Some("http://my-node")];

    // Act
    let urls = values.map(|value| rpc::url_or_default(value.map(str::to_string)));

    // Assert
    let default = "https://ethereum-rpc.publicnode.com";
    assert_eq!(urls, [default, default, default, "http://my-node"]);
}

/// The address can have an API key in it, and errors are logged.
#[tokio::test]
async fn rpc_errors_do_not_show_the_address() {
    // Arrange
    let http = http_client().unwrap();
    let url = format!("{}/secret-key", serve_once("403 Forbidden", "{}"));

    // Act
    let error = rpc::load_gas_price(&http, &url).await.unwrap_err();

    // Assert
    assert!(!format!("{error} {error:?}").contains("secret-key"));
}
