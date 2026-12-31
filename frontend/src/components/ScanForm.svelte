<script lang="ts">
  import { formatWholeUsd } from '../lib/format'

  interface Props {
    scanning: boolean
    onscan: (amount: number, leverage: number) => void
  }
  let { scanning, onscan }: Props = $props()

  let amount = $state<number | null>()
  let leverage = $state<number | null>()

  const position = $derived(
    amount && leverage && amount > 0 && leverage >= 1
      ? { loan: amount * (leverage - 1), pt: amount * leverage }
      : null,
  )

  function submit(event: SubmitEvent) {
    event.preventDefault()
    if (scanning || amount == null || leverage == null) return
    onscan(amount, leverage)
  }
</script>

<form onsubmit={submit}>
  <label>
    Amount in USD
    <input type="number" step="any" inputmode="decimal" placeholder="e.g. 1000" required bind:value={amount} />
  </label>
  <label>
    Leverage
    <input type="number" step="any" inputmode="decimal" placeholder="e.g. 5" required bind:value={leverage} />
  </label>
  <button type="submit" disabled={scanning}>Scan</button>
</form>
<p class="position">
  {#if position}
    You borrow <strong>{formatWholeUsd(position.loan)}</strong> and hold about
    <strong>{formatWholeUsd(position.pt)}</strong> of PT
  {/if}
</p>

<style>
  form {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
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
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 1.125rem;
  }
  button {
    height: 3rem;
    padding: 0 2rem;
    border: 0;
    border-radius: 0.5rem;
    background: var(--accent);
    color: white;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background: var(--accent-dark);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .position {
    min-height: 1.5em;
    margin: 1rem 0 0;
    color: var(--muted);
  }
  strong {
    color: var(--text);
    font-weight: 600;
  }
  @media (max-width: 600px) {
    form {
      grid-template-columns: 1fr;
    }
  }
</style>
