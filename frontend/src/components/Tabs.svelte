<script lang="ts" module>
  export type Tab = 'pt' | 'yield'
</script>

<script lang="ts">
  let { selected, onselect }: { selected: Tab; onselect: (tab: Tab) => void } = $props()

  const tabs: { id: Tab; label: string }[] = [
    { id: 'pt', label: 'PT loops' },
    { id: 'yield', label: 'Yield loops' },
  ]
  const buttons: HTMLButtonElement[] = $state([])

  function move(event: KeyboardEvent, index: number) {
    const targets: Record<string, number> = {
      ArrowLeft: (index - 1 + tabs.length) % tabs.length,
      ArrowRight: (index + 1) % tabs.length,
      Home: 0,
      End: tabs.length - 1,
    }
    const target = targets[event.key]
    if (target === undefined || event.altKey || event.ctrlKey || event.metaKey) return
    event.preventDefault()
    onselect(tabs[target].id)
    buttons[target].focus()
  }
</script>

<div class="tabs" role="tablist" aria-label="Kind of loop">
  {#each tabs as { id, label }, index (id)}
    <button
      bind:this={buttons[index]}
      type="button"
      role="tab"
      id="{id}-tab"
      aria-controls="{id}-panel"
      aria-selected={selected === id}
      tabindex={selected === id ? 0 : -1}
      onclick={() => onselect(id)}
      onkeydown={(event) => move(event, index)}>{label}</button
    >
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    gap: 1.5rem;
    max-width: 54rem;
    margin: 0 auto;
    padding: 0.5rem 1.5rem 0;
  }
  button {
    min-height: 2.75rem;
    padding: 0;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--muted);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  button:hover {
    color: var(--text);
  }
  button[aria-selected='true'] {
    border-color: var(--accent);
    color: var(--accent);
  }
  @media (max-width: 600px) {
    .tabs {
      padding-inline: 0.75rem;
    }
  }
</style>
