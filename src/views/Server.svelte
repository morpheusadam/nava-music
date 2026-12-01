<script lang="ts">
  import { onMount } from 'svelte';
  import { Server, Play, Shuffle, ListPlus, CircleAlert, RefreshCw, Search as SearchIcon, Settings as Gear } from '@lucide/svelte';
  import { api, errText, fmtTime, type Item, type ServerInfo, type ServerPage, type ServerSearch } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Card from '../components/Card.svelte';
  import Art from '../components/Art.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Skeletons from '../components/Skeletons.svelte';
  import Crumbs from '../components/Crumbs.svelte';

  let { id = '', tab = 'albums' }: { id?: string; tab?: string } = $props();

  const TABS = [
    { id: 'albums', label: 'Albums' },
    { id: 'artists', label: 'Artists' },
    { id: 'playlists', label: 'Playlists' },
    { id: 'search', label: 'Search' },
  ];
  const ALBUM_SORTS = [
    { id: 'newest', label: 'Recently added' },
    { id: 'recent', label: 'Recently played' },
    { id: 'frequent', label: 'Most played' },
    { id: 'random', label: 'Random' },
    { id: 'alphabeticalByName', label: 'A-Z' },
    { id: 'starred', label: 'Starred' },
  ];

  let servers = $state<ServerInfo[]>([]);
  let sid = $state('');
  let cur = $state(tab);
  let sort = $state('newest');
  let items = $state<Item[] | null>(null);
  let page = $state<ServerPage | null>(null);
  let found = $state<ServerSearch | null>(null);
  let q = $state('');
  let error = $state('');
  let loading = $state(false);

  const server = $derived(servers.find((s) => s.id === sid));
  const total = $derived(page?.collection.tracks.reduce((a, t) => a + (t.duration ?? 0), 0) ?? 0);

  async function loadList() {
    if (!sid) return;
    error = ''; loading = true; items = null;
    try {
      if (cur === 'albums') items = await api.serverAlbums(sid, sort, 0);
      else if (cur === 'artists') items = await api.serverArtists(sid);
      else if (cur === 'playlists') items = await api.serverPlaylists(sid);
      else items = [];
    } catch (e) { error = errText(e); }
    finally { loading = false; }
  }
  async function loadPage() {
    error = ''; loading = true;
    try { page = await api.serverOpen(id); } catch (e) { error = errText(e); }
    finally { loading = false; }
  }
  let qTimer: ReturnType<typeof setTimeout> | undefined;
  function search() {
    clearTimeout(qTimer);
    const text = q.trim();
    if (!text) { found = null; return; }
    qTimer = setTimeout(async () => {
      loading = true; error = '';
      try { found = await api.serverSearch(sid, text); } catch (e) { error = errText(e); }
      finally { loading = false; }
    }, 300);
  }

  onMount(async () => {
    if (id) { loadPage(); return; }
    try { servers = await api.serverList(); } catch { servers = []; }
    sid = servers[0]?.id ?? '';
    loadList();
  });
  let seenTick = app.refreshTick;
  $effect(() => { if (app.refreshTick !== seenTick) { seenTick = app.refreshTick; if (id) loadPage(); else loadList(); } });

  function pick(t: string) { cur = t; if (t !== 'search') loadList(); }
  function shuffled(a: Item[]): Item[] { const b = [...a]; for (let i = b.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [b[i], b[j]] = [b[j], b[i]]; } return b; }
</script>

