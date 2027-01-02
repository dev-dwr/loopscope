import { describe, expect, it } from 'vitest'
import {
  averageLabel,
  formatAgo,
  formatDate,
  formatGwei,
  formatLimit,
  formatPercent,
  formatUsd,
  formatWholeUsd,
  shortPtName,
  shortToken,
} from '../src/lib/format'

/** One test per row: name, input, expected text. */
function testEach<T>(format: (value: T) => string, rows: [string, T, string][]) {
  it.each(rows)('%s', (_, value, expected) => {
    // Arrange is the row itself.

    // Act
    const text = format(value)

    // Assert
    expect(text).toBe(expected)
  })
}

describe('formatUsd', () => {
  testEach(formatUsd, [
    ['shows cents and thousands', 5145.9276, '$5,145.93'],
    ['shows a loss', -71.344, '-$71.34'],
    ['shows no minus for a loss that rounds to zero', -0.001, '$0.00'],
    ['shows "-" when missing', null, '-'],
  ])
})

describe('formatWholeUsd', () => {
  testEach(formatWholeUsd, [['shows no cents', 4000, '$4,000']])
})

describe('formatPercent', () => {
  testEach(formatPercent, [
    ['turns a fraction into percent', 0.2177, '21.8%'],
    ['shows a negative value', -0.05, '-5.0%'],
    ['shows zero as a value, not as missing', 0, '0.0%'],
    ['shows "-" when missing', null, '-'],
  ])
})

describe('formatLimit', () => {
  testEach(formatLimit, [
    ['shows a whole percent without decimals', 0.05, '5%'],
    ['keeps one decimal if there is one', 0.075, '7.5%'],
  ])
})

describe('formatGwei', () => {
  testEach(formatGwei, [
    ['keeps two digits of a small price', 0.10482, '0.1 gwei'],
    ['does not round a very small price to zero', 0.0616, '0.062 gwei'],
    ['shows a high price', 23.4, '23 gwei'],
  ])
})

describe('formatDate', () => {
  testEach(formatDate, [['uses UTC, so the day never shifts', '2027-05-20T00:00:00Z', '20 May 2027']])
})

describe('averageLabel', () => {
  testEach(averageLabel, [
    ['rounds the days', 22.46, 'Average borrow rate (22 days)'],
    ['shows one day', 1.2, 'Average borrow rate (1 day)'],
    ['shows less than a day', 0.4, 'Average borrow rate (<1 day)'],
    ['leaves out unknown days', null, 'Average borrow rate'],
  ])
})

describe('formatAgo', () => {
  const seconds = (count: number) => count * 1000

  it.each([
    [59, 'just now'],
    [60, '1 minute ago'],
    [3 * 60 + 59, '3 minutes ago'],
    [60 * 60, '1 hour ago'],
    [48 * 60 * 60, '2 days ago'],
    [-5, 'just now'],
  ])('shows %i seconds as "%s"', (age, expected) => {
    // Arrange
    const then = Date.parse('2026-12-31T12:00:00Z')
    const now = then + seconds(age)

    // Act
    const text = formatAgo(then, now)

    // Assert
    expect(text).toBe(expected)
  })
})

describe('shortPtName', () => {
  testEach(shortPtName, [
    ['removes "PT-" and the date', 'PT-reUSD-20MAY2027', 'reUSD'],
    ['removes a date with a one-digit day', 'PT-siUSD-7JAN2027', 'siUSD'],
    ['keeps other dashes', 'PT-a-b-20MAY2027', 'a-b'],
    ['keeps a plain name', 'reUSD', 'reUSD'],
  ])
})

describe('shortToken', () => {
  testEach(shortToken, [
    ['keeps a symbol', 'USDT', 'USDT'],
    ['shortens an address', '0xdac17f958d2ee523a2206206994597c13d831ec7', '0xdac1…1ec7'],
  ])
})
