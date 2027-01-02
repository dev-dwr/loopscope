const MISSING = '-'

const cents = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' })
const dollars = new Intl.NumberFormat('en-US', {
  style: 'currency',
  currency: 'USD',
  maximumFractionDigits: 0,
})
const percents = new Intl.NumberFormat('en-US', {
  style: 'percent',
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
})
const limits = new Intl.NumberFormat('en-US', { style: 'percent', maximumFractionDigits: 1 })
const gweis = new Intl.NumberFormat('en-US', { maximumSignificantDigits: 2 })
const dates = new Intl.DateTimeFormat('en-GB', {
  day: 'numeric',
  month: 'short',
  year: 'numeric',
  timeZone: 'UTC',
})

export function formatUsd(value: number | null): string {
  return value === null ? MISSING : withoutMinusZero(cents.format(value))
}

/** Whether `formatUsd` shows a minus. A tiny loss is shown as $0.00, so it does not count. */
export function isNegativeUsd(value: number | null): boolean {
  return value !== null && formatUsd(value).startsWith('-')
}

export function formatWholeUsd(value: number): string {
  return withoutMinusZero(dollars.format(value))
}

/** `value` is a fraction: 0.05 is 5%. */
export function formatPercent(value: number | null): string {
  return value === null ? MISSING : withoutMinusZero(percents.format(value))
}

/** For a fixed limit in a text: 0.05 is "5%", not "5.0%". */
export function formatLimit(value: number): string {
  return limits.format(value)
}

/** Gas is often far below 1 gwei, so it keeps two digits instead of two decimals. */
export function formatGwei(value: number): string {
  return `${gweis.format(value)} gwei`
}

export function formatDate(iso: string): string {
  return dates.format(new Date(iso))
}

/** "Average borrow rate (22 days)", or without the days if they are unknown. */
export function averageLabel(days: number | null): string {
  const label = 'Average borrow rate'
  if (days === null) return label
  return days < 1 ? `${label} (<1 day)` : `${label} (${plural(Math.round(days), 'day')})`
}

/** Both times are in milliseconds. */
export function formatAgo(then: number, now: number): string {
  const minutes = Math.floor((now - then) / 60_000)
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${plural(minutes, 'minute')} ago`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${plural(hours, 'hour')} ago`
  return `${plural(Math.floor(hours / 24), 'day')} ago`
}

/** "PT-reUSD-20MAY2027" is "reUSD". */
export function shortPtName(pt: string): string {
  return pt.replace(/^PT-/, '').replace(/-\d{1,2}[A-Z]{3}\d{4}$/, '')
}

/** Shortens the address that the server sends for an unknown token. */
export function shortToken(token: string): string {
  return /^0x[0-9a-f]{40}$/i.test(token) ? `${token.slice(0, 6)}…${token.slice(-4)}` : token
}

function plural(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? '' : 's'}`
}

/** Small losses round to "-$0.00", which looks like a mistake. */
function withoutMinusZero(text: string): string {
  return /[1-9]/.test(text) ? text : text.replace('-', '')
}
