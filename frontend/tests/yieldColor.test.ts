import { describe, expect, it } from 'vitest'
import { yieldColor, yieldReason } from '../src/lib/yieldColor'

const periods = (week: number | null, month: number | null, quarter: number | null) => [
  { days: 7, yield: 0.06, borrow_rate: 0.05, gap: week },
  { days: 30, yield: 0.06, borrow_rate: 0.05, gap: month },
  { days: 90, yield: 0.06, borrow_rate: 0.05, gap: quarter },
]
const good = { loan_adds: 20, loan_costs_more: false, drop_to_liquidation: 0.12, periods: periods(0.01, 0.02, 0.03) }
/** What the server sends if the loan costs more than the yield: it gets no quotes. */
const noQuotes = { loan_adds: null, loan_costs_more: true, drop_to_liquidation: null }

describe('yieldColor', () => {
  it.each([
    ['green when every check passes', {}, 'green'],
    ['green when the drop is exactly 5%', { drop_to_liquidation: 0.05 }, 'green'],
    ['yellow when the drop is below 5%', { drop_to_liquidation: 0.0499 }, 'yellow'],
    ['yellow when the 7-day gap is exactly 0', { periods: periods(0, 0.02, 0.03) }, 'yellow'],
    ['yellow when the 30-day gap is negative', { periods: periods(0.01, -0.02, 0.03) }, 'yellow'],
    ['yellow when the 90-day gap is negative', { periods: periods(0.01, 0.02, -0.03) }, 'yellow'],
    ['red when the loan adds exactly 0', { loan_adds: 0 }, 'red'],
    ['red when the loan adds less than 0', { loan_adds: -1 }, 'red'],
    ['red when the loan costs more, even without quotes', noQuotes, 'red'],
    ['red when holding earns more, even with unknown checks', { loan_adds: -1, drop_to_liquidation: null, periods: [] }, 'red'],
    ['gray when it is unknown what the loan adds', { loan_adds: null }, 'gray'],
    ['gray when it is also unknown if the loan costs more', { loan_adds: null, loan_costs_more: null }, 'gray'],
    ['gray when the drop is unknown', { drop_to_liquidation: null }, 'gray'],
    ['gray when one gap is unknown', { periods: periods(0.01, 0.02, null) }, 'gray'],
    ['gray when there are no periods', { periods: [] }, 'gray'],
    ['gray when one check fails and another is unknown', { drop_to_liquidation: 0.01, periods: periods(0.01, 0.02, null) }, 'gray'],
  ])('is %s', (_, change, expected) => {
    // Arrange
    const loop = { ...good, ...change }

    // Act
    const color = yieldColor(loop)

    // Assert
    expect(color).toBe(expected)
  })
})

describe('yieldReason', () => {
  it.each([
    ['is null when every check passes', {}, null],
    ['says that holding earns more', { loan_adds: -1 }, 'holding earns more'],
    ['says that the loan costs more', noQuotes, 'the loan costs more than the yield'],
    ['names one gap', { periods: periods(0.01, -0.02, 0.03) }, 'yield not above borrow rate for 30 days'],
    ['names all gaps', { periods: periods(0, -0.02, -0.03) }, 'yield not above borrow rate for 7, 30 and 90 days'],
    ['names the low drop', { drop_to_liquidation: 0.04 }, 'drop to liquidation below 5%'],
    [
      'names a gap and the low drop',
      { periods: periods(-0.01, 0.02, 0.03), drop_to_liquidation: 0.04 },
      'yield not above borrow rate for 7 days, drop to liquidation below 5%',
    ],
    [
      'names every unknown value',
      { loan_adds: null, drop_to_liquidation: null, periods: periods(0.01, null, null) },
      'unknown: what the loan adds, drop to liquidation, 30-day gap, 90-day gap',
    ],
  ])('%s', (_, change, expected) => {
    // Arrange
    const loop = { ...good, ...change }

    // Act
    const reason = yieldReason(loop)

    // Assert
    expect(reason).toBe(expected)
  })
})
