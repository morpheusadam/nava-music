<script lang="ts">
  import { Play } from '@lucide/svelte';
  import { type Item } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Art from './Art.svelte';

  let { item }: { item: Item } = $props();
  const round = $derived(item.kind === 'artist');

  function open() {
    if (item.videoId && (item.kind === 'song' || item.kind === 'video')) player.playRadio(item);
    else app.open(item);
  }
  async function quickPlay(e: MouseEvent) {
    e.stopPropagation();
    if (item.videoId) { player.playRadio(item); return; }
    app.open(item);
  }
</script>

<div class="card" role="button" tabindex="0" onclick={open} onkeydown={(e) => e.key === 'Enter' && open()}>
  <div class="cover">
    <Art src={item.thumbnail} size="100%" {round} radius={10} />
    {#if item.kind !== 'artist'}
      <button class="fab" aria-label="Play" title="Play" onclick={quickPlay}><Play size={20} fill="currentColor" /></button>
    {/if}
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
    display: grid; place-items: center; background: var(--accent); color: #fff;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45);
    opacity: 0; transform: translateY(6px); transition: opacity 0.2s var(--ease), transform 0.2s var(--ease);
  }
  .card:hover .fab, .fab:focus-visible { opacity: 1; transform: none; }
  .title { font-weight: 600; font-size: 14px; }
  .sub { font-size: 12.5px; margin-top: 3px; }
  .center { text-align: center; }
</style>
