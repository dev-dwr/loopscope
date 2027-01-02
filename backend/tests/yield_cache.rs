use std::cell::Cell;
use std::collections::HashMap;

use backend::cache::{ScanCache, ScanLock};
use backend::clients::ApiError;
use backend::scanner::{Hidden, Scan};
use backend::yield_cache::YieldCache;
use backend::yield_loops::YieldScan;
use chrono::{DateTime, Utc};
use tokio::time::{Duration, Instant};

/// A clock that stands still at 20 seconds after a full minute.
fn stopped_clock() -> DateTime<Utc> {
    "2027-01-01T00:00:20Z".parse().unwrap()
}

fn empty_scan() -> Scan {
    Scan {
        offers: Vec::new(),
        tokens: HashMap::new(),
        gas: None,
        hidden: Hidden {
            leverage_too_high: 0,
            loan_too_big: 0,
            liquidated: 0,
        },
        now: stopped_clock(),
    }
}

/// Replaces the real scan, and counts how many ran.
async fn yield_scan(scans: &Cell<usize>) -> Result<YieldScan, ApiError> {
    scans.set(scans.get() + 1);
    Ok(YieldScan {
        scan: empty_scan(),
        comparisons: HashMap::new(),
    })
}

#[tokio::test(start_paused = true)]
async fn same_inputs_scan_once_and_do_not_wait() {
    // Arrange
    let cache = YieldCache::new(ScanLock::new(stopped_clock));
    let scans = Cell::new(0);
    let begin = Instant::now();

    // Act
    for _ in 0..2 {
        let result = cache.get(1_000.0, 5.0, 90, yield_scan(&scans)).await;
        result.unwrap();
    }

    // Assert
    assert_eq!(scans.get(), 1);
    assert_eq!(begin.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn every_input_is_part_of_the_key() {
    for (amount, leverage, days) in [(2_000.0, 5.0, 90), (1_000.0, 6.0, 90), (1_000.0, 5.0, 30)] {
        // Arrange
        let cache = YieldCache::new(ScanLock::new(stopped_clock));
        let scans = Cell::new(0);

        // Act
        let first = cache.get(1_000.0, 5.0, 90, yield_scan(&scans)).await;
        let second = cache.get(amount, leverage, days, yield_scan(&scans)).await;

        // Assert
        assert!(first.is_ok() && second.is_ok());
        assert_eq!(scans.get(), 2, "{amount} {leverage} {days}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_yield_scan_waits_after_a_pt_scan() {
    // Arrange
    let pt_cache = ScanCache::with_lock(ScanLock::new(stopped_clock));
    let yield_cache = YieldCache::new(pt_cache.lock());
    let scans = Cell::new(0);
    let begin = Instant::now();

    // Act
    let pt = pt_cache.get(1_000.0, 5.0, async { Ok(empty_scan()) }).await;
    let after_pt = begin.elapsed();
    let yields = yield_cache.get(1_000.0, 5.0, 90, yield_scan(&scans)).await;

    // Assert
    assert!(pt.is_ok() && yields.is_ok());
    assert_eq!(after_pt, Duration::ZERO);
    assert!(begin.elapsed() >= Duration::from_secs(41));
}

#[tokio::test(start_paused = true)]
async fn a_pt_scan_waits_after_a_yield_scan() {
    // Arrange
    let pt_cache = ScanCache::with_lock(ScanLock::new(stopped_clock));
    let yield_cache = YieldCache::new(pt_cache.lock());
    let scans = Cell::new(0);
    let begin = Instant::now();

    // Act
    let yields = yield_cache.get(1_000.0, 5.0, 90, yield_scan(&scans)).await;
    let after_yields = begin.elapsed();
    let pt = pt_cache.get(1_000.0, 5.0, async { Ok(empty_scan()) }).await;

    // Assert
    assert!(pt.is_ok() && yields.is_ok());
    assert_eq!(after_yields, Duration::ZERO);
    assert!(begin.elapsed() >= Duration::from_secs(41));
}