<div class="page">
  {#if id}
    {#if error}
      <div class="empty"><div class="glyph"><CircleAlert size={24} /></div><h3>Could not open this page</h3><p>{error}</p><button class="btn" onclick={loadPage}><RefreshCw size={15} /> Retry</button></div>
    {:else if !page}
      <Skeletons kind="header" /><Skeletons kind="list" count={10} />
    {:else}
      {@const c = page.collection}
      <Crumbs label={c.title} />
      <header class="hero">
        <Art src={c.thumbnail} size={200} radius={c.kind === 'artist' ? 999 : 14} />
        <div class="info">
          <span class="kind"><Server size={13} /> Your server · {c.kind}</span>
          <h1>{c.title}</h1>
          {#if c.subtitle}<p class="muted">{c.subtitle}</p>{/if}
          <p class="subtle small">{c.tracks.length} tracks{total ? ` • ${fmtTime(total)}` : ''}</p>
          <div class="actions">
            <button class="btn primary" onclick={() => player.playList(c.tracks, 0, `server:${c.id}`)} disabled={!c.tracks.length}><Play size={16} fill="currentColor" /> Play</button>
            <button class="btn" onclick={() => player.playList(shuffled(c.tracks), 0)} disabled={!c.tracks.length}><Shuffle size={16} /> Shuffle</button>
            <button class="btn" onclick={() => player.addToQueue(c.tracks)} disabled={!c.tracks.length}><ListPlus size={16} /> Queue</button>
          </div>
        </div>
      </header>
      {#if c.description}<p class="desc muted">{c.description}</p>{/if}
      {#if c.tracks.length}
        {#if c.kind === 'artist'}<h2 class="h">Top songs</h2>{/if}
        <TrackList tracks={c.tracks} numbered={c.kind === 'album'} showArt={c.kind !== 'album'} showAlbum={c.kind !== 'album'} />
      {/if}
      {#if page.albums.length}
        <h2 class="h">Albums</h2>
        <div class="grid">{#each page.albums as a (a.browseId)}<Card item={a} />{/each}</div>
      {/if}
    {/if}
  {:else}
    <header class="head">
      <div class="title"><span class="badge"><Server size={20} /></span><div><h1>Server</h1><p class="muted small">{server ? `${server.name} · ${server.url}` : 'Your own music server (Navidrome, Subsonic)'}</p></div></div>
      {#if servers.length > 1}
        <select class="input sel" bind:value={sid} onchange={loadList} aria-label="Server">{#each servers as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
      {/if}
    </header>
    {#if !servers.length}
      <div class="empty">
        <div class="glyph"><Server size={24} /></div>
        <h3>No server yet</h3>
        <p>Add your Navidrome (or any Subsonic) server to play your own music here, mixed with YouTube Music.</p>
        <button class="btn primary" onclick={() => app.go({ name: 'settings', section: 'servers' })}><Gear size={15} /> Add a server</button>
      </div>
    {:else}
      <div class="tabs" role="tablist">
        {#each TABS as t (t.id)}<button role="tab" class="chip" class:on={cur === t.id} aria-selected={cur === t.id} onclick={() => pick(t.id)}>{t.label}</button>{/each}
        {#if cur === 'albums'}
          <select class="input sel sm" bind:value={sort} onchange={loadList} aria-label="Sort albums">{#each ALBUM_SORTS as s (s.id)}<option value={s.id}>{s.label}</option>{/each}</select>
        {/if}
      </div>
      {#if cur === 'search'}
        <label class="search"><SearchIcon size={16} /><input class="input" placeholder="Search your server" bind:value={q} oninput={search} /></label>
      {/if}
      {#if error}
        <div class="empty"><div class="glyph"><CircleAlert size={24} /></div><h3>Server not reachable</h3><p>{error}</p><button class="btn" onclick={loadList}><RefreshCw size={15} /> Retry</button></div>
      {:else if cur === 'search'}
        {#if found}
          {#if found.songs.length}<h2 class="h">Songs</h2><TrackList tracks={found.songs} />{/if}
          {#if found.albums.length}<h2 class="h">Albums</h2><div class="grid">{#each found.albums as a (a.browseId)}<Card item={a} />{/each}</div>{/if}
          {#if found.artists.length}<h2 class="h">Artists</h2><div class="grid">{#each found.artists as a (a.browseId)}<Card item={a} />{/each}</div>{/if}
          {#if !found.songs.length && !found.albums.length && !found.artists.length}<div class="empty"><h3>Nothing found</h3></div>{/if}
        {/if}
      {:else if loading || !items}
        <Skeletons kind="cards" />
      {:else if !items.length}
        <div class="empty"><h3>Nothing here</h3></div>
      {:else}
        <div class="grid">{#each items as a (a.browseId)}<Card item={a} />{/each}</div>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 18px; }
  .title { display: flex; align-items: center; gap: 14px; }
  .title h1 { margin: 0; font-size: 30px; letter-spacing: -0.02em; }
  .title p { margin: 2px 0 0; }
  .badge { width: 44px; height: 44px; border-radius: 12px; display: grid; place-items: center; background: var(--accent-soft); color: var(--accent); }
  .chip { padding: 7px 15px; border-radius: 999px; font-size: 13px; font-weight: 600; background: var(--surface-2); color: var(--muted); border: 1px solid var(--border); }
  .chip:hover { color: var(--text); }
  .chip.on { background: var(--accent); color: var(--on-accent, #06140f); border-color: transparent; }
  .tabs { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 18px; }
  .sel { height: 34px; width: auto; }
  .sel.sm { margin-inline-start: auto; }
  .search { display: flex; align-items: center; gap: 8px; margin-bottom: 18px; max-width: 520px; color: var(--subtle); }
  .search .input { flex: 1; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(168px, 1fr)); gap: 18px 14px; margin-bottom: 24px; }
  .h { font-size: 18px; margin: 22px 0 12px; }
  .hero { display: flex; gap: 28px; align-items: flex-end; margin-bottom: 22px; }
  .info { min-width: 0; }
  .kind { display: inline-flex; gap: 6px; align-items: center; font-size: 12px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase; color: var(--accent); }
  h1 { font-size: 38px; letter-spacing: -0.03em; margin: 6px 0 8px; line-height: 1.1; }
  .hero p { margin: 0 0 4px; }
  .small { font-size: 13px; }
  .actions { display: flex; gap: 10px; margin-top: 16px; flex-wrap: wrap; }
  .desc { font-size: 13.5px; line-height: 1.6; max-width: 860px; margin: -6px 0 20px; }
</style>
