import type { Gas } from './api'
import { cost, profitRows, type CostRow } from './costs'
import { shortToken } from './format'
import type { YieldLoop } from './yieldApi'

const wholeNumbers = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 })

/** From the yield down to the profit, then what the same money earns without a loan. */
export function yieldCostRows(loop: YieldLoop, gas: Gas | null, leverage: number, days: number): CostRow[] {
  return [
    { label: `Yield in ${days} ${days === 1 ? 'day' : 'days'}`, value: loop.yield_gain },
    // 0 means that the loan token is USDC or USDT, so there is nothing to swap.
    ...(loop.start_swap_cost === 0
      ? []
      : [{ label: `Swap your USDC to ${shortToken(loop.loan_token)}`, value: cost(loop.start_swap_cost) }]),
    { label: 'Swaps in and out', value: cost(loop.swap_costs) },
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
    { label: 'Just holding', value: loop.hold_profit, note: 'the same token without a loan, before gas' },
    { label: 'Loan adds', value: loop.loan_adds, total: true },
  ]
}

/** `days` are the entered ones. "never" if the loop never catches up with holding. */
export function daysToBeat(loop: Pick<YieldLoop, 'days_to_beat_holding' | 'loan_adds'>, days: number): string {
  const needed = loop.days_to_beat_holding
  if (needed === null) return loop.loan_adds === null ? '-' : 'never'
  const shown = wholeNumbers.format(Math.ceil(needed))
  return needed > days ? `${shown} days, longer than your ${days}` : shown
}

export function yieldName(loop: Pick<YieldLoop, 'token' | 'loan_token'>): string {
  return `${loop.token} / ${shortToken(loop.loan_token)}`
}

type Named = Pick<YieldLoop, 'market_id' | 'token' | 'loan_token'>

/** The short market ID if another loop has the same name, else `null`. */
export function sharedNameId(loop: Named, loops: Named[]): string | null {
  const isShared = loops.some((other) => other.market_id !== loop.market_id && yieldName(other) === yieldName(loop))
  return isShared ? `${loop.market_id.slice(0, 6)}…${loop.market_id.slice(-4)}` : null
}
