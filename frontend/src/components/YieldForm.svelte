<script lang="ts">
  interface Props {
    scanning: boolean
    onscan: (amount: number, leverage: number, days: number) => void
  }
  let { scanning, onscan }: Props = $props()

  let amount = $state<number | null>()
  let leverage = $state<number | null>()
  let days = $state<number | null>()

  function submit(event: SubmitEvent) {
    event.preventDefault()
    if (scanning || amount == null || leverage == null || days == null) return
    onscan(amount, leverage, days)
  }
</script>

<div class="card">
  <form onsubmit={submit}>
    <label>
      Amount in USD
      <input type="number" step="any" inputmode="decimal" placeholder="e.g. 1000" required bind:value={amount} />
    </label>
    <label>
      Leverage
      <input type="number" step="any" inputmode="decimal" placeholder="e.g. 5" required bind:value={leverage} />
    </label>
    <label>
      Days (1 to 365)
      <input type="number" min="1" max="365" step="1" inputmode="numeric" placeholder="e.g. 90" required bind:value={days} />
    </label>
    <button type="submit" disabled={scanning}>Scan</button>
  </form>
</div>

<style>
  .card {
    padding: 1.25rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  form {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr)) auto;
    align-items: end;
    gap: 1rem;
  }
  label {
    display: grid;
    gap: 0.4rem;
    color: var(--muted);
    font-size: 0.875rem;
  }
  input {
    width: 100%;
    height: 3rem;
    padding: 0 0.9rem;
    border: 1px solid var(--control);
    border-radius: 0.5rem;
    background: var(--background);
    color: var(--text);
    font: inherit;
    font-size: 1.125rem;
    font-variant-numeric: tabular-nums;
  }
  button {
    height: 3rem;
    padding: 0 2rem;
    border: 0;
    border-radius: 0.5rem;
    background: var(--accent);
    color: var(--on-accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    transition: background-color 150ms ease;
  }
  button:hover:not(:disabled) {
    background: var(--accent-dark);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  @media (prefers-reduced-motion: reduce) {
    button {
      transition: none;
    }
  }
  @media (max-width: 600px) {
    .card {
      padding: 0.875rem;
    }
    form {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 0.75rem 0.5rem;
    }
    label {
      font-size: 0.8125rem;
    }
    input {
      padding: 0 0.7rem;
    }
    button {
      grid-column: 1 / -1;
    }
  }
</style>
