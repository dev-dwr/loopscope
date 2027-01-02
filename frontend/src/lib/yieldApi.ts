import { load, type Gas, type Hidden } from './api'

/** The JSON of `/api/yield-loops`. Money is in USD, percentages are fractions, unknown values are `null`. */
export interface YieldScanResult {
  amount: number
  leverage: number
  days: number
  loan: number
  scanned_at: string
  /** The same for every loop. */
  gas: Gas | null
  hidden: Hidden
  /** Highest `loan_adds` first, unknown ones last. */
  loops: YieldLoop[]
}

/** What compares the loop with holding or with other rates is after gas, or before gas if `gas` is `null`. */
export interface YieldLoop {
  market_id: string
  token: string
  loan_token: string
  /** The lower yield of 7 and 30 days. The profit assumes that it stays the same. */
  token_yield: number | null
  apy_after_loan: number | null
  /** If true, the loop gets no quotes, so its costs and its profit are `null`. */
  loan_costs_more: boolean | null
  drop_to_liquidation: number | null
  yield_gain: number | null
  /** Your own money from USDC into the loan token. 0 if the loan token is USDC or USDT. */
  start_swap_cost: number | null
  /** The swaps into the token and back. */
  swap_costs: number | null
  interest: number | null
  /** What is left back into USDC. An estimate from the cost of the first swap. */
  end_swap_cost: number | null
  /** Before gas. */
  profit: number | null
  profit_after_gas: number | null
  profit_per_year: number | null
  break_even_apy: number | null
  profit_at_double_rate: number | null
  profit_at_half_yield: number | null
  /** What your own money earns with the same token and no loan. */
  hold_profit: number | null
  /** The profit minus `hold_profit`. */
  loan_adds: number | null
  /** 0 if the loop is better from the first day, `null` if it never is. */
  days_to_beat_holding: number | null
  /** How long it takes to leave without a swap, and when that was checked. */
  exit_wait: string | null
  /** The last 7, 30 and 90 days, without your loan. */
  periods: YieldPeriod[]
}

export interface YieldPeriod {
  days: number
  yield: number | null
  borrow_rate: number | null
  gap: number | null
}

export function loadYieldLoops(amount: number, leverage: number, days: number): Promise<YieldScanResult> {
  return load('/api/yield-loops', { amount, leverage, days })
}
