<div class="card" aria-hidden="true">
  {#each { length: 6 }}
    <div class="row">
      <span class="names"><span class="bar name"></span><span class="bar rates"></span></span>
      <span class="bar number"></span>
      <span class="bar number"></span>
    </div>
  {/each}
</div>

<style>
  .card {
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 2rem;
    height: 4.75rem;
    padding: 0 1.25rem;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .names {
    display: grid;
    flex: 1;
    gap: 0.625rem;
  }
  .bar {
    height: 0.75rem;
    border-radius: 0.375rem;
    background: var(--line);
    animation: breathe 2.4s ease-in-out infinite;
  }
  .name {
    width: 5rem;
  }
  .rates {
    width: min(14rem, 90%);
    height: 0.625rem;
  }
  .number {
    width: 3.5rem;
  }
  @keyframes breathe {
    50% {
      opacity: 0.5;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .bar {
      animation: none;
    }
  }
  @media (max-width: 600px) {
    .row {
      gap: 1rem;
      padding: 0 0.875rem;
    }
  }
</style>
