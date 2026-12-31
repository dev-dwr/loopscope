/** The JSON of `/api/loops`. Money is in USD, percentages are fractions, unknown numbers are `null`. */
export interface ScanResult {
  amount: number
  leverage: number
  loan: number
  scanned_at: string
  hidden: Hidden
  /** Highest profit first, unknown profits last. */
  loops: Loop[]
}

export interface Hidden {
  leverage_too_high: number
  loan_too_big: number
  liquidated: number
}

export interface Loop {
  market_id: string
  pt: string
  loan_token: string
  expiry: string
  days_left: number
  drop_to_liquidation: number | null
  pt_yield: number | null
  apy_after_loan: number | null
  entry_cost: number | null
  exit_value: number | null
  debt_at_expiry: number | null
  profit: number | null
  profit_per_year: number | null
  break_even_apy: number | null
  profit_at_double_rate: number | null
  average_apy: number | null
  average_apy_days: number | null
  profit_at_average_apy: number | null
}

const UNREACHABLE = "Can't reach the server. Check that the backend is running."

/** Throws an `Error` with a message that can be shown to the user. */
export async function loadLoops(amount: number, leverage: number): Promise<ScanResult> {
  const query = new URLSearchParams({ amount: String(amount), leverage: String(leverage) })
  const response = await fetch(`/api/loops?${query}`).catch(() => null)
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
