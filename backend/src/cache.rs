//! Keeps the results of recent scans, and runs only one scan at a time.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use moka::future::Cache;
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::sleep;
use tracing::info;

use crate::clients::ApiError;
use crate::scanner::Scan;

pub(crate) const KEEP_FOR: Duration = Duration::from_secs(5 * 60);
pub(crate) const MAX_RESULTS: u64 = 100;

const SECONDS_PER_MINUTE: u64 = 60;

/// Waits a bit into the new minute, in case Pendle's clock is behind.
const CLOCK_MARGIN: Duration = Duration::from_secs(1);

/// Allows one scan at a time, of any kind, to stay under Pendle's limit.
/// The limit starts again with every full minute, and one scan can need almost all of it.
/// So a scan waits for a new minute if another one ended in the current minute.
/// Clones share the same lock.
#[derive(Clone)]
pub struct ScanLock {
    last_end: Arc<Mutex<Option<DateTime<Utc>>>>,
    now: fn() -> DateTime<Utc>,
}

impl ScanLock {
    /// `now` is the clock, so tests can use their own.
    pub fn new(now: fn() -> DateTime<Utc>) -> Self {
        Self {
            last_end: Arc::default(),
            now,
        }
    }

    pub async fn run<T>(&self, scan: impl Future<Output = T>) -> T {
        let last_end = self.last_end.lock().await;
        let wait = wait_before_scan(*last_end, (self.now)());
        if !wait.is_zero() {
            let seconds = wait.as_secs_f64().ceil();
            info!("Waiting {seconds} seconds for Pendle's limit to start again");
            sleep(wait).await;
        }
        let _running = RunningScan {
            last_end,
            now: self.now,
        };
        scan.await
    }
}

/// Saves the end time when it is dropped. So a failed or cancelled scan counts too.
struct RunningScan<'a> {
    last_end: MutexGuard<'a, Option<DateTime<Utc>>>,
    now: fn() -> DateTime<Utc>,
}

impl Drop for RunningScan<'_> {
    fn drop(&mut self) {
        *self.last_end = Some((self.now)());
    }
}

/// The time until the new minute if the last scan ended in this one, or zero.
pub fn wait_before_scan(last_end: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Duration {
    let minute = |time: DateTime<Utc>| time.timestamp().div_euclid(SECONDS_PER_MINUTE as i64);
    if last_end.map(minute) != Some(minute(now)) {
        return Duration::ZERO;
    }
    let into_minute = Duration::from_millis(now.timestamp_millis() as u64 % 60_000);
    Duration::from_secs(SECONDS_PER_MINUTE) - into_minute + CLOCK_MARGIN
}

/// The bits of the amount and the leverage, because `f64` can't be a key.
type Key = (u64, u64);

/// Clones share the same results and the same lock.
#[derive(Clone)]
pub struct ScanCache {
    results: Cache<Key, Arc<Scan>>,
    lock: ScanLock,
}

impl ScanCache {
    pub fn new() -> Self {
        Self::with_lock(ScanLock::new(Utc::now))
    }

    pub fn with_lock(lock: ScanLock) -> Self {
        Self {
            results: Cache::builder()
                .max_capacity(MAX_RESULTS)
                .time_to_live(KEEP_FOR)
                .build(),
            lock,
        }
    }

    /// For other kinds of scans, which must not run at the same time.
    pub fn lock(&self) -> ScanLock {
        self.lock.clone()
    }

    /// The saved result for these inputs. Without one, runs `scan` and saves its result.
    /// Failed scans are not saved.
    pub async fn get(
        &self,
        amount_usd: f64,
        leverage: f64,
        scan: impl Future<Output = Result<Scan, ApiError>>,
    ) -> Result<Arc<Scan>, Arc<ApiError>> {
        let key = (amount_usd.to_bits(), leverage.to_bits());
        let run = async { self.lock.run(scan).await.map(Arc::new) };
        self.results.try_get_with(key, run).await
    }
}

impl Default for ScanCache {
    fn default() -> Self {
        Self::new()
    }
}
