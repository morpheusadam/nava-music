<script lang="ts">
  import { X } from '@lucide/svelte';
  import { sponsors, safeAccent } from '../../lib/sponsors.svelte';

  let { collapsed = false }: { collapsed?: boolean } = $props();
  const slot = $derived(collapsed ? null : sponsors.pick('sidebar'));
  $effect(() => { if (slot) sponsors.seen(slot); });
</script>

{#if slot}
  <div class="sp" style:--sa={safeAccent(slot.accent) || null}>
    <div class="top"><span class="tag">Sponsored</span><button class="x" aria-label="Hide this sponsor" title="Hide for 7 days" onclick={() => sponsors.hide(slot)}><X size={13} /></button></div>
    <button class="body" onclick={() => sponsors.open(slot)}>
      {#if slot.image}<img src={slot.image} alt="" loading="lazy" decoding="async" />{/if}
      <span class="t ellipsis">{slot.title}</span>
      {#if slot.subtitle}<span class="s">{slot.subtitle}</span>{/if}
    </button>
  </div>
{/if}

<style>
  .sp { margin: 6px 12px 8px; padding: 8px 10px 10px; border-radius: 12px; background: var(--surface); border: 1px solid var(--sa, var(--border)); }
  .top { display: flex; align-items: center; justify-content: space-between; margin-bottom: 6px; }
  .tag { font-size: 10px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--subtle); }
  .x { display: grid; place-items: center; width: 20px; height: 20px; border-radius: 6px; color: var(--subtle); }
  .x:hover { color: var(--text); background: rgba(255, 255, 255, 0.06); }
  .body { display: grid; gap: 4px; width: 100%; text-align: start; }
  img { width: 100%; max-height: 80px; object-fit: cover; border-radius: 8px; }
  .t { font-weight: 600; font-size: 13px; color: var(--text); }
  .s { font-size: 12px; color: var(--muted); line-height: 1.35; }
</style>
