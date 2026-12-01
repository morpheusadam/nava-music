<script lang="ts">
  import { ChevronLeft, ChevronRight } from '@lucide/svelte';
  import { artistsText, type Section, type Item } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Card from './Card.svelte';
  import Art from './Art.svelte';
  import TrackList from './TrackList.svelte';

  let { section }: { section: Section } = $props();
  let row = $state<HTMLDivElement>();
  const songs = $derived(section.items.filter((i) => i.videoId && (i.kind === 'song' || i.kind === 'video' || i.kind === 'local')));
  const asList = $derived(section.layout === 'list' && songs.length === section.items.length);
  // "Quick picks": song rows laid out as a 4-row grid that scrolls sideways.
  const asGrid = $derived(section.layout === 'grid' && songs.length > 0);
  function playRow(t: Item, i: number) {
    if (player.current?.videoId === t.videoId) { player.toggle(); return; }
    player.playList(songs, i, `shelf:${section.title}`);
  }

  function scroll(dir: number) { row?.scrollBy({ left: dir * row.clientWidth * 0.85, behavior: 'smooth' }); }
</script>

<section class="shelf">
  <div class="head">
    <h2 class="section-title">{section.title}</h2>
    {#if !asList}
      <div class="nav">
        <button class="icon-btn sm" aria-label="Scroll left" onclick={() => scroll(-1)}><ChevronLeft size={18} /></button>
        <button class="icon-btn sm" aria-label="Scroll right" onclick={() => scroll(1)}><ChevronRight size={18} /></button>
      </div>
    {/if}
  </div>
  {#if asList}
    <TrackList tracks={section.items} />
  {:else if asGrid}
    <div class="row qp" bind:this={row}>
      {#each songs as t, i (i)}
        <button class="qrow" class:cur={player.current?.videoId === t.videoId} class:off={!!player.unavailable[t.videoId!]}
          onclick={() => playRow(t, i)} oncontextmenu={(e) => app.openMenu(e, t)} title={t.title}>
          <Art src={t.thumbnail} size={48} radius={6} />
          <span class="qt"><span class="ellipsis qtitle">{t.title}</span><span class="ellipsis muted qsub">{artistsText(t)}</span></span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="row" bind:this={row}>
      {#each section.items as it, i (i)}<div class="cell"><Card item={it} /></div>{/each}
    </div>
  {/if}
</section>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  .nav { display: flex; gap: 4px; margin-top: 16px; }
  .row { display: grid; grid-auto-flow: column; grid-auto-columns: 184px; gap: 4px; overflow-x: auto; scroll-snap-type: x proximity; padding-bottom: 6px; margin: 0 -10px; scrollbar-width: none; }
  .row::-webkit-scrollbar { display: none; }
  .cell { scroll-snap-align: start; min-width: 0; }
  .qp { grid-auto-columns: minmax(280px, 340px); grid-template-rows: repeat(4, auto); gap: 2px 10px; margin: 0; }
  .qrow { display: flex; align-items: center; gap: 12px; padding: 6px 8px; border-radius: 10px; text-align: start; min-width: 0; scroll-snap-align: start; }
  .qrow:hover { background: rgba(255, 255, 255, 0.05); }
  .qrow.cur .qtitle { color: var(--accent); }
  .qrow.off { opacity: 0.42; }
  .qt { display: flex; flex-direction: column; min-width: 0; }
  .qtitle { font-weight: 600; font-size: 14px; }
  .qsub { font-size: 12.5px; margin-top: 2px; }
</style>
