<script lang="ts">
  import type { Gas } from '../lib/api'
  import { shownProfit } from '../lib/costs'
  import { formatPercent, formatUsd, isNegativeUsd } from '../lib/format'
  import type { YieldLoop } from '../lib/yieldApi'
  import { yieldColor, yieldReason } from '../lib/yieldColor'
  import { daysToBeat, sharedNameId, yieldName } from '../lib/yieldCosts'
  import YieldDetails from './YieldDetails.svelte'

  let { loops, leverage, days, gas }: { loops: YieldLoop[]; leverage: number; days: number; gas: Gas | null } = $props()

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
        <th scope="col">Loan adds</th>
        <th scope="col">Profit</th>
        <th scope="col">Days to beat holding</th>
        <th scope="col">Drop to liquidation</th>
      </tr>
    </thead>
    {#each loops as loop (loop.market_id)}
      <tbody class={['loop', yieldColor(loop), openId === loop.market_id && 'open']}>
        <tr>
          <td>
            <!-- The button covers both lines of the loop, see the styles. -->
            <button type="button" aria-expanded={openId === loop.market_id} onclick={() => toggle(loop.market_id)}>
              <span class="name">{yieldName(loop)}</span>
              {#if sharedNameId(loop, loops)}<span class="id">{sharedNameId(loop, loops)}</span>{/if}
            </button>
          </td>
          <td class={['main', isNegativeUsd(loop.loan_adds) && 'negative']}>{formatUsd(loop.loan_adds)}</td>
          <td class={{ negative: isNegativeUsd(shownProfit(loop)) }}>{formatUsd(shownProfit(loop))}</td>
          <td class={['days', (loop.days_to_beat_holding ?? 0) > days && 'longer']}>{daysToBeat(loop, days)}</td>
          <td>{formatPercent(loop.drop_to_liquidation)}</td>
        </tr>
        <tr class="more">
          <td colspan="5">
            <span>Yield {formatPercent(loop.token_yield)} · borrow rate now {formatPercent(loop.apy_after_loan)}</span>
            {#if yieldReason(loop)}
              <span class="reason">{yieldReason(loop)}</span>
            {:else}
              <span class="reason">Loan pays off</span>
            {/if}
          </td>
        </tr>
      </tbody>
      {#if openId === loop.market_id}
        <tbody class="opened {yieldColor(loop)}">
          <tr>
            <td colspan="5"><YieldDetails {loop} {gas} {leverage} {days} /></td>
          </tr>
        </tbody>
      {/if}
    {/each}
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
    vertical-align: bottom;
  }
  th:first-child {
    padding-left: 1.25rem;
    text-align: left;
  }
  td {
    padding: 0;
  }
  .loop,
  .opened {
    position: relative;
  }
  .loop {
    border-top: 1px solid var(--line);
    transition: background-color 150ms ease;
  }
  .loop:hover,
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
  .loop tr:first-child td:first-child::before,
  .opened td:first-child::before {
    content: '';
    position: absolute;
    inset: 0 auto 0 0;
    width: 3px;
    background: var(--status);
  }
  .loop td {
    padding: 1rem 1.25rem 0 0.5rem;
    text-align: right;
    vertical-align: baseline;
    white-space: nowrap;
  }
  .loop td:first-child {
    padding-left: 1.25rem;
    text-align: left;
    white-space: normal;
  }
  .loop .main {
    font-size: 1.25rem;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .loop .negative {
    color: var(--red);
  }
  .loop .days {
    max-width: 9rem;
    white-space: normal;
  }
  .loop .more td {
    padding-block: 0.125rem 1rem;
    color: var(--muted);
    font-size: 0.8125rem;
  }
  .more span {
    display: block;
  }
  .reason {
    color: var(--status);
  }
  .gray .reason {
    color: inherit;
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
  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .id {
    color: var(--muted);
    font-size: 0.8125rem;
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: reduce) {
    .loop {
      transition: none;
    }
  }
  /* Wide enough for "127 days, longer than your 90" on one line. */
  @media (min-width: 800px) {
    .loop .days {
      max-width: none;
      white-space: nowrap;
    }
    .loop .longer {
      font-size: 0.8125rem;
    }
  }
  /* The name gets its own line, with the four numbers below it. */
  @media (max-width: 600px) {
    table,
    thead,
    tbody,
    .opened tr,
    .opened td {
      display: block;
    }
    thead tr,
    .loop tr {
      display: grid;
      grid-template-columns: repeat(4, minmax(0, 1fr));
      align-items: baseline;
      gap: 0.25rem 0.5rem;
      padding: 0.75rem 0.75rem 0 0.875rem;
    }
    thead tr {
      align-items: end;
      padding-bottom: 0.75rem;
    }
    th:first-child,
    .loop td:first-child {
      grid-column: 1 / -1;
    }
    th,
    th:first-child,
    .loop td,
    .loop td:first-child {
      padding: 0;
    }
    th {
      font-size: 0.75rem;
    }
    .loop td {
      font-size: 0.875rem;
      overflow-wrap: anywhere;
      white-space: normal;
    }
    .loop .main {
      font-size: 1rem;
    }
    .loop .days {
      max-width: none;
    }
    .loop .longer {
      font-size: 0.75rem;
    }
    .loop .more {
      padding-block: 0.25rem 0.875rem;
    }
    .loop .more td {
      font-size: 0.75rem;
    }
  }
</style>
