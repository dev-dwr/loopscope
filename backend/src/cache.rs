//! Keeps the results of recent scans, and runs only one scan at a time.

use std::sync::Arc;
use std::time::Duration;

use moka::future::Cache;
use tokio::sync::Mutex;

use crate::clients::ApiError;
use crate::scanner::Scan;

const KEEP_FOR: Duration = Duration::from_secs(5 * 60);
const MAX_RESULTS: u64 = 100;

/// The bits of the amount and the leverage, because `f64` can't be a key.
type Key = (u64, u64);

/// Clones share the same results and the same lock.
#[derive(Clone)]
pub struct ScanCache {
    results: Cache<Key, Arc<Scan>>,
    /// Held during a scan, to stay under Pendle's limit.
    one_scan: Arc<Mutex<()>>,
}

impl ScanCache {
    pub fn new() -> Self {
        Self {
            results: Cache::builder()
                .max_capacity(MAX_RESULTS)
                .time_to_live(KEEP_FOR)
                .build(),
            one_scan: Arc::default(),
        }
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
        let run = async {
            let _guard = self.one_scan.lock().await;
            scan.await.map(Arc::new)
        };
        self.results.try_get_with(key, run).await
    }
}

impl Default for ScanCache {
    fn default() -> Self {
        Self::new()
    }
}
