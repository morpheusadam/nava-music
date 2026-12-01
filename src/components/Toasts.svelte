<script lang="ts">
  import { CircleCheck, CircleAlert, Info } from '@lucide/svelte';
  import { app } from '../lib/state.svelte';
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}">
      {#if t.kind === 'success'}<CircleCheck size={17} />{:else if t.kind === 'error'}<CircleAlert size={17} />{:else}<Info size={17} />{/if}
      <span>{t.text}</span>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: 20px; bottom: calc(var(--playerbar) + 16px); display: grid; gap: 8px; z-index: 100; pointer-events: none; }
  .toast {
    display: flex; align-items: center; gap: 10px; max-width: 420px;
    padding: 11px 16px; border-radius: 12px; font-size: 13px;
    background: var(--elevated); border: 1px solid var(--border-strong);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    animation: fade-in 0.25s var(--ease);
  }
  .toast.success :global(svg) { color: var(--turquoise); }
  .toast.error :global(svg) { color: var(--danger); }
  .toast.info :global(svg) { color: var(--saffron); }
</style>
