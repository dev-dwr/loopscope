import { describe, expect, it } from 'vitest'
import { filterLoops, isLowMargin, loopColor, riskReason } from '../src/lib/color'

const good = { profit: 80, profit_after_gas: 78, profit_at_double_rate: 20, drop_to_liquidation: 0.12 }

describe('loopColor', () => {
  it.each([
    ['green when every check passes', {}, 'green'],
    ['green when the profit at 2x rate is exactly 0', { profit_at_double_rate: 0 }, 'green'],
    ['green when the margin is exactly 5%', { drop_to_liquidation: 0.05 }, 'green'],
    ['yellow when the profit at 2x rate is negative', { profit_at_double_rate: -0.01 }, 'yellow'],
    ['yellow when the margin is below 5%', { drop_to_liquidation: 0.0499 }, 'yellow'],
    ['red when the profit is exactly 0', { profit_after_gas: 0 }, 'red'],
    ['red when only the gas makes it a loss', { profit: 1, profit_after_gas: -1 }, 'red'],
    ['green when the gas is unknown and the profit before gas is good', { profit_after_gas: null }, 'green'],
    ['red when the gas is unknown and it loses before gas', { profit: -1, profit_after_gas: null }, 'red'],
    ['red when it loses money, even with a low margin', { profit_after_gas: -5, drop_to_liquidation: 0.01 }, 'red'],
    ['gray when the profit is unknown', { profit: null, profit_after_gas: null }, 'gray'],
    ['gray when the profit at 2x rate is unknown', { profit_at_double_rate: null }, 'gray'],
    ['gray when the margin is unknown', { drop_to_liquidation: null }, 'gray'],
    ['gray when one check fails and the other is unknown', { profit_at_double_rate: null, drop_to_liquidation: 0.01 }, 'gray'],
    ['red when it loses money, even with unknown checks', { profit_after_gas: -5, profit_at_double_rate: null, drop_to_liquidation: null }, 'red'],
    ['red when the profit is exactly 0, even with unknown checks', { profit_after_gas: 0, profit_at_double_rate: null, drop_to_liquidation: null }, 'red'],
  ])('is %s', (_, change, expected) => {
    // Arrange
    const loop = { ...good, ...change }

    // Act
    const color = loopColor(loop)

    // Assert
    expect(color).toBe(expected)
  })
})

describe('riskReason', () => {
  it.each([
    ['names the doubled rate', { profit_at_double_rate: -1 }, 'loses if the rate doubles'],
    ['names the low drop', { drop_to_liquidation: 0.04 }, 'low drop to liquidation'],
    ['names both', { profit_at_double_rate: -1, drop_to_liquidation: 0.04 }, 'loses if the rate doubles, low drop to liquidation'],
    ['is null when every check passes', {}, null],
    ['is null for a loss, which is not yellow', { profit_after_gas: -5, profit_at_double_rate: -9 }, null],
    ['is null for an unknown check, which is not yellow', { profit_at_double_rate: null, drop_to_liquidation: 0.04 }, null],
  ])('%s', (_, change, expected) => {
    // Arrange
    const loop = { ...good, ...change }

    // Act
    const reason = riskReason(loop)

    // Assert
    expect(reason).toBe(expected)
  })
})

describe('isLowMargin', () => {
  it('is false for an unknown margin', () => {
    // Arrange
    const margin = null

    // Act
    const low = isLowMargin(margin)

    // Assert
    expect(low).toBe(false)
  })
})

describe('filterLoops', () => {
  const loss = { ...good, profit_after_gas: -1 }

  it('keeps everything for "all"', () => {
    // Arrange
    const loops = [good, loss]

    // Act
    const kept = filterLoops(loops, 'all')

    // Assert
    expect(kept).toEqual([good, loss])
  })

  it('keeps only the loops of the chosen color', () => {
    // Arrange
    const loops = [good, loss]

    // Act
    const kept = filterLoops(loops, 'red')

    // Assert
    expect(kept).toEqual([loss])
  })
})
