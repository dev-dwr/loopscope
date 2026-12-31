<script lang="ts">
  import type { Loop } from '../lib/api'
  import { filterLoops } from '../lib/color'
  import { shownProfit, shownReturn } from '../lib/costs'
  import { formatPercent, formatUsd, isNegativeUsd, shortPtName, shortToken } from '../lib/format'

  /** `loops` are all loops of the scan, not only the filtered ones. */
  let { loops, amount }: { loops: Loop[]; amount: number } = $props()

  // Every loop has the same amount, so the highest profit is also the highest return.
  // The server sends the highest profit first and unknown profits last.
  const best = $derived(loops.find((loop) => shownProfit(loop) !== null))
  const profit = $derived(best ? shownProfit(best) : null)
  const name = $derived(best ? `${shortPtName(best.pt)} / ${shortToken(best.loan_token)}` : '')
</script>

<dl>
  <div>
    <dt>Best profit</dt>
    <dd class={['value', isNegativeUsd(profit) && 'negative']}>{formatUsd(profit)}</dd>
    {#if name}<dd class="name">{name}</dd>{/if}
  </div>
  <div>
    <dt>Best return</dt>
    <dd class="value">{formatPercent(best ? shownReturn(best, amount) : null)}</dd>
    {#if name}<dd class="name">{name}</dd>{/if}
  </div>
  <div>
    <dt>Loops that pass</dt>
    <dd class="value">{filterLoops(loops, 'green').length} of {loops.length}</dd>
  </div>
</dl>

<style>
  dl {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 1rem;
    margin: 0;
  }
  div {
    padding: 1rem 1.25rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  dt,
  .name {
    color: var(--muted);
    font-size: 0.8125rem;
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .value {
    margin-top: 0.125rem;
    font-size: 1.25rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .negative {
    color: var(--red);
  }
  @media (max-width: 600px) {
    dl {
      gap: 0.5rem;
    }
    div {
      padding: 0.75rem;
    }
    dt,
    .name {
      font-size: 0.75rem;
    }
    .value {
      font-size: 1.0625rem;
    }
  }
</style>
