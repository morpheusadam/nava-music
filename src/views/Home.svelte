<script lang="ts" module>
  // Last good feed for this session: navigating back shows it instantly (no refetch on a weak link).
  let lastFeed: { at: number; sections: import('../lib/api').Section[] } | null = null;
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { WifiOff, RefreshCw } from '@lucide/svelte';
  import { api, errText, type Section } from '../lib/api';
  import Shelf from '../components/Shelf.svelte';
  import Skeletons from '../components/Skeletons.svelte';

  let sections = $state<Section[] | null>(lastFeed?.sections ?? null);
  let error = $state('');

  const hour = new Date().getHours();
  const greet = hour < 5 ? 'Late night vibes' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening';

  async function load(force = false) {
    if (!force && lastFeed && lastFeed.sections.length && Date.now() - lastFeed.at < 15 * 60_000) { sections = lastFeed.sections; return; }
    error = ''; sections = null;
    try {
      const s = await api.home();
      sections = s;
      if (s.length) lastFeed = { at: Date.now(), sections: s };
    } catch (e) { error = errText(e); api.log('warn', `home load failed: ${error}`); }
  }
  onMount(() => load());
</script>

<div class="page">
  <h1 class="page-title">{greet}</h1>
  {#if error}
    <div class="empty">
      <div class="glyph"><WifiOff size={24} /></div>
      <h3>Could not load Home</h3><p>{error}</p>
      <button class="btn" onclick={() => load(true)}><RefreshCw size={15} /> Retry</button>
    </div>
  {:else if !sections}
    <div class="skeleton" style="height:22px;width:220px;border-radius:6px;margin:10px 0 16px"></div>
    <Skeletons kind="cards" count={7} />
    <div class="skeleton" style="height:22px;width:180px;border-radius:6px;margin:30px 0 16px"></div>
    <Skeletons kind="cards" count={7} />
  {:else if !sections.length}
    <div class="empty"><h3>Nothing here yet</h3><p>YouTube Music returned an empty home feed through this proxy.</p><button class="btn" onclick={() => load(true)}><RefreshCw size={15} /> Retry</button></div>
  {:else}
    {#each sections as s, i (i)}<Shelf section={s} />{/each}
  {/if}
</div>
