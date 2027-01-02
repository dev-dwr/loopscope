use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use backend::cache::{ScanCache, ScanLock, wait_before_scan};
use backend::clients::ApiError;
use backend::scanner::{Hidden, Scan};
use chrono::{DateTime, TimeDelta, Utc};
use tokio::task::yield_now;
use tokio::time::{Duration, Instant, timeout};

fn start() -> DateTime<Utc> {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

/// A clock that stands still at 20 seconds after a full minute.
fn stopped_clock() -> DateTime<Utc> {
    start() + TimeDelta::seconds(20)
}

/// Replaces the real scan. Counts how many scans ran, and how many ran together.
#[derive(Default)]
struct FakeScanner {
    scans: AtomicUsize,
    running: AtomicUsize,
    most_running: AtomicUsize,
}

impl FakeScanner {
    /// Every scan has a time one minute after the scan before it.
    async fn scan(&self) -> Result<Scan, ApiError> {
        let earlier_scans = self.scans.fetch_add(1, Ordering::SeqCst);
        let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_running.fetch_max(running, Ordering::SeqCst);
        // Lets the other requests run in the middle of this scan.
        for _ in 0..10 {
            yield_now().await;
        }
        self.running.fetch_sub(1, Ordering::SeqCst);
        Ok(Scan {
            offers: Vec::new(),
            tokens: HashMap::new(),
            gas: None,
            hidden: Hidden {
                leverage_too_high: 0,
                loan_too_big: 0,
                liquidated: 0,
            },
            now: start() + TimeDelta::minutes(earlier_scans as i64),
        })
    }

    async fn failed_scan(&self) -> Result<Scan, ApiError> {
        self.scans.fetch_add(1, Ordering::SeqCst);
        Err(ApiError::BadQuote)
    }

    fn scans(&self) -> usize {
        self.scans.load(Ordering::SeqCst)
    }

    fn most_running(&self) -> usize {
        self.most_running.load(Ordering::SeqCst)
    }
}

#[tokio::test]
async fn same_inputs_scan_once_and_keep_the_time_of_that_scan() {
    // Arrange
    let cache = ScanCache::new();
    let scanner = FakeScanner::default();

    // Act
    let first = cache.get(1_000.0, 5.0, scanner.scan()).await.unwrap();
    let second = cache.get(1_000.0, 5.0, scanner.scan()).await.unwrap();

    // Assert
    assert_eq!(scanner.scans(), 1);
    assert_eq!(first.now, start());
    assert_eq!(second.now, start());
}

#[tokio::test]
async fn same_inputs_at_the_same_time_scan_once() {
    // Arrange
    let cache = ScanCache::new();
    let scanner = FakeScanner::default();

    // Act
    let (first, second) = tokio::join!(
        cache.get(1_000.0, 5.0, scanner.scan()),
        cache.get(1_000.0, 5.0, scanner.scan()),
    );

    // Assert
    assert_eq!(scanner.scans(), 1);
    assert_eq!(first.unwrap().now, start());
    assert_eq!(second.unwrap().now, start());
}

#[tokio::test(start_paused = true)]
async fn different_inputs_scan_twice() {
    for (amount, leverage) in [(2_000.0, 5.0), (1_000.0, 6.0), (5.0, 1_000.0)] {
        // Arrange
        let cache = ScanCache::new();
        let scanner = FakeScanner::default();

        // Act
        cache.get(1_000.0, 5.0, scanner.scan()).await.unwrap();
        cache.get(amount, leverage, scanner.scan()).await.unwrap();

        // Assert
        assert_eq!(scanner.scans(), 2, "amount {amount}, leverage {leverage}");
    }
}

#[tokio::test(start_paused = true)]
async fn failed_scan_is_tried_again() {
    // Arrange
    let cache = ScanCache::new();
    let scanner = FakeScanner::default();

    // Act
    let first = cache.get(1_000.0, 5.0, scanner.failed_scan()).await;
    let second = cache.get(1_000.0, 5.0, scanner.scan()).await;

    // Assert
    assert!(matches!(*first.unwrap_err(), ApiError::BadQuote));
    assert!(second.is_ok());
    assert_eq!(scanner.scans(), 2);
}

#[tokio::test(start_paused = true)]
async fn different_inputs_at_the_same_time_scan_one_after_the_other() {
    // Arrange
    let cache = ScanCache::new();
    let scanner = FakeScanner::default();

    // Act
    let (first, second) = tokio::join!(
        cache.get(1_000.0, 5.0, scanner.scan()),
        cache.get(2_000.0, 5.0, scanner.scan()),
    );

    // Assert
    assert!(first.is_ok() && second.is_ok());
    assert_eq!(scanner.scans(), 2);
    assert_eq!(scanner.most_running(), 1);
}

// The wait for a new minute. With `start_paused`, a sleep only moves the test clock.

#[test]
fn a_scan_waits_if_another_one_ended_in_the_same_minute() {
    // Arrange
    let last_end = start() + TimeDelta::seconds(5);
    let now = start() + TimeDelta::seconds(20);

    // Act
    let wait = wait_before_scan(Some(last_end), now);

    // Assert: 40 seconds to the new minute, and one more in case the clocks differ.
    assert_eq!(wait, Duration::from_secs(41));
}

#[test]
fn a_scan_does_not_wait_in_a_new_minute_or_without_an_earlier_scan() {
    // Arrange
    let now = start() + TimeDelta::seconds(60);
    let last_ends = [None, Some(start() + TimeDelta::seconds(59))];

    // Act
    let waits = last_ends.map(|last_end| wait_before_scan(last_end, now));

    // Assert
    assert_eq!(waits, [Duration::ZERO; 2]);
}

#[tokio::test(start_paused = true)]
async fn only_a_second_scan_waits_and_a_saved_result_does_not() {
    // Arrange
    let cache = ScanCache::with_lock(ScanLock::new(stopped_clock));
    let scanner = FakeScanner::default();
    let begin = Instant::now();

    // Act
    cache.get(1_000.0, 5.0, scanner.scan()).await.unwrap();
    let after_first = begin.elapsed();
    cache.get(1_000.0, 5.0, scanner.scan()).await.unwrap();
    let after_saved = begin.elapsed();
    cache.get(2_000.0, 5.0, scanner.scan()).await.unwrap();
    let after_second = begin.elapsed();

    // Assert
    assert_eq!(after_first, Duration::ZERO);
    assert_eq!(after_saved, Duration::ZERO);
    assert!(after_second >= Duration::from_secs(41));
}

/// A failed scan has used the limit too.
#[tokio::test(start_paused = true)]
async fn a_scan_waits_after_a_failed_one() {
    // Arrange
    let cache = ScanCache::with_lock(ScanLock::new(stopped_clock));
    let scanner = FakeScanner::default();
    let begin = Instant::now();

    // Act
    let _ = cache.get(1_000.0, 5.0, scanner.failed_scan()).await;
    cache.get(1_000.0, 5.0, scanner.scan()).await.unwrap();

    // Assert
    assert!(begin.elapsed() >= Duration::from_secs(41));
}

/// This happens when the browser closes the connection.
#[tokio::test(start_paused = true)]
async fn a_scan_waits_after_a_cancelled_one() {
    // Arrange
    let lock = ScanLock::new(stopped_clock);
    let endless = lock.run(std::future::pending::<()>());
    timeout(Duration::from_secs(5), endless).await.unwrap_err();
    let begin = Instant::now();

    // Act
    lock.run(async {}).await;

    // Assert
    assert!(begin.elapsed() >= Duration::from_secs(41));
}
