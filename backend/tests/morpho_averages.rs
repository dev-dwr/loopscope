use backend::clients::{ApiError, morpho_averages};

#[test]
fn borrow_averages_are_read_for_7_30_and_90_days() {
    // Arrange
    let json = r#"{"data": {
        "supply_apy_averages": {"7d": 0.01, "30d": 0.02, "90d": 0.03},
        "borrow_apy_averages": {"6h": 0.9, "24h": 0.8, "7d": 0.04, "30d": 0.05, "90d": 0.06, "1y": 0.7}
    }}"#;

    // Act
    let averages = morpho_averages::parse_borrow_averages(json).unwrap();

    // Assert
    assert_eq!(averages, [Some(0.04), Some(0.05), Some(0.06)]);
}

/// A young market has no average for the longer periods.
#[test]
fn a_missing_average_is_unknown() {
    // Arrange
    let json = r#"{"data": {"borrow_apy_averages": {"7d": 0.04, "30d": null}}}"#;

    // Act
    let averages = morpho_averages::parse_borrow_averages(json).unwrap();

    // Assert
    assert_eq!(averages, [Some(0.04), None, None]);
}

#[test]
fn borrow_averages_reject_bad_json() {
    // Arrange
    let bad = [
        "not json",
        r#"{"data": {}}"#,
        r#"{"data": {"borrow_apy_averages": {"7d": "high"}}}"#,
    ];

    // Act
    let results = bad.map(morpho_averages::parse_borrow_averages);

    // Assert
    for result in results {
        assert!(matches!(result, Err(ApiError::Json(_))));
    }
}
