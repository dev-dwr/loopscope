/** The JSON of `/api/loops`. Money is in USD, percentages are fractions, unknown numbers are `null`. */
export interface ScanResult {
  amount: number
  leverage: number
  loan: number
  scanned_at: string
  /** The same for every loop. */
  gas: Gas | null
  hidden: Hidden
  /** Highest profit first, unknown profits last. */
  loops: Loop[]
}

export interface Gas {
  price_gwei: number
  eth_price: number
  entry_cost: number
  /** An estimate at today's gas price. */
  exit_cost: number
}

export interface Hidden {
  leverage_too_high: number
  loan_too_big: number
  liquidated: number
}

/** The profit per year, at the break-even rate and at other rates is after gas, or before gas if `gas` is `null`. */
export interface Loop {
  market_id: string
  pt: string
  loan_token: string
  expiry: string
  days_left: number
  drop_to_liquidation: number | null
  pt_yield: number | null
  apy_after_loan: number | null
  pt_gain: number | null
  /** Your own money from USDC into the loan token. 0 if the loan token is USDC or USDT. */
  start_swap_cost: number | null
  /** The sum of the next three values. */
  entry_cost: number | null
  token_swap_cost: number | null
  /** What the token swap turns the loan token into. `null` if it is unknown or there is no swap. */
  token_swap_to: string | null
  pendle_fee: number | null
  price_impact: number | null
  exit_cost: number | null
  interest: number | null
  /** What is left back into USDC. An estimate from the cost of the first swap. */
  end_swap_cost: number | null
  exit_value: number | null
  debt_at_expiry: number | null
  /** Before gas. */
  profit: number | null
  profit_after_gas: number | null
  profit_per_year: number | null
  break_even_apy: number | null
  profit_at_double_rate: number | null
  average_apy: number | null
  average_apy_days: number | null
  profit_at_average_apy: number | null
}

const UNREACHABLE = "Can't reach the server. Check that the backend is running."

export function loadLoops(amount: number, leverage: number): Promise<ScanResult> {
  return load('/api/loops', { amount, leverage })
}

/** Throws an `Error` with a message that can be shown to the user. */
export async function load<Result>(path: string, inputs: Record<string, number>): Promise<Result> {
  const query = new URLSearchParams(Object.entries(inputs).map(([name, value]) => [name, String(value)]))
  const response = await fetch(`${path}?${query}`).catch(() => null)
  // Without a backend, the proxy answers with something that is not JSON.
  const body = await response?.json().catch(() => null)
  if (!response || !body) throw new Error(UNREACHABLE)
  if (!response.ok) throw new Error(errorText(body.error))
  return body
}

function errorText(error: unknown): string {
  if (typeof error !== 'string' || !error) return 'The scan failed. Please try again.'
  return error[0].toUpperCase() + error.slice(1)
}

/** Morpho redirects this to the full address of the market. */
export function morphoLink(marketId: string): string {
  return `https://app.morpho.org/ethereum/market/${marketId}`
}
