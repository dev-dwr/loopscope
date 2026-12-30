//Loop math, debt, LTV
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum CalcError {
    #[error("amount must be above 0, got {0}")]
    InvalidAmount(f64),
    #[error("leverage must be 1 or more, got {0}")]
    InvalidLeverage(f64),
    #[error("LTV must be 0 or more, got {0}")]
    InvalidLtv(f64),
    #[error("max LTV must be between 0 and 1, got {0}")]
    InvalidMaxLtv(f64),
}

/// How much you borrow, in the loan token.
pub fn debt(amount: f64, leverage: f64) -> Result<f64, CalcError> {
    if !amount.is_finite() || amount <= 0.0 {
        return Err(CalcError::InvalidAmount(amount));
    }
    check_leverage(leverage)?;
    Ok(amount * (leverage - 1.0))
}

/// Starting LTV. Assumes no swap costs and an oracle price equal to the market price.
pub fn ltv(leverage: f64) -> Result<f64, CalcError> {
    check_leverage(leverage)?;
    Ok(1.0 - (1.0 / leverage))
}

/// How far the oracle price can fall before liquidation.
/// Zero or less means the position can already be liquidated.
pub fn drop_to_liquidation(ltv: f64, max_ltv: f64) -> Result<f64, CalcError> {
    if !ltv.is_finite() || ltv < 0.0 {
        return Err(CalcError::InvalidLtv(ltv));
    }
    if !max_ltv.is_finite() || max_ltv <= 0.0 || max_ltv >= 1.0 {
        return Err(CalcError::InvalidMaxLtv(max_ltv));
    }
    Ok(1.0 - (ltv / max_ltv))
}

fn check_leverage(leverage: f64) -> Result<(), CalcError> {
    if !leverage.is_finite() || leverage < 1.0 {
        return Err(CalcError::InvalidLeverage(leverage));
    }
    Ok(())
}
