<script lang="ts">
  import type { Loop } from '../lib/api'
  import { filterLoops, MIN_MARGIN, type Filter } from '../lib/color'
  import { formatLimit } from '../lib/format'

  interface Props {
    loops: Loop[]
    selected: Filter
    onselect: (filter: Filter) => void
  }
  let { loops, selected, onselect }: Props = $props()

  const limit = formatLimit(MIN_MARGIN)
  const filters: { id: Filter; label: string; meaning: string }[] = [
    { id: 'all', label: 'All', meaning: '' },
    { id: 'green', label: 'Passes', meaning: `Passes the checks: no loss if the borrow rate doubles, and a drop to liquidation of ${limit} or more.` },
    { id: 'yellow', label: 'Risky', meaning: `A profit today, but a loss if the borrow rate doubles, or a drop to liquidation below ${limit}.` },
    { id: 'red', label: 'Loses', meaning: 'The profit is 0 or less.' },
    { id: 'gray', label: 'Unknown', meaning: 'Some data is missing, so the profit or one of the checks is unknown.' },
  ]
  const meaning = $derived(filters.find((f) => f.id === selected)?.meaning)
</script>

<div class="filters" role="group" aria-label="Filter loops">
  {#each filters as { id, label } (id)}
    <button type="button" aria-pressed={selected === id} onclick={() => onselect(id)}>
      {#if id !== 'all'}<span class="dot {id}"></span>{/if}
      {label}
      <span class="count">{filterLoops(loops, id).length}</span>
    </button>
  {/each}
</div>
{#if meaning}<p>{meaning}</p>{/if}

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    min-height: 2.25rem;
    padding: 0 0.875rem;
    border: 1px solid var(--line);
    border-radius: 999px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 0.875rem;
    cursor: pointer;
    transition:
      background-color 150ms ease,
      border-color 150ms ease;
  }
  button:hover {
    background: var(--surface-hover);
  }
  button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
  }
  .count {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  p {
    margin: 0.75rem 0 0;
    color: var(--muted);
    font-size: 0.875rem;
  }
  @media (prefers-reduced-motion: reduce) {
    button {
      transition: none;
    }
  }
</style>
