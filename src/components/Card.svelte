<script lang="ts">
  import { Play, Pause, LoaderCircle } from '@lucide/svelte';
  import { type Item } from '../lib/api';
  import { app, player, collectionKey, hoverResolve } from '../lib/state.svelte';
  import Art from './Art.svelte';

  let { item }: { item: Item } = $props();
  const round = $derived(item.kind === 'artist');

  function open() {
    if (item.videoId && (item.kind === 'song' || item.kind === 'video')) player.playRadio(item);
    else app.open(item);
  }
  const key = $derived(collectionKey(item));
  // This card's song / collection is what is playing now.
  const active = $derived(key ? player.source === key && !!player.current : !!item.videoId && player.current?.videoId === item.videoId);
  const busy = $derived(!!key && player.sourceLoading === key);
  const off = $derived(!!item.videoId && !!player.unavailable[item.videoId]);
  function quickPlay(e: Event) {
    e.stopPropagation();
    e.preventDefault();
    if (active) { player.toggle(); return; }
    if (key) { player.playCollection(item); return; }
    if (item.videoId) player.playRadio(item);
  }
</script>

<div class="card" class:off title={off ? player.unavailable[item.videoId!] : undefined} role="button" tabindex="0" onclick={open} onpointerenter={() => hoverResolve(item.videoId ? item : null)} onpointerleave={() => hoverResolve(null)}
  onkeydown={(e) => { if (e.key === 'Enter') open(); else if (item.videoId && (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10'))) app.openMenu(e as unknown as MouseEvent, item); }}
  oncontextmenu={(e) => { if (item.videoId) app.openMenu(e, item); }}
  draggable={!!item.videoId} ondragstart={() => (app.dragItem = item.videoId ? item : null)} ondragend={() => (app.dragItem = null)}>
  <div class="cover">
    <Art src={item.thumbnail} size="100%" {round} radius={10} />
    <button class="fab" class:show={active || busy} aria-label={active && player.playing ? 'Pause' : 'Play'} title={active && player.playing ? 'Pause' : 'Play'}
      onclick={quickPlay} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') quickPlay(e); }}>
      {#if busy}<LoaderCircle size={20} class="spin" />
      {:else if active && player.playing}<span class="eq" aria-hidden="true"><i></i><i></i><i></i></span><span class="pz"><Pause size={19} fill="currentColor" /></span>
      {:else}<Play size={20} fill="currentColor" />{/if}
    </button>
  </div>
  <div class="title ellipsis" class:center={round}>{item.title}</div>
  <div class="sub ellipsis muted" class:center={round}>{item.subtitle}</div>
</div>

<style>
  .card { padding: 10px; border-radius: 14px; cursor: pointer; transition: background 0.2s var(--ease); min-width: 0; }
  .card:hover { background: rgba(255, 255, 255, 0.045); }
  .cover { position: relative; aspect-ratio: 1; margin-bottom: 10px; }
  .cover :global(.art) { aspect-ratio: 1; height: auto !important; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35); }
  .fab {
    position: absolute; right: 8px; bottom: 8px; width: 42px; height: 42px; border-radius: 50%;
    display: grid; place-items: center; background: var(--accent); color: var(--on-accent);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45);
    opacity: 0; transform: translateY(6px); transition: opacity 0.2s var(--ease), transform 0.2s var(--ease);
  }
  .card:hover .fab, .card:focus-within .fab, .fab:focus-visible, .fab.show { opacity: 1; transform: none; }
  .fab :global(.spin) { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .eq { display: flex; gap: 3px; align-items: flex-end; height: 16px; }
  .eq i { width: 3px; background: currentColor; border-radius: 1px; animation: eq 0.9s ease-in-out infinite; }
  .eq i:nth-child(2) { animation-delay: -0.3s; } .eq i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq { 0%, 100% { height: 4px; } 50% { height: 16px; } }
  .pz { display: none; }
  .fab:hover .eq { display: none; } .fab:hover .pz { display: grid; }
  .card.off { opacity: 0.45; }
  .title { font-weight: 600; font-size: 14px; }
  .sub { font-size: 12.5px; margin-top: 3px; }
  .center { text-align: center; }
</style>
