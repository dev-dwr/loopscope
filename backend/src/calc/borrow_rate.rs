//utilization and borrow APY
use super::profit::DAYS_PER_YEAR;

const SECONDS_PER_YEAR: f64 = 365.0 * 24.0 * 60.0 * 60.0;

/// Morpho moves the rate to keep 90% of the supply borrowed.
const TARGET_UTILIZATION: f64 = 0.9;

/// The rate is 4 times higher at 100% utilization, and 4 times lower at 0%.
const CURVE_STEEPNESS: f64 = 4.0;

/// The borrowed part of the supply. An empty market counts as 0.
pub fn utilization(borrow: u128, supply: u128) -> f64 {
    if supply == 0 {
        return 0.0;
    }
    borrow as f64 / supply as f64
}

/// Borrow APY from Morpho's AdaptiveCurveIRM, compounded. `rate_at_target` is per second.
pub fn borrow_apy(utilization: f64, rate_at_target: f64) -> f64 {
    let curve = if utilization > TARGET_UTILIZATION {
        let error = (utilization - TARGET_UTILIZATION) / (1.0 - TARGET_UTILIZATION);
        1.0 + error * (CURVE_STEEPNESS - 1.0)
    } else {
        let error = (utilization - TARGET_UTILIZATION) / TARGET_UTILIZATION;
        1.0 + error * (1.0 - 1.0 / CURVE_STEEPNESS)
    };
    (rate_at_target * curve * SECONDS_PER_YEAR).exp_m1()
}

/// The APY if a debt grows this much in `days`, compounded. A `growth` of 1.1 means 10% more.
pub fn apy_from_growth(growth: f64, days: f64) -> f64 {
    growth.powf(DAYS_PER_YEAR / days) - 1.0
}
