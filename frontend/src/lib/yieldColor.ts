import { isLowMargin, MIN_MARGIN, type Color } from './color'
import { formatLimit } from './format'
import type { YieldLoop } from './yieldApi'

type Checked = Pick<YieldLoop, 'loan_adds' | 'loan_costs_more' | 'drop_to_liquidation' | 'periods'>

const PERIODS = [7, 30, 90]
const lists = new Intl.ListFormat('en-GB')

/** Red comes first: a loan that costs more gets no quotes, so its other values are unknown. */
export function yieldColor(loop: Checked): Color {
  if (redReason(loop) !== null) return 'red'
  if (unknownValues(loop).length > 0) return 'gray'
  return failedChecks(loop).length > 0 ? 'yellow' : 'green'
}

/** Why a loop has its color, or `null` if it is green. */
export function yieldReason(loop: Checked): string | null {
  switch (yieldColor(loop)) {
    case 'red':
      return redReason(loop)
    case 'gray':
      return `unknown: ${unknownValues(loop).join(', ')}`
    case 'yellow':
      return failedChecks(loop).join(', ')
    case 'green':
      return null
  }
}

function redReason(loop: Checked): string | null {
  if (loop.loan_costs_more) return 'the loan costs more than the yield'
  return loop.loan_adds !== null && loop.loan_adds <= 0 ? 'holding earns more' : null
}

function unknownValues(loop: Checked): string[] {
  return [
    ...(loop.loan_adds === null ? ['what the loan adds'] : []),
    ...(loop.drop_to_liquidation === null ? ['drop to liquidation'] : []),
    ...PERIODS.filter((days) => gap(loop, days) === null).map((days) => `${days}-day gap`),
  ]
}

function failedChecks(loop: Checked): string[] {
  const badPeriods = PERIODS.filter((days) => (gap(loop, days) ?? 0) <= 0).map(String)
  return [
    ...(badPeriods.length > 0 ? [`yield not above borrow rate for ${lists.format(badPeriods)} days`] : []),
    ...(isLowMargin(loop.drop_to_liquidation) ? [`drop to liquidation below ${formatLimit(MIN_MARGIN)}`] : []),
  ]
}

function gap(loop: Checked, days: number): number | null {
  return loop.periods.find((period) => period.days === days)?.gap ?? null
}
