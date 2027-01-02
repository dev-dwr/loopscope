import type { Loop } from './api'
import { shownProfit } from './costs'

export type Color = 'green' | 'yellow' | 'red' | 'gray'
export type Filter = Color | 'all'

/** The smallest drop to liquidation that passes, as a fraction. */
export const MIN_MARGIN = 0.05

type Checked = Pick<Loop, 'profit' | 'profit_after_gas' | 'profit_at_double_rate' | 'drop_to_liquidation'>

/** Gray if the profit or one of the two checks is unknown. A loss is always red. */
export function loopColor(loop: Checked): Color {
  const profit = shownProfit(loop)
  if (profit === null) return 'gray'
  if (profit <= 0) return 'red'
  if (loop.profit_at_double_rate === null || loop.drop_to_liquidation === null) return 'gray'
  return failedChecks(loop).length > 0 ? 'yellow' : 'green'
}

/** Why a loop is yellow, or `null` if it has another color. */
export function riskReason(loop: Checked): string | null {
  return loopColor(loop) === 'yellow' ? failedChecks(loop).join(', ') : null
}

function failedChecks(loop: Checked): string[] {
  const losesAtDoubleRate = loop.profit_at_double_rate !== null && loop.profit_at_double_rate < 0
  return [
    ...(losesAtDoubleRate ? ['loses if the rate doubles'] : []),
    ...(isLowMargin(loop.drop_to_liquidation) ? ['low drop to liquidation'] : []),
  ]
}

export function isLowMargin(margin: number | null): boolean {
  return margin !== null && margin < MIN_MARGIN
}

export function filterLoops<T extends Checked>(loops: T[], filter: Filter): T[] {
  return filter === 'all' ? loops : loops.filter((loop) => loopColor(loop) === filter)
}
