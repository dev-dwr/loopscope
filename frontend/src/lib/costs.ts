import type { Gas, Loop } from './api'
import { shortToken } from './format'


export interface CostRow {
  label: string
  /** In USD. A cost is negative, unknown is `null`. */
  value: number | null
  note?: string
  /** A sum of the rows above it. */
  total?: boolean
}

/** Why there is no gas. At 1x the server does not load it. */
export function missingGasNote(leverage: number): string {
  return leverage === 1 ? 'No loan at 1x, so there is no loop and no gas estimate' : 'gas not included'
}

/** The profit after gas, or before gas if the gas is unknown. */
export function shownProfit(loop: Pick<Loop, 'profit' | 'profit_after_gas'>): number | null {
  return loop.profit_after_gas ?? loop.profit
}

/** The shown profit as a fraction of my `amount`, until expiry. Not scaled to a year. */
export function shownReturn(loop: Pick<Loop, 'profit' | 'profit_after_gas'>, amount: number): number | null {
  const profit = shownProfit(loop)
  return profit === null ? null : profit / amount
}

/** Everything between the gain of the PT and the profit. The rows that are not totals add up to it. */
export function costRows(loop: Loop, gas: Gas | null, leverage: number): CostRow[] {
  return [
    { label: 'PT gain until expiry', value: loop.pt_gain },
    // 0 means that the loan token is USDC or USDT, so there is nothing to swap.
    ...(loop.start_swap_cost === 0
      ? []
      : [{ label: `Swap your USDC to ${shortToken(loop.loan_token)}`, value: cost(loop.start_swap_cost) }]),
    ...entryRows(loop),
    { label: 'Swap to exit', value: cost(loop.exit_cost) },
    { label: 'Borrow interest', value: cost(loop.interest) },
    ...(loop.end_swap_cost === 0
      ? []
      : [
          {
            label: 'Swap what is left to USDC',
            value: cost(loop.end_swap_cost),
            note: 'estimate, same % as the first swap',
          },
        ]),
    ...profitRows(loop, gas, leverage),
  ]
}

function entryRows(loop: Loop): CostRow[] {
  if (loop.token_swap_cost === null) return [{ label: 'Cost to enter', value: cost(loop.entry_cost) }]
  // Pendle takes some loan tokens directly, so there is nothing to swap.
  const noSwap = loop.token_swap_cost === 0 && loop.token_swap_to === null
  return [
    ...(noSwap ? [] : [{ label: tokenSwapLabel(loop), value: cost(loop.token_swap_cost) }]),
    { label: 'Pendle fee', value: cost(loop.pendle_fee) },
    { label: 'Price impact', value: cost(loop.price_impact) },
  ]
}

function tokenSwapLabel(loop: Loop): string {
  if (loop.token_swap_to === null) return 'Extra token swap'
  return `Swap ${shortToken(loop.loan_token)} to ${loop.token_swap_to}`
}

export function profitRows(loop: Pick<Loop, 'profit' | 'profit_after_gas'>, gas: Gas | null, leverage: number): CostRow[] {
  if (!gas) return [{ label: 'Profit', value: loop.profit, note: missingGasNote(leverage), total: true }]
  return [
    { label: 'Profit before gas', value: loop.profit, total: true },
    { label: 'Gas to open', value: cost(gas.entry_cost) },
    { label: 'Gas to close', value: cost(gas.exit_cost), note: "estimate, at today's gas price" },
    { label: 'Profit after gas', value: loop.profit_after_gas, total: true },
  ]
}

export function cost(value: number | null): number | null {
  return value === null ? null : 0 - value
}
