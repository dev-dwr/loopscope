import { describe, expect, it } from 'vitest'
import { filterLoops, isLowMargin, loopColor } from '../src/lib/color'

const good = { profit: 80, profit_at_double_rate: 20, drop_to_liquidation: 0.12 }

describe('loopColor', () => {
  it.each([
    ['green when every check passes', {}, 'green'],
    ['green when the profit at 2x rate is exactly 0', { profit_at_double_rate: 0 }, 'green'],
    ['green when the margin is exactly 5%', { drop_to_liquidation: 0.05 }, 'green'],
    ['yellow when the profit at 2x rate is negative', { profit_at_double_rate: -0.01 }, 'yellow'],
    ['yellow when the margin is below 5%', { drop_to_liquidation: 0.0499 }, 'yellow'],
    ['red when the profit is exactly 0', { profit: 0 }, 'red'],
    ['red when it loses money, even with a low margin', { profit: -5, drop_to_liquidation: 0.01 }, 'red'],
    ['gray when the profit is unknown', { profit: null }, 'gray'],
  ])('is %s', (_, change, expected) => {
    // Arrange
    const loop = { ...good, ...change }

    // Act
    const color = loopColor(loop)

    // Assert
    expect(color).toBe(expected)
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
  const loss = { ...good, profit: -1 }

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
