use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use backend::clients::archive::{self, Block};
use backend::clients::{ApiError, http_client};
use serde_json::{Value, json};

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

/// The answer to a call that returns this number.
fn answer(number: u128) -> String {
    format!(r#"{{"jsonrpc": "2.0", "id": 1, "result": "0x{number:064x}"}}"#)
}

// url_or_default

#[test]
fn archive_url_is_tenderly_unless_it_is_set() {
    // Arrange
    let values = [None, Some(""), Some("  "), Some("http://my-node")];

    // Act
    let urls = values.map(|value| archive::url_or_default(value.map(str::to_string)));

    // Assert
    let default = "https://gateway.tenderly.co/public/mainnet";
    assert_eq!(urls, [default, default, default, "http://my-node"]);
}

// blocks

#[test]
fn block_has_its_number_and_time() {
    // Arrange
    let json = r#"{"result": {"number": "0x64", "timestamp": "0x6b383a93", "hash": "0xab"}}"#;

    // Act
    let block = archive::parse_block(json).unwrap();

    // Assert
    assert_eq!(
        block,
        Block {
            number: 100,
            timestamp: 1_798_847_123
        }
    );
}

#[test]
fn block_rejects_missing_and_bad_values() {
    // Arrange
    let bad = [
        "not json",
        r#"{"result": null}"#,
        r#"{"error": {"code": -32000, "message": "no"}}"#,
        r#"{"result": {"number": "100", "timestamp": "0x1"}}"#,
        r#"{"result": {"number": "0x1", "timestamp": "0xzz"}}"#,
    ];

    // Act
    let results = bad.map(archive::parse_block);

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::Json(_))));
    }
}

#[test]
fn a_day_has_7200_blocks() {
    // Arrange
    let latest = 1_000_000;

    // Act
    let numbers = [7, 30, 90].map(|days| archive::block_days_ago(latest, days));

    // Assert
    assert_eq!(numbers, [949_600, 784_000, 352_000]);
}

// values

#[test]
fn value_request_has_the_contract_the_call_and_the_block() {
    // Act
    let body = archive::value_request("0xab", "0xa035b1fe", 255);

    // Assert
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["method"], "eth_call");
    assert_eq!(
        body["params"],
        json!([{"to": "0xab", "data": "0xa035b1fe"}, "0xff"])
    );
}

#[test]
fn value_is_read() {
    // Arrange
    let json = answer(1_266_696_619_302_408_186);

    // Act
    let value = archive::parse_value(&json).unwrap();

    // Assert
    assert_eq!(value, Some(1_266_696_619_302_408_186.0));
}

/// Oracle prices can have more than 36 digits.
#[test]
fn value_can_be_bigger_than_a_u128() {
    // Arrange
    let json = format!(r#"{{"result": "0x1{}"}}"#, "0".repeat(63));

    // Act
    let value = archive::parse_value(&json).unwrap();

    // Assert
    assert_eq!(value, Some(2f64.powi(252)));
}

/// A call to an address without a contract gives an empty answer.
#[test]
fn value_is_unknown_before_the_contract_existed() {
    // Arrange
    let empty = r#"{"result": "0x"}"#.to_string();
    let zero = answer(0);

    // Act
    let values = [empty, zero].map(|json| archive::parse_value(&json).unwrap());

    // Assert
    assert_eq!(values, [None, None]);
}

#[test]
fn value_rejects_errors_and_bad_answers() {
    // Arrange
    let bad = [
        "not json",
        r#"{"error": {"code": 3, "message": "execution reverted"}}"#,
        r#"{"result": null}"#,
        r#"{"result": "0x12"}"#,
        r#"{"result": "12"}"#,
    ];

    // Act
    let results = bad.map(archive::parse_value);

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::Json(_))));
    }
}

/// The code tells a failed call from a limit. The message could repeat the address.
#[test]
fn node_errors_show_the_code_but_not_the_message() {
    // Arrange
    let json = r#"{"error": {"code": -32005, "message": "limit for secret-key"}}"#;

    // Act
    let error = archive::parse_value(json).unwrap_err().to_string();

    // Assert
    assert!(error.contains("-32005"));
    assert!(!error.contains("secret-key"));
}

/// The address can have an API key in it, and errors are logged.
#[tokio::test]
async fn archive_errors_do_not_show_the_address() {
    // Arrange
    let http = http_client().unwrap();
    let refused = || format!("{}/secret-key", serve_once("403 Forbidden", "{}"));
    let (for_latest, for_block, for_value) = (refused(), refused(), refused());

    // Act
    let errors = [
        archive::load_latest_block(&http, &for_latest)
            .await
            .unwrap_err(),
        archive::load_block(&http, &for_block, 1).await.unwrap_err(),
        archive::load_value(&http, &for_value, "0xab", "0x", 1)
            .await
            .unwrap_err(),
        archive::load_latest_block(&http, "no-scheme/secret-key")
            .await
            .unwrap_err(),
    ];

    // Assert
    for error in errors {
        let text = format!("{error} {error:?}");
        assert!(!text.contains("secret-key"), "{text}");
        assert!(!text.contains("127.0.0.1"), "{text}");
    }
}

/// Only the message is checked, because the debug output has the address of the connection.
#[tokio::test]
async fn a_node_that_cannot_be_reached_is_not_named_in_the_message() {
    // Arrange
    let http = http_client().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/secret-key", listener.local_addr().unwrap());
    drop(listener);

    // Act
    let error = archive::load_latest_block(&http, &url).await.unwrap_err();

    // Assert
    let message = error.to_string();
    assert!(!message.contains("secret-key"), "{message}");
    assert!(!message.contains("127.0.0.1"), "{message}");
}
