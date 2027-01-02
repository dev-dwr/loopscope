//! The yield-bearing stablecoins to compare with the borrow rates.
//!
//! The value of a token is counted in its base asset, not in USD. So its yield does not
//! show if the base asset moves away from $1. Each token below names its base asset.
//!
//! To add a token:
//! 1. Check on-chain that the address has the right `symbol()`.
//! 2. If the contract has `convertToAssets`, use the token's own address and
//!    `CONVERT_TO_ASSETS`. The base asset is the symbol of the token in `asset()`.
//! 3. If not, use the oracle of one of its Morpho markets and `ORACLE_PRICE`. Check what
//!    the oracle counts in, and that it already existed 90 days ago.
//! 4. Write all addresses in lower case.
//! 5. Check how long it takes to leave without a swap, on-chain and in the issuer's docs.
//!    Write the date of the check, because issuers can change this at any time.

/// `convertToAssets(10^18)`. Only the growth is used, so the decimals don't matter.
pub const CONVERT_TO_ASSETS: &str =
    "0x07a2d13a0000000000000000000000000000000000000000000000000de0b6b3a7640000";

/// `price()` of a Morpho oracle.
pub const ORACLE_PRICE: &str = "0xa035b1fe";

#[derive(Debug)]
pub struct YieldToken {
    pub symbol: &'static str,
    pub address: &'static str,
    /// The contract that knows the value.
    pub value_contract: &'static str,
    /// The call that gives the value.
    pub value_call: &'static str,
    /// How long it takes to leave without a swap, and when I checked that.
    pub exit_wait: &'static str,
}

pub const YIELD_TOKENS: [YieldToken; 7] = [
    // Base asset: USDe
    YieldToken {
        symbol: "sUSDe",
        address: "0x9d39a5de30e57443bff2a8307a4256c8797a3497",
        value_contract: "0x9d39a5de30e57443bff2a8307a4256c8797a3497",
        value_call: CONVERT_TO_ASSETS,
        exit_wait: "no wait to USDe, but Ethena can set 1 to 7 days again (checked 2027-01-02)",
    },
    // Base asset: USDS
    YieldToken {
        symbol: "sUSDS",
        address: "0xa3931d71877c0e7a3148cb7eb4463524fec27fbd",
        value_contract: "0xa3931d71877c0e7a3148cb7eb4463524fec27fbd",
        value_call: CONVERT_TO_ASSETS,
        exit_wait: "no wait to USDS (checked 2027-01-02)",
    },
    // Base asset: USDC
    YieldToken {
        symbol: "syrupUSDC",
        address: "0x80ac24aa929eaf5013f6436cda2a7ba190f5cc0b",
        value_contract: "0x80ac24aa929eaf5013f6436cda2a7ba190f5cc0b",
        value_call: CONVERT_TO_ASSETS,
        exit_wait: "usually under 1 day to USDC, up to 30 days (checked 2027-01-02)",
    },
    // Base asset: USDT
    YieldToken {
        symbol: "syrupUSDT",
        address: "0x356b8d89c1e1239cbbb9de4815c39a1474d5ba7d",
        value_contract: "0x356b8d89c1e1239cbbb9de4815c39a1474d5ba7d",
        value_call: CONVERT_TO_ASSETS,
        exit_wait: "usually under 1 day to USDT, up to 30 days (checked 2027-01-02)",
    },
    // Base asset: USD. The oracle of its Morpho markets reads a "reUSD/USD exchange rate".
    YieldToken {
        symbol: "reUSD",
        address: "0x5086bf358635b81d8c47c66d1c8b9e567db70c72",
        value_contract: "0xa66a4f03fd8031973f8c7718904ce32385f54e70",
        value_call: ORACLE_PRICE,
        exit_wait: "no wait up to a daily limit, then a queue without a fixed time; needs KYC (checked 2027-01-02)",
    },
    // Base asset: trUSD
    YieldToken {
        symbol: "strUSD",
        address: "0x280839980a7ed0d7717f64125fe241012e5f5815",
        value_contract: "0x280839980a7ed0d7717f64125fe241012e5f5815",
        value_call: CONVERT_TO_ASSETS,
        exit_wait: "7 days to trUSD (checked 2027-01-02)",
    },
    // Base asset: iUSD
    YieldToken {
        symbol: "siUSD",
        address: "0xdbdc1ef57537e34680b898e1febd3d68c7389bcb",
        value_contract: "0xdbdc1ef57537e34680b898e1febd3d68c7389bcb",
        value_call: CONVERT_TO_ASSETS,
        exit_wait: "no wait to iUSD; from there to USDC usually no wait, else a queue without a fixed time (checked 2027-01-02)",
    },
];
