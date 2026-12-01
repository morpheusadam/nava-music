<script lang="ts">
  import { ChevronLeft, ChevronRight } from '@lucide/svelte';
  import type { Section } from '../lib/api';
  import Card from './Card.svelte';
  import TrackList from './TrackList.svelte';

  let { section }: { section: Section } = $props();
  let row = $state<HTMLDivElement>();
  const songs = $derived(section.items.filter((i) => i.videoId && (i.kind === 'song' || i.kind === 'video' || i.kind === 'local')));
  const asList = $derived(section.layout === 'list' && songs.length === section.items.length);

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
</style>
