//! Keeps the results of recent yield scans. They share the lock of the PT scans.

use std::sync::Arc;

use moka::future::Cache;

use crate::cache::{KEEP_FOR, MAX_RESULTS, ScanLock};
use crate::clients::ApiError;
use crate::yield_loops::YieldScan;

/// The bits of the amount and the leverage, because `f64` can't be a key. Then the days.
type Key = (u64, u64, u32);

/// Clones share the same results and the same lock.
#[derive(Clone)]
pub struct YieldCache {
    results: Cache<Key, Arc<YieldScan>>,
    lock: ScanLock,
}

impl YieldCache {
    pub fn new(lock: ScanLock) -> Self {
        Self {
            results: Cache::builder()
                .max_capacity(MAX_RESULTS)
                .time_to_live(KEEP_FOR)
                .build(),
            lock,
        }
    }

    /// The saved result for these inputs. Without one, runs `scan` and saves its result.
    /// Failed scans are not saved.
    pub async fn get(
        &self,
        amount_usd: f64,
        leverage: f64,
        days: u32,
        scan: impl Future<Output = Result<YieldScan, ApiError>>,
    ) -> Result<Arc<YieldScan>, Arc<ApiError>> {
        let key = (amount_usd.to_bits(), leverage.to_bits(), days);
        let run = async { self.lock.run(scan).await.map(Arc::new) };
        self.results.try_get_with(key, run).await
    }
}
