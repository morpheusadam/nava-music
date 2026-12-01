<script lang="ts">
  import { onMount } from 'svelte';
  import { Play, Radio, CircleAlert } from '@lucide/svelte';
  import { api, errText, img, type ArtistPage } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Crumbs from '../components/Crumbs.svelte';
  import Shelf from '../components/Shelf.svelte';
  import Skeletons from '../components/Skeletons.svelte';

  let { id }: { id: string } = $props();
  const pageKey = `artist:${id}`;
  let a = $state<ArtistPage | null>(app.getPage<ArtistPage>(pageKey) ?? null);
  let error = $state('');
  const top = $derived(a?.sections.find((s) => s.items.some((i) => i.videoId))?.items.filter((i) => i.videoId) ?? []);

  async function load() { try { const r = await api.artist(id); a = r; app.setPage(pageKey, r); } catch (e) { if (!a) error = errText(e); } }
  onMount(() => { if (!a) load(); });
  let seenTick = app.refreshTick;
  $effect(() => { if (app.refreshTick !== seenTick) { seenTick = app.refreshTick; load(); } });
</script>

{#if error}
  <div class="page"><div class="empty"><div class="glyph"><CircleAlert size={24} /></div><h3>Could not open artist</h3><p>{error}</p></div></div>
{:else if !a}
  <div class="page"><Skeletons kind="header" /><Skeletons kind="list" count={8} /></div>
{:else}
  <div class="hero" style:background-image={a.thumbnail ? `url('${img(a.thumbnail)}')` : 'none'}>
    <div class="shade"></div>
    <div class="inner">
      <Crumbs label={a.name} />
      <span class="kind">Artist</span>
      <h1>{a.name}</h1>
      <div class="actions">
        <button class="btn primary" onclick={() => player.playList(top, 0, `artist:${id}`)} disabled={!top.length}><Play size={16} fill="currentColor" /> Play top songs</button>
        <button class="btn" onclick={() => top[0] && player.playRadio(top[0])} disabled={!top.length}><Radio size={16} /> Radio</button>
      </div>
    </div>
  </div>
  <div class="page">
    {#if a.description}<p class="desc muted">{a.description}</p>{/if}
    {#each a.sections as s, i (i)}<Shelf section={s} />{/each}
  </div>
{/if}

<style>
  .hero { position: relative; height: 340px; background-size: cover; background-position: center 25%; display: flex; align-items: flex-end; }
  .shade { position: absolute; inset: 0; background: linear-gradient(180deg, rgba(14, 15, 18, 0.1), rgba(14, 15, 18, 0.95)); }
  .inner { position: relative; padding: 0 32px 24px; width: 100%; max-width: 1500px; margin: 0 auto; }
  .kind { font-size: 12px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase; color: var(--accent); }
  h1 { font-size: 56px; margin: 4px 0 14px; letter-spacing: -0.03em; line-height: 1; }
  .actions { display: flex; gap: 10px; }
  .desc { font-size: 13.5px; line-height: 1.6; max-width: 860px; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
</style>
