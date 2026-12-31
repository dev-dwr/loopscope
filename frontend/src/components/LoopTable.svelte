<script lang="ts">
  import type { Gas, Loop } from '../lib/api'
  import { isLowMargin, loopColor } from '../lib/color'
  import { shownProfit, shownReturn } from '../lib/costs'
  import { formatPercent, formatUsd, shortPtName, shortToken } from '../lib/format'
  import LoopDetails from './LoopDetails.svelte'

  let { loops, amount, gas }: { loops: Loop[]; amount: number; gas: Gas | null } = $props()

  const meanings = {
    green: 'passes the checks',
    yellow: 'risky',
    red: 'loses money',
    gray: 'profit unknown',
  }
  let openId = $state<string | null>(null)

  function toggle(id: string) {
    openId = openId === id ? null : id
  }
</script>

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
      <tr class={['row', openId === loop.market_id && 'open']}>
        <td>
          <!-- The button covers the whole row, see the styles. -->
          <button type="button" aria-expanded={openId === loop.market_id} onclick={() => toggle(loop.market_id)}>
            <span class="dot {loopColor(loop)}"></span>
            <span class="names">
              <span class="name">{shortPtName(loop.pt)}</span>
              <span class="rates">
                PT yield {formatPercent(loop.pt_yield)} · borrow {shortToken(loop.loan_token)} at {formatPercent(
                  loop.apy_after_loan,
                )}
              </span>
              <span class="sr-only">{meanings[loopColor(loop)]}</span>
            </span>
          </button>
        </td>
        <td class="profit">{formatUsd(shownProfit(loop))}</td>
        <td>{formatPercent(shownReturn(loop, amount))}</td>
        <td>{loop.days_left}</td>
        <td>
          {formatPercent(loop.drop_to_liquidation)}{#if isLowMargin(loop.drop_to_liquidation)}<strong
              class="warning"
              title="Below 5%"><span aria-hidden="true">!</span><span class="sr-only">, below 5%</span></strong
            >{/if}
        </td>
      </tr>
      {#if openId === loop.market_id}
        <tr class="opened">
          <td colspan="5"><LoopDetails {loop} {gas} /></td>
        </tr>
      {/if}
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th {
    padding: 0.75rem;
    color: var(--muted);
    font-size: 0.875rem;
    font-weight: 400;
    text-align: right;
    white-space: nowrap;
  }
  th:first-child {
    text-align: left;
  }
  td {
    padding: 0;
  }
  .row {
    position: relative;
    border-top: 1px solid var(--line);
  }
  .row:hover,
  .open,
  .opened {
    background: var(--surface);
  }
  .row td {
    padding: 1.1rem 0.75rem;
    text-align: right;
    white-space: nowrap;
  }
  .row td:first-child {
    text-align: left;
    white-space: normal;
  }
  .row .profit {
    font-size: 1.625rem;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  button {
    display: flex;
    align-items: baseline;
    gap: 0.7rem;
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
  .rates {
    color: var(--muted);
    font-size: 0.8125rem;
  }
  .warning {
    margin-left: 0.25rem;
    color: var(--red);
  }
  @media (max-width: 600px) {
    th:first-child {
      width: 100%;
    }
    th,
    .row td {
      padding-inline: 0.3rem;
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
    button {
      gap: 0.4rem;
    }
    .name {
      font-size: 0.9375rem;
    }
    /* Too long for the first column, so it goes below the whole row. */
    .row td {
      padding-bottom: 2.3rem;
    }
    .rates {
      position: absolute;
      right: 0.3rem;
      bottom: 0.9rem;
      left: 1.325rem;
      overflow: hidden;
      font-size: 0.75rem;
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
    .rates {
      left: 1.225rem;
    }
  }
</style>
