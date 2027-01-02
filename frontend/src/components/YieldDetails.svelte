<script lang="ts">
  import { morphoLink, type Gas } from '../lib/api'
  import { formatPercent, formatUsd, isNegativeUsd } from '../lib/format'
  import type { YieldLoop } from '../lib/yieldApi'
  import { yieldCostRows } from '../lib/yieldCosts'

  let { loop, gas, leverage, days }: { loop: YieldLoop; gas: Gas | null; leverage: number; days: number } = $props()
</script>

<div class="details">
  <section>
    <h3>Where the profit comes from</h3>
    {#if loop.loan_costs_more && loop.profit === null}
      <p class="no-quotes">
        The loan costs more than the yield, so Loopscope did not ask for swap quotes. Without them, the costs and the
        profit are unknown.
      </p>
    {:else}
      <dl>
        {#each yieldCostRows(loop, gas, leverage, days) as { label, value, note, total } (label)}
          <div class={{ total }}>
            <dt>{label}{#if note}<small>{note}</small>{/if}</dt>
            <dd class={{ negative: total && isNegativeUsd(value) }}>{formatUsd(value)}</dd>
          </div>
        {/each}
      </dl>
    {/if}
  </section>
  <section>
    <h3>Rates and risk</h3>
    <table>
      <thead>
        <tr>
          <th scope="col">Last</th>
          <th scope="col">Yield</th>
          <th scope="col">Borrow rate</th>
          <th scope="col">Gap</th>
        </tr>
      </thead>
      <tbody>
        {#each loop.periods as period (period.days)}
          <tr>
            <th scope="row">{period.days} days</th>
            <td>{formatPercent(period.yield)}</td>
            <td>{formatPercent(period.borrow_rate)}</td>
            <td class={{ negative: period.gap !== null && period.gap <= 0 }}>{formatPercent(period.gap)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <dl class="stress">
      <div>
        <dt>Profit if the borrow rate doubles</dt>
        <dd class={{ negative: isNegativeUsd(loop.profit_at_double_rate) }}>{formatUsd(loop.profit_at_double_rate)}</dd>
      </div>
      <div>
        <dt>Profit if the yield halves</dt>
        <dd class={{ negative: isNegativeUsd(loop.profit_at_half_yield) }}>{formatUsd(loop.profit_at_half_yield)}</dd>
      </div>
      <div class="exit"><dt>Getting out without a swap</dt><dd>{loop.exit_wait ?? '-'}</dd></div>
    </dl>
  </section>
  <footer>
    <a href={morphoLink(loop.market_id)} target="_blank" rel="noreferrer">Open on Morpho</a>
  </footer>
</div>

<style>
  .details {
    /* Without this, opening a row changes the column widths of the list. */
    contain: inline-size;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1rem;
    padding: 0.25rem 1.25rem 1.25rem;
    font-size: 0.9375rem;
    animation: open 180ms ease-out;
  }
  @keyframes open {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  section {
    min-width: 0;
    padding: 1.125rem 1.25rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--background);
  }
  h3 {
    margin: 0 0 0.75rem;
    font-size: 0.9375rem;
    font-weight: 600;
  }
  dl {
    margin: 0;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.35rem 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
    text-align: right;
    white-space: nowrap;
  }
  table {
    width: 100%;
    margin-bottom: 0.5rem;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    padding: 0.35rem 0;
    text-align: right;
  }
  th {
    color: var(--muted);
    font-weight: 400;
  }
  th:first-child {
    text-align: left;
  }
  thead th {
    font-size: 0.8125rem;
  }
  .stress {
    padding-top: 0.35rem;
    border-top: 1px solid var(--line);
  }
  .exit {
    display: block;
  }
  .exit dd {
    text-align: left;
    white-space: normal;
  }
  .no-quotes {
    margin: 0;
    color: var(--muted);
  }
  .negative {
    color: var(--red);
  }
  .total {
    margin-top: 0.35rem;
    padding-top: 0.7rem;
    border-top: 1px solid var(--line);
    font-weight: 600;
  }
  .total dt {
    color: inherit;
  }
  small {
    display: block;
    color: var(--muted);
    font-size: 0.8125rem;
    font-weight: 400;
  }
  footer {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 2rem;
    color: var(--muted);
    font-size: 0.875rem;
  }
  a {
    color: var(--accent);
  }
  @media (prefers-reduced-motion: reduce) {
    .details {
      animation: none;
    }
  }
  @media (max-width: 600px) {
    .details {
      grid-template-columns: 1fr;
      padding: 0.25rem 0.75rem 1rem 0.875rem;
    }
    section {
      padding: 1rem;
    }
  }
</style>
