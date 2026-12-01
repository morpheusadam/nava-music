<script lang="ts">
  import { X } from '@lucide/svelte';
  import { sponsors, safeAccent } from '../../lib/sponsors.svelte';

  const slot = $derived(sponsors.pick('empty'));
  $effect(() => { if (slot) sponsors.seen(slot); });
</script>

{#if slot}
  <div class="sp" style:--sa={safeAccent(slot.accent) || null}>
    <button class="body" onclick={() => sponsors.open(slot)}>
      {#if slot.image}<img src={slot.image} alt="" loading="lazy" decoding="async" />{/if}
      <span class="txt"><span class="tag">Sponsored</span><b class="ellipsis">{slot.title}</b>{#if slot.subtitle}<span class="s">{slot.subtitle}</span>{/if}</span>
    </button>
    <button class="x" aria-label="Hide this sponsor" title="Hide for 7 days" onclick={() => sponsors.hide(slot)}><X size={13} /></button>
  </div>
{/if}

<style>
  .sp { position: relative; max-width: 360px; margin: 18px auto 0; border-radius: 12px; background: var(--surface); border: 1px solid var(--sa, var(--border)); }
  .body { display: flex; align-items: center; gap: 12px; width: 100%; padding: 10px 34px 10px 10px; text-align: start; }
  img { width: 52px; height: 52px; border-radius: 8px; object-fit: cover; flex: none; }
  .txt { display: grid; gap: 2px; min-width: 0; }
  .tag { font-size: 10px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--subtle); }
  b { font-size: 13px; color: var(--text); }
  .s { font-size: 12px; color: var(--muted); line-height: 1.35; }
  .x { position: absolute; right: 6px; top: 6px; display: grid; place-items: center; width: 20px; height: 20px; border-radius: 6px; color: var(--subtle); }
  .x:hover { color: var(--text); background: rgba(255, 255, 255, 0.06); }
</style>
