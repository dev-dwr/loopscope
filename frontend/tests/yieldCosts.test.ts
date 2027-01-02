import { describe, expect, it } from 'vitest'
import type { Gas } from '../src/lib/api'
import type { YieldLoop } from '../src/lib/yieldApi'
import { daysToBeat, sharedNameId, yieldCostRows, yieldName } from '../src/lib/yieldCosts'

const gas: Gas = { price_gwei: 1, eth_price: 1500, entry_cost: 2, exit_cost: 1.5 }

const loop: YieldLoop = {
  market_id: `0x1234${'0'.repeat(56)}abcd`,
  token: 'sUSDS',
  loan_token: 'USDT',
  token_yield: 0.08,
  apy_after_loan: 0.04,
  loan_costs_more: false,
  drop_to_liquidation: 0.1,
  yield_gain: 100,
  start_swap_cost: 0,
  swap_costs: 10,
  interest: 40,
  end_swap_cost: 0,
  profit: 50,
  profit_after_gas: 46.5,
  profit_per_year: 0.2,
  break_even_apy: 0.07,
  profit_at_double_rate: 6.5,
  profit_at_half_yield: -3.5,
  hold_profit: 18,
  loan_adds: 28.5,
  days_to_beat_holding: 24.2,
  exit_wait: 'no wait to USDS',
  periods: [],
}

describe('yieldCostRows', () => {
  it('goes from the yield to the profit, then compares with holding', () => {
    // Arrange is the loop above.

    // Act
    const rows = yieldCostRows(loop, gas, 5, 90)

    // Assert
    expect(rows.map(({ label, value }) => [label, value])).toEqual([
      ['Yield in 90 days', 100],
      ['Swaps in and out', -10],
      ['Borrow interest', -40],
      ['Profit before gas', 50],
      ['Gas to open', -2],
      ['Gas to close', -1.5],
      ['Profit after gas', 46.5],
      ['Just holding', 18],
      ['Loan adds', 28.5],
    ])
  })

  it('has the swaps from and to USDC if the loan token needs them', () => {
    // Arrange
    const withSwaps = { ...loop, loan_token: 'DAI', start_swap_cost: 1, end_swap_cost: 1.1 }

    // Act
    const rows = yieldCostRows(withSwaps, gas, 5, 90)

    // Assert
    expect(rows).toContainEqual({ label: 'Swap your USDC to DAI', value: -1 })
    expect(rows).toContainEqual(expect.objectContaining({ label: 'Swap what is left to USDC', value: -1.1 }))
  })

  it('shows the profit before gas if the gas is unknown', () => {
    // Arrange
    const withoutGas = { ...loop, profit_after_gas: null }

    // Act
    const rows = yieldCostRows(withoutGas, null, 5, 90)

    // Assert
    expect(rows).toContainEqual({ label: 'Profit', value: 50, note: 'gas not included', total: true })
    expect(rows.some((row) => row.label.startsWith('Gas'))).toBe(false)
  })

  it('keeps unknown values unknown', () => {
    // Arrange
    const unknown = { ...loop, start_swap_cost: null, swap_costs: null, hold_profit: null, loan_adds: null }

    // Act
    const rows = yieldCostRows(unknown, gas, 5, 1)

    // Assert
    const missing = rows.filter((row) => row.value === null).map((row) => row.label)
    expect(missing).toEqual(['Swap your USDC to USDT', 'Swaps in and out', 'Just holding', 'Loan adds'])
    expect(rows[0].label).toBe('Yield in 1 day')
  })
})

describe('daysToBeat', () => {
  it.each([
    ['rounds up', { days_to_beat_holding: 24.2 }, '25'],
    ['is 0 when the loop is better from the first day', { days_to_beat_holding: 0 }, '0'],
    ['fits when it is exactly the entered days', { days_to_beat_holding: 90 }, '90'],
    ['says when it is longer', { days_to_beat_holding: 126.4, loan_adds: -5 }, '127 days, longer than your 90'],
    ['says when it is only a bit longer', { days_to_beat_holding: 90.1, loan_adds: -0.1 }, '91 days, longer than your 90'],
    ['is never when the loop never catches up', { days_to_beat_holding: null, loan_adds: -5 }, 'never'],
    ['is unknown without quotes', { days_to_beat_holding: null, loan_adds: null }, '-'],
  ])('%s', (_, change, expected) => {
    // Arrange
    const changed = { ...loop, ...change }

    // Act
    const text = daysToBeat(changed, 90)

    // Assert
    expect(text).toBe(expected)
  })
})

describe('yieldName', () => {
  it('has both tokens and shortens an unknown address', () => {
    // Arrange
    const unknown = { ...loop, loan_token: `0xabcd${'0'.repeat(32)}1234` }

    // Act
    const names = [loop, unknown].map(yieldName)

    // Assert
    expect(names).toEqual(['sUSDS / USDT', 'sUSDS / 0xabcd…1234'])
  })
})

describe('sharedNameId', () => {
  it('gives a short market ID only to loops with the same name', () => {
    // Arrange
    const twin = { ...loop, market_id: `0x5678${'0'.repeat(56)}ef01` }
    const other = { ...loop, market_id: '0x9', loan_token: 'USDC' }
    const loops = [loop, other, twin]

    // Act
    const ids = loops.map((one) => sharedNameId(one, loops))

    // Assert
    expect(ids).toEqual(['0x1234…abcd', null, '0x5678…ef01'])
  })
})
