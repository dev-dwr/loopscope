<script lang="ts">
  import { loadLoops, type ScanResult } from './lib/api'
  import { filterLoops, type Filter } from './lib/color'
  import Filters from './components/Filters.svelte'
  import { GAS_NOT_INCLUDED } from './lib/costs'
  import { formatAgo, formatGwei, formatWholeUsd } from './lib/format'
  import LoopTable from './components/LoopTable.svelte'
  import ScanForm from './components/ScanForm.svelte'

  let result = $state.raw<ScanResult | null>(null)
  let error = $state('')
  let startedAt = $state<number | null>(null)
  let now = $state(Date.now())
  let filter = $state<Filter>('all')

  const secondsPassed = $derived(startedAt === null ? 0 : Math.max(0, Math.floor((now - startedAt) / 1000)))
  const shown = $derived(result ? filterLoops(result.loops, filter) : [])

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(timer)
  })

  async function scan(amount: number, leverage: number) {
    result = null
    error = ''
    filter = 'all'
    now = startedAt = Date.now()
    try {
      result = await loadLoops(amount, leverage)
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason)
    } finally {
      now = Date.now()
      startedAt = null
    }
  }
</script>

<main>
  <h1>Loopscope</h1>
  <ScanForm scanning={startedAt !== null} onscan={scan} />

  {#if startedAt !== null}
    <p class="message">
      <span role="status">Scanning, this takes about a minute</span>
      <span class="seconds">{secondsPassed}s</span>
    </p>
  {/if}
  {#if error}
    <p class="message error" role="alert">{error}</p>
  {/if}

  {#if result}
    <section aria-label="Results">
      <p class="summary">
        <span>{formatWholeUsd(result.amount)} at {result.leverage}x</span>
        <span>Updated {formatAgo(Date.parse(result.scanned_at), now)}</span>
        <span>{result.gas ? `Gas ${formatGwei(result.gas.price_gwei)}` : `Profit before gas, ${GAS_NOT_INCLUDED}`}</span>
        <span>
          Hidden: {result.hidden.leverage_too_high} leverage too high, {result.hidden.loan_too_big} loan too big,
          {result.hidden.liquidated} would be liquidated
        </span>
      </p>
      <Filters loops={result.loops} selected={filter} onselect={(chosen) => (filter = chosen)} />
      {#if shown.length > 0}
        <LoopTable loops={shown} amount={result.amount} gas={result.gas} />
      {:else}
        <p class="message">{result.loops.length > 0 ? 'No loops in this group.' : 'No loops found for these inputs.'}</p>
      {/if}
    </section>
  {/if}
  <p class="note">Uses today's rates, prices and gas.</p>
</main>

<style>
  main {
    max-width: 54rem;
    margin: 0 auto;
    padding: 4rem 1.5rem;
  }
  h1 {
    margin: 0 0 2rem;
    font-size: 1.75rem;
    letter-spacing: -0.02em;
  }
  section {
    margin-top: 3rem;
  }
  .summary {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1.5rem;
    margin: 0 0 1.25rem;
    color: var(--muted);
    font-size: 0.9375rem;
  }
  .message {
    margin: 2rem 0;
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
    margin: 2rem 0 0;
    color: var(--muted);
    font-size: 0.875rem;
  }
  section :global(table) {
    margin-top: 1.25rem;
  }
  @media (max-width: 600px) {
    main {
      padding: 2rem 0.75rem;
    }
  }
</style>
