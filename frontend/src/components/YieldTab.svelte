<script lang="ts">
  import { missingGasNote } from '../lib/costs'
  import { formatAgo, formatGwei, formatWholeUsd } from '../lib/format'
  import { loadYieldLoops, type YieldScanResult } from '../lib/yieldApi'
  import LoadingRows from './LoadingRows.svelte'
  import YieldForm from './YieldForm.svelte'
  import YieldTable from './YieldTable.svelte'

  let result = $state.raw<YieldScanResult | null>(null)
  let error = $state('')
  let startedAt = $state<number | null>(null)
  let now = $state(Date.now())

  const secondsPassed = $derived(startedAt === null ? 0 : Math.max(0, Math.floor((now - startedAt) / 1000)))

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(timer)
  })

  async function scan(amount: number, leverage: number, days: number) {
    result = null
    error = ''
    now = startedAt = Date.now()
    try {
      result = await loadYieldLoops(amount, leverage, days)
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason)
    } finally {
      now = Date.now()
      startedAt = null
    }
  }
</script>

<YieldForm scanning={startedAt !== null} onscan={scan} />

{#if startedAt !== null}
  <p class="message">
    <span role="status">This takes about a minute, or two if another scan just ran</span>
    <span class="seconds">{secondsPassed}s</span>
  </p>
  <LoadingRows />
{/if}
{#if error}
  <p class="message error" role="alert">{error}</p>
{/if}

{#if result}
  <section aria-label="Yield loop results">
    <p class="summary">
      <span>{formatWholeUsd(result.amount)} at {result.leverage}x for {result.days} {result.days === 1 ? 'day' : 'days'}</span>
      {#if result.gas}
        <span>Gas {formatGwei(result.gas.price_gwei)}</span>
      {:else if result.leverage !== 1}
        <span>Profit before gas, {missingGasNote(result.leverage)}</span>
      {/if}
      <span>Updated {formatAgo(Date.parse(result.scanned_at), now)}</span>
      <span>
        Hidden: {result.hidden.leverage_too_high} leverage too high, {result.hidden.loan_too_big} loan too big,
        {result.hidden.liquidated} would be liquidated
      </span>
    </p>
    {#if result.leverage === 1}
      <p class="message">There is no loan at 1x, so there is nothing to compare with holding.</p>
    {:else if result.loops.length > 0}
      <p class="meaning">
        Green means the loan earned more than holding and the yield was above the borrow rate over 7, 30 and 90 days. It
        can still lose money if rates change.
      </p>
      <YieldTable loops={result.loops} leverage={result.leverage} days={result.days} gas={result.gas} />
    {:else}
      <p class="message">No loops found for these inputs.</p>
    {/if}
  </section>
{/if}
<p class="note">Yields change. This is an estimate, not a promise.</p>

<style>
  .summary {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1.5rem;
    margin: 1.25rem 0;
    color: var(--muted);
    font-size: 0.875rem;
  }
  .meaning {
    margin: 0;
    color: var(--muted);
    font-size: 0.875rem;
  }
  .message {
    margin: 1.5rem 0 1rem;
  }
  .seconds {
    margin-left: 0.5rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .error {
    color: var(--red);
  }
  .note {
    margin: 1.5rem 0 0;
    color: var(--muted);
    font-size: 0.875rem;
  }
</style>
