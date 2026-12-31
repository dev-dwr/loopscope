<script lang="ts">
  import { morphoLink, type Gas, type Loop } from '../lib/api'
  import { costRows } from '../lib/costs'
  import { averageLabel, formatDate, formatPercent, formatUsd } from '../lib/format'

  let { loop, gas }: { loop: Loop; gas: Gas | null } = $props()
</script>

<div class="details">
  <section>
    <h3>Where the profit comes from</h3>
    <dl>
      {#each costRows(loop, gas) as { label, value, note, total } (label)}
        <div class={{ total }}>
          <dt>{label}{#if note}<small>{note}</small>{/if}</dt>
          <dd>{formatUsd(value)}</dd>
        </div>
      {/each}
    </dl>
  </section>
  <section>
    <h3>Rates and risk</h3>
    <dl>
      <div><dt>PT yield (fixed)</dt><dd>{formatPercent(loop.pt_yield)}</dd></div>
      <div><dt>Borrow rate now, with your loan</dt><dd>{formatPercent(loop.apy_after_loan)}</dd></div>
      <div><dt>{averageLabel(loop.average_apy_days)}</dt><dd>{formatPercent(loop.average_apy)}</dd></div>
      <div><dt>Profit at the average borrow rate</dt><dd>{formatUsd(loop.profit_at_average_apy)}</dd></div>
      <div><dt>You lose money if the borrow rate goes above</dt><dd>{formatPercent(loop.break_even_apy)}</dd></div>
      <div><dt>Return per year, for comparison</dt><dd>{formatPercent(loop.profit_per_year)}</dd></div>
      <div class="total"><dt>Profit if the borrow rate doubles</dt><dd>{formatUsd(loop.profit_at_double_rate)}</dd></div>
    </dl>
  </section>
  <footer>
    <span>Expires {formatDate(loop.expiry)}</span>
    <a href={morphoLink(loop.market_id)} target="_blank" rel="noreferrer">Open on Morpho</a>
  </footer>
</div>

<style>
  .details {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2rem 3.5rem;
    padding: 0.75rem 1.5rem 2rem;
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
    white-space: nowrap;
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
  @media (max-width: 600px) {
    .details {
      grid-template-columns: 1fr;
      padding: 0.5rem 0.5rem 1.5rem;
    }
  }
</style>
