<script lang="ts">
  import type { Gas, Loop } from '../lib/api'
  import { isLowMargin, loopColor, MIN_MARGIN, riskReason } from '../lib/color'
  import { shownProfit, shownReturn } from '../lib/costs'
  import { formatLimit, formatPercent, formatUsd, isNegativeUsd, shortPtName, shortToken } from '../lib/format'
  import LoopDetails from './LoopDetails.svelte'

  interface Props {
    loops: Loop[]
    amount: number
    leverage: number
    gas: Gas | null
  }
  let { loops, amount, leverage, gas }: Props = $props()

  const meanings = {
    green: 'passes the checks',
    yellow: 'risky',
    red: 'loses money',
    gray: 'unknown, some data is missing',
  }
  const belowLimit = `below ${formatLimit(MIN_MARGIN)}`
  let openId = $state<string | null>(null)

  function toggle(id: string) {
    openId = openId === id ? null : id
  }
</script>

<div class="card">
  <table>
    <thead>
      <tr>
        <th scope="col">Loop</th>
        <th scope="col">Profit</th>
        <th scope="col">Return</th>
        <th scope="col">Days</th>
        <th scope="col">Drop to liquidation</th>
      </tr>
    </thead>
    <tbody>
      {#each loops as loop (loop.market_id)}
        <tr class={['row', loopColor(loop), openId === loop.market_id && 'open']}>
          <td>
            <!-- The button covers the whole row, see the styles. -->
            <button type="button" aria-expanded={openId === loop.market_id} onclick={() => toggle(loop.market_id)}>
              <span class="names">
                <span class="name">{shortPtName(loop.pt)}</span>
                <span class="sr-only">{meanings[loopColor(loop)]}</span>
                <span class="more">
                  <span class="rates">
                    PT yield {formatPercent(loop.pt_yield)} · borrow {shortToken(loop.loan_token)} at {formatPercent(
                      loop.apy_after_loan,
                    )}
                  </span>
                  {#if riskReason(loop)}<span class="reason">{riskReason(loop)}</span>{/if}
                </span>
              </span>
            </button>
          </td>
          <td class={['profit', isNegativeUsd(shownProfit(loop)) && 'negative']}>{formatUsd(shownProfit(loop))}</td>
          <td>{formatPercent(shownReturn(loop, amount))}</td>
          <td>{loop.days_left}</td>
          <td>
            {formatPercent(loop.drop_to_liquidation)}{#if isLowMargin(loop.drop_to_liquidation)}<strong
                class="warning"
                title={belowLimit}><span aria-hidden="true">!</span><span class="sr-only">, {belowLimit}</span></strong
              >{/if}
          </td>
        </tr>
        {#if openId === loop.market_id}
          <tr class="opened {loopColor(loop)}">
            <td colspan="5"><LoopDetails {loop} {gas} {leverage} /></td>
          </tr>
        {/if}
      {/each}
    </tbody>
  </table>
</div>

<style>
  .card {
    overflow: hidden;
    margin-top: 1.25rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th {
    padding: 0.75rem 1.25rem 0.75rem 0.5rem;
    color: var(--muted);
    font-size: 0.8125rem;
    font-weight: 400;
    text-align: right;
    white-space: nowrap;
  }
  th:first-child {
    padding-left: 1.25rem;
    text-align: left;
  }
  td {
    padding: 0;
  }
  .row,
  .opened {
    position: relative;
  }
  .row {
    border-top: 1px solid var(--line);
    transition: background-color 150ms ease;
  }
  .row:hover,
  .open,
  .opened {
    background: var(--surface-hover);
  }
  .green {
    --status: var(--green);
  }
  .yellow {
    --status: var(--yellow);
  }
  .red {
    --status: var(--red);
  }
  .gray {
    --status: var(--gray);
  }
  /* The status line on the left. It continues along the opened details. */
  .row td:first-child::before,
  .opened td::before {
    content: '';
    position: absolute;
    inset: 0 auto 0 0;
    width: 3px;
    background: var(--status);
  }
  .row td {
    padding: 1rem 1.25rem 1rem 0.5rem;
    text-align: right;
    white-space: nowrap;
  }
  .row td:first-child {
    padding-left: 1.25rem;
    text-align: left;
    white-space: normal;
  }
  .row .profit {
    font-size: 1.25rem;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .row .negative {
    color: var(--red);
  }
  button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  button::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  button:focus-visible {
    outline: none;
  }
  button:focus-visible::after {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .names {
    display: grid;
    min-width: 0;
  }
  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .more {
    display: grid;
    color: var(--muted);
    font-size: 0.8125rem;
  }
  /* Out of the flow, so the numbers of the column line up. Clicks go to the row. */
  .warning {
    position: absolute;
    margin-left: 0.2rem;
    pointer-events: none;
    color: var(--red);
  }
  @media (prefers-reduced-motion: reduce) {
    .row {
      transition: none;
    }
  }
  @media (max-width: 600px) {
    th:first-child {
      width: 100%;
    }
    th,
    .row td {
      padding-inline: 0.3rem;
    }
    th:first-child,
    .row td:first-child {
      padding-left: 0.875rem;
    }
    th:last-child,
    .row td:last-child {
      padding-right: 0.75rem;
    }
    th {
      font-size: 0.75rem;
      vertical-align: bottom;
      white-space: normal;
    }
    .row td {
      font-size: 0.8125rem;
    }
    .row .profit {
      font-size: 1.0625rem;
    }
    .name {
      font-size: 0.9375rem;
    }
    /* Too long for the first column, so it goes below the whole row. */
    .row td {
      padding-bottom: 2.3rem;
    }
    /* One more line, for the reason. */
    .row.yellow td {
      padding-bottom: 3.425rem;
    }
    .more {
      position: absolute;
      right: 0.75rem;
      bottom: 0.9rem;
      left: 0.875rem;
      font-size: 0.75rem;
    }
    .rates,
    .reason {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }
  @media (max-width: 360px) {
    th,
    .row td {
      padding-inline: 0.2rem;
    }
    .row td {
      font-size: 0.75rem;
    }
    .row .profit {
      font-size: 0.9375rem;
    }
    .reason {
      font-size: 0.6875rem;
    }
  }
</style>
