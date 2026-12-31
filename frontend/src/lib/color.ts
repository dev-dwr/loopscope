import type { Loop } from './api'
import { shownProfit } from './costs'

export type Color = 'green' | 'yellow' | 'red' | 'gray'
export type Filter = Color | 'all'

const MIN_MARGIN = 0.05

type Checked = Pick<Loop, 'profit' | 'profit_after_gas' | 'profit_at_double_rate' | 'drop_to_liquidation'>

export function loopColor(loop: Checked): Color {
  const profit = shownProfit(loop)
  if (profit === null) return 'gray'
  if (profit <= 0) return 'red'
  const losesAtDoubleRate = loop.profit_at_double_rate !== null && loop.profit_at_double_rate < 0
  return losesAtDoubleRate || isLowMargin(loop.drop_to_liquidation) ? 'yellow' : 'green'
}

export function isLowMargin(margin: number | null): boolean {
  return margin !== null && margin < MIN_MARGIN
}

export function filterLoops<T extends Checked>(loops: T[], filter: Filter): T[] {
  return filter === 'all' ? loops : loops.filter((loop) => loopColor(loop) === filter)
}
