<script lang="ts">
  import { CircleCheck, CircleAlert } from '@lucide/svelte';
  import { app } from '../lib/state.svelte';
  import logo from '../assets/logo.png';
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}">
      {#if t.kind === 'success'}<CircleCheck size={17} />{:else if t.kind === 'error'}<CircleAlert size={17} />{:else}<img class="logo" src={logo} alt="" width="18" height="18" />{/if}
      <span>{t.text}</span>
      {#if t.actions?.length}<span class="acts">{#each t.actions as a (a.label)}<button onclick={() => { a.run(); app.dismissToast(t.id); }}>{a.label}</button>{/each}</span>{/if}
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
  .toast:has(.acts) { pointer-events: auto; }
  .acts { display: flex; gap: 6px; margin-inline-start: 6px; flex: none; }
  .acts button { padding: 5px 10px; border-radius: 999px; font-size: 12px; font-weight: 600; background: var(--surface-2); border: 1px solid var(--border); color: var(--text); }
  .acts button:first-child { background: var(--accent-soft); border-color: color-mix(in srgb, var(--accent) 45%, var(--border)); }
  .logo { width: 18px; height: 18px; border-radius: 4px; flex: none; }
  .toast.success :global(svg) { color: var(--turquoise); }
  .toast.error :global(svg) { color: var(--danger); }
  .toast.info :global(svg) { color: var(--saffron); }
</style>
