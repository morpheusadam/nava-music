<script lang="ts">
  import { X } from '@lucide/svelte';
  import { sponsors, safeAccent } from '../../lib/sponsors.svelte';

  const slot = $derived(sponsors.pick('feed'));
  $effect(() => { if (slot) sponsors.seen(slot); });
</script>

{#if slot}
  <div class="card" style:--sa={safeAccent(slot.accent) || null} role="button" tabindex="0" onclick={() => sponsors.open(slot)} onkeydown={(e) => { if (e.key === 'Enter') sponsors.open(slot); }}>
    <div class="cover">
      {#if slot.image}<img src={slot.image} alt="" loading="lazy" decoding="async" />{:else}<span class="ph"></span>{/if}
      <span class="tag">Sponsored</span>
      <button class="x" aria-label="Hide this sponsor" title="Hide for 7 days" onclick={(e) => { e.stopPropagation(); sponsors.hide(slot); }}><X size={14} /></button>
    </div>
    <div class="title ellipsis">{slot.title}</div>
    <div class="sub ellipsis muted">{slot.subtitle}</div>
  </div>
{/if}

<style>
  .card { padding: 10px; border-radius: 14px; cursor: pointer; transition: background 0.2s var(--ease); min-width: 0; }
  .card:hover { background: rgba(255, 255, 255, 0.045); }
  .cover { position: relative; aspect-ratio: 1; margin-bottom: 10px; border-radius: 10px; overflow: hidden; background: var(--surface-2); box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35); outline: 1px solid var(--sa, transparent); outline-offset: -1px; }
  img, .ph { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ph { background: linear-gradient(135deg, var(--sa, var(--accent-soft)), var(--surface-2)); }
  .tag { position: absolute; left: 8px; top: 8px; padding: 2px 7px; border-radius: 6px; font-size: 10px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; background: rgba(0, 0, 0, 0.6); color: #fff; }
  .x { position: absolute; right: 6px; top: 6px; width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; background: rgba(0, 0, 0, 0.6); color: #fff; }
  .x:hover { background: rgba(0, 0, 0, 0.85); }
  .title { font-weight: 600; font-size: 14px; }
  .sub { font-size: 12.5px; margin-top: 3px; }
</style>
