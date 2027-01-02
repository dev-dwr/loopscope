<script lang="ts">
  import { loadLoops, type ScanResult } from './lib/api'
  import { filterLoops, type Filter } from './lib/color'
  import Filters from './components/Filters.svelte'
  import { missingGasNote } from './lib/costs'
  import { formatAgo, formatGwei, formatWholeUsd } from './lib/format'
  import Highlights from './components/Highlights.svelte'
  import LoadingRows from './components/LoadingRows.svelte'
  import LoopTable from './components/LoopTable.svelte'
  import ScanForm from './components/ScanForm.svelte'
  import Tabs, { type Tab } from './components/Tabs.svelte'
  import YieldTab from './components/YieldTab.svelte'

  let tab = $state<Tab>('pt')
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

<header>
  <div class="bar">
    <img src="/favicon.svg?v=2" alt="" width="28" height="28" />
    <h1>Loopscope</h1>
    {#if result && tab === 'pt'}
      <p class="status">
        {#if result.gas}<span>Gas {formatGwei(result.gas.price_gwei)}</span>{/if}
        <span>Updated {formatAgo(Date.parse(result.scanned_at), now)}</span>
      </p>
    {/if}
  </div>
</header>

<Tabs selected={tab} onselect={(chosen) => (tab = chosen)} />

<main>
  <!-- Both tabs stay on the page, so each keeps its inputs and its result. -->
  <div id="pt-panel" role="tabpanel" aria-labelledby="pt-tab" hidden={tab !== 'pt'}>
    <ScanForm scanning={startedAt !== null} onscan={scan} />

    {#if startedAt !== null}
      <p class="message">
        <span role="status">Scanning, this takes about a minute</span>
        <span class="seconds">{secondsPassed}s</span>
      </p>
      <LoadingRows />
    {/if}
    {#if error}
      <p class="message error" role="alert">{error}</p>
    {/if}

    {#if result}
      <section aria-label="Results">
        <Highlights loops={result.loops} amount={result.amount} />
        <p class="summary">
          <span>{formatWholeUsd(result.amount)} at {result.leverage}x</span>
          {#if !result.gas}<span>{result.leverage === 1 ? '' : 'Profit before gas, '}{missingGasNote(result.leverage)}</span>{/if}
          <span>
            Hidden: {result.hidden.leverage_too_high} leverage too high, {result.hidden.loan_too_big} loan too big,
            {result.hidden.liquidated} would be liquidated
          </span>
        </p>
        <Filters loops={result.loops} selected={filter} onselect={(chosen) => (filter = chosen)} />
        {#if shown.length > 0}
          <LoopTable loops={shown} amount={result.amount} leverage={result.leverage} gas={result.gas} />
        {:else}
          <p class="message">{result.loops.length > 0 ? 'No loops in this group.' : 'No loops found for these inputs.'}</p>
        {/if}
      </section>
    {/if}
    <p class="note">Uses today's rates, prices and gas.</p>
  </div>
  <div id="yield-panel" role="tabpanel" aria-labelledby="yield-tab" hidden={tab !== 'yield'}>
    <YieldTab />
  </div>
</main>

<style>
  header {
    border-bottom: 1px solid var(--line);
  }
  .bar,
  main {
    max-width: 54rem;
    margin: 0 auto;
    padding: 0 1.5rem;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    min-height: 4rem;
  }
  main {
    padding-block: 2rem 3rem;
  }
  h1 {
    margin: 0;
    font-size: 1.125rem;
    letter-spacing: -0.01em;
  }
  .status {
    display: flex;
    gap: 0.125rem 1.5rem;
    margin: 0 0 0 auto;
    color: var(--muted);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  section {
    margin-top: 1rem;
  }
  .summary {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1.5rem;
    margin: 1.25rem 0;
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
  @media (max-width: 600px) {
    .bar,
    main {
      padding-inline: 0.75rem;
    }
    main {
      padding-block: 1rem 2rem;
    }
    .status {
      flex-direction: column;
      font-size: 0.75rem;
    }
    section {
      margin-top: 0.75rem;
    }
  }
</style>
