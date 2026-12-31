//what the gas of a loop costs

/// Medians of real reUSD loops on Morpho, checked on 2026-12-31. Opening was measured
/// on 11 transactions and closing after expiry on 4. Approvals are not included.
const GAS_TO_OPEN: f64 = 1_430_000.0;
const GAS_TO_CLOSE: f64 = 1_070_000.0;

const GWEI_PER_ETH: f64 = 1e9;

/// The gas price and the ETH price of now.
#[derive(Debug, Clone, Copy)]
pub struct Gas {
    pub price_gwei: f64,
    /// In USD.
    pub eth_price: f64,
}

impl Gas {
    /// In USD.
    pub fn entry_cost(&self) -> f64 {
        self.cost(GAS_TO_OPEN)
    }

    /// In USD. An estimate, because the gas price at expiry is unknown.
    pub fn exit_cost(&self) -> f64 {
        self.cost(GAS_TO_CLOSE)
    }

    pub fn total(&self) -> f64 {
        self.entry_cost() + self.exit_cost()
    }

    fn cost(&self, gas_used: f64) -> f64 {
        gas_used * self.price_gwei / GWEI_PER_ETH * self.eth_price
    }
}
