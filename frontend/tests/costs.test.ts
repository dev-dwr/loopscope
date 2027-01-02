import { describe, expect, it } from 'vitest'
import type { Gas, Loop } from '../src/lib/api'
import { costRows, missingGasNote, shownProfit, shownReturn } from '../src/lib/costs'

const gas: Gas = { price_gwei: 1, eth_price: 1500, entry_cost: 2, exit_cost: 1.5 }

const loop: Loop = {
  market_id: '0x1',
  pt: 'PT-reUSD-20MAY2027',
  loan_token: 'USDT',
  expiry: '2027-05-20T00:00:00Z',
  days_left: 139,
  drop_to_liquidation: 0.1,
  pt_yield: 0.08,
  apy_after_loan: 0.04,
  pt_gain: 152,
  start_swap_cost: 0,
  entry_cost: 7.5,
  token_swap_cost: 3,
  token_swap_to: 'reUSD',
  pendle_fee: 4,
  price_impact: 0.5,
  exit_cost: -1,
  interest: 61.5,
  end_swap_cost: 0,
  exit_value: 5145,
  debt_at_expiry: 4061.5,
  profit: 84,
  profit_after_gas: 80.5,
  profit_per_year: 0.2,
  break_even_apy: 0.1,
  profit_at_double_rate: 20,
  average_apy: null,
  average_apy_days: null,
  profit_at_average_apy: null,
}
const ownSwaps = { loan_token: 'apxUSD', start_swap_cost: 10, end_swap_cost: 12, profit: 62, profit_after_gas: 58.5 }

const labels = (rows: { label: string }[]) => rows.map((row) => row.label)

describe('shownProfit', () => {
  it('is the profit after gas', () => {
    // Arrange is the loop above.

    // Act
    const profit = shownProfit(loop)

    // Assert
    expect(profit).toBe(80.5)
  })

  it('is the profit before gas when the gas is unknown', () => {
    // Arrange
    const noGas = { ...loop, profit_after_gas: null }

    // Act
    const profit = shownProfit(noGas)

    // Assert
    expect(profit).toBe(84)
  })
})

describe('shownReturn', () => {
  it.each([
    ['is the profit after gas divided by the amount', {}, 0.0805],
    ['uses the profit before gas when the gas is unknown', { profit_after_gas: null }, 0.084],
    ['is negative for a loss', { profit_after_gas: -50 }, -0.05],
    ['is unknown when the profit is unknown', { profit: null, profit_after_gas: null }, null],
  ])('%s', (_, change, expected) => {
    // Arrange
    const changed = { ...loop, ...change }

    // Act
    const result = shownReturn(changed, 1000)

    // Assert
    expect(result).toBe(expected)
  })
})

describe('missingGasNote', () => {
  it.each([
    [1, 'No loan at 1x, so there is no loop and no gas estimate'],
    [5, 'gas not included'],
  ])('at %ix is "%s"', (leverage, expected) => {
    // Arrange is the row itself.

    // Act
    const note = missingGasNote(leverage)

    // Assert
    expect(note).toBe(expected)
  })
})

describe('costRows', () => {
  it('lists every cost of a USDT loop, costs as negative numbers', () => {
    // Arrange is the loop above.

    // Act
    const rows = costRows(loop, gas, 5)

    // Assert
    expect(rows.map(({ label, value }) => [label, value])).toEqual([
      ['PT gain until expiry', 152],
      ['Swap USDT to reUSD', -3],
      ['Pendle fee', -4],
      ['Price impact', -0.5],
      ['Swap to exit', 1],
      ['Borrow interest', -61.5],
      ['Profit before gas', 84],
      ['Gas to open', -2],
      ['Gas to close', -1.5],
      ['Profit after gas', 80.5],
    ])
  })

  it('does not name the extra swap when its token is unknown', () => {
    // Arrange
    const unnamed = { ...loop, token_swap_to: null }

    // Act
    const rows = costRows(unnamed, gas, 5)

    // Assert
    expect(rows).toContainEqual({ label: 'Extra token swap', value: -3 })
  })

  it('has no extra swap when Pendle takes the loan token', () => {
    // Arrange
    const direct = { ...loop, token_swap_cost: 0, token_swap_to: null }

    // Act
    const rows = costRows(direct, gas, 5)

    // Assert
    expect(labels(rows).slice(0, 3)).toEqual(['PT gain until expiry', 'Pendle fee', 'Price impact'])
  })

  it('keeps a named swap that costs nothing', () => {
    // Arrange
    const free = { ...loop, token_swap_cost: 0 }

    // Act
    const rows = costRows(free, gas, 5)

    // Assert
    expect(rows).toContainEqual({ label: 'Swap USDT to reUSD', value: 0 })
  })

  it('adds the swaps of my own money for another loan token', () => {
    // Arrange
    const apx = { ...loop, ...ownSwaps }

    // Act
    const rows = costRows(apx, gas, 5)

    // Assert
    expect(rows).toContainEqual({ label: 'Swap your USDC to apxUSD', value: -10 })
    expect(rows).toContainEqual({ label: 'Swap what is left to USDC', value: -12, note: 'estimate, same % as the first swap' })
  })

  it.each([
    ['a USDT loop', loop],
    ['another loan token', { ...loop, ...ownSwaps }],
    ['an unknown entry split', { ...loop, token_swap_cost: null, pendle_fee: null, price_impact: null }],
  ])('adds up to the profit for %s', (_, any) => {
    // Arrange is the row itself.

    // Act
    const rows = costRows(any, gas, 5)

    // Assert
    const sum = rows.filter((row) => !row.total).reduce((total, row) => total + row.value!, 0)
    expect(sum).toBeCloseTo(any.profit_after_gas!)
  })

  it('marks the gas to close as an estimate', () => {
    // Arrange is the loop above.

    // Act
    const rows = costRows(loop, gas, 5)

    // Assert
    expect(rows.find((row) => row.label === 'Gas to close')?.note).toBe("estimate, at today's gas price")
  })

  it('ends at the profit, with a note, when the gas is unknown', () => {
    // Arrange
    const noGas = { ...loop, profit_after_gas: null }

    // Act
    const rows = costRows(noGas, null, 5)

    // Assert
    expect(rows.at(-1)).toEqual({ label: 'Profit', value: 84, note: 'gas not included', total: true })
    expect(labels(rows).filter((label) => label.startsWith('Gas'))).toEqual([])
  })

  it('shows the whole entry cost when its parts are unknown', () => {
    // Arrange
    const noParts = { ...loop, token_swap_cost: null, pendle_fee: null, price_impact: null }

    // Act
    const rows = costRows(noParts, gas, 5)

    // Assert
    expect(rows).toContainEqual({ label: 'Cost to enter', value: -7.5 })
    expect(labels(rows)).not.toContain('Pendle fee')
  })

  it('keeps unknown costs unknown', () => {
    // Arrange
    const unknown = { ...loop, exit_cost: null }

    // Act
    const rows = costRows(unknown, gas, 5)

    // Assert
    expect(rows).toContainEqual({ label: 'Swap to exit', value: null })
  })
})
