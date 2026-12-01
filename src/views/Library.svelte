<script lang="ts">
  import { onMount } from 'svelte';
  import { HardDriveDownload, Heart, FileAudio, RefreshCw, FolderOpen, ListMusic, Plus, Search as SearchIcon } from '@lucide/svelte';
  import { api, errText, type Item, type PlaylistInfo } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Skeletons from '../components/Skeletons.svelte';
  import Art from '../components/Art.svelte';

  type Tab = 'cached' | 'liked' | 'local' | 'playlists';
  let tab = $state<Tab>('cached');
  let tracks = $state<Item[] | null>(null);
  let lists = $state<PlaylistInfo[] | null>(null);
  let error = $state('');
  let q = $state('');
  let newName = $state('');
  let scanning = $state(false);
  let qTimer: ReturnType<typeof setTimeout> | undefined;

  async function load() {
    error = '';
    try {
      if (tab === 'playlists') { lists = null; lists = await api.playlists(); return; }
      tracks = null;
      tracks = tab === 'cached' ? await api.cachedTracks() : tab === 'liked' ? (await api.likedSongs()).tracks : await api.localTracks(q);
    } catch (e) { error = errText(e); api.log('warn', `library ${tab} load failed: ${error}`); }
  }
  onMount(load);
  function setTab(t: Tab) { if (tab !== t) { tab = t; load(); } }
  function onQuery() { clearTimeout(qTimer); qTimer = setTimeout(load, 200); }

  $effect(() => { if (app.playlistsTick && tab === 'playlists') api.playlists().then((l) => (lists = l)).catch(() => {}); });

  async function allMp3() {
    if (!tracks?.length) return;
    try { const n = await api.download($state.snapshot(tracks) as Item[], 'mp3'); app.toast(`Saving ${n} cached tracks as MP3 (no data used)`, 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
  }
  async function syncLiked() {
    try { const n = await api.syncLikedMp3(); app.toast(`Checking ${n} liked songs - new ones are saved to Music\\Nava\\Liked`, 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
  }
  async function rescan() {
    scanning = true;
    try { const r = await api.localScan(); app.toast(`Found ${r.total} local files (${r.added} new or changed, ${r.removed} removed)`, 'success'); load(); }
    catch (e) { app.toast(errText(e), 'error'); }
    finally { scanning = false; }
  }
  async function createList() {
    if (!newName.trim()) return;
    try { const p = await api.playlistCreate(newName.trim()); newName = ''; app.go({ name: 'localplaylist', id: p.id }); }
    catch (e) { app.toast(errText(e), 'error'); }
  }
</script>

<div class="page">
  <h1 class="page-title">Library</h1>
  <div class="tabs">
    <button class="chip" class:on={tab === 'cached'} onclick={() => setTab('cached')}><HardDriveDownload size={14} /> Cached</button>
    <button class="chip" class:on={tab === 'liked'} onclick={() => setTab('liked')}><Heart size={14} /> Liked songs</button>
    <button class="chip" class:on={tab === 'local'} onclick={() => setTab('local')}><FolderOpen size={14} /> Local files</button>
    <button class="chip" class:on={tab === 'playlists'} onclick={() => setTab('playlists')}><ListMusic size={14} /> Playlists</button>
  </div>

  {#if tab === 'local'}
    <div class="bar">
      <label class="search"><SearchIcon size={15} /><input placeholder="Search your local files" bind:value={q} oninput={onQuery} /></label>
      <button class="btn" onclick={rescan} disabled={scanning}><RefreshCw size={15} /> {scanning ? 'Scanning...' : 'Rescan'}</button>
      <button class="btn" onclick={() => app.go({ name: 'settings' })}>Folders</button>
    </div>
  {/if}

  {#if error}<div class="empty"><h3>Could not load this list</h3><p>{error}</p><button class="btn" onclick={load}><RefreshCw size={15} /> Retry</button></div>
  {:else if tab === 'playlists'}
    <form class="bar" onsubmit={(e) => { e.preventDefault(); createList(); }}>
      <input class="input" placeholder="New playlist name" bind:value={newName} />
      <button class="btn primary" type="submit" disabled={!newName.trim()}><Plus size={15} /> New playlist</button>
    </form>
    {#if !lists}<Skeletons kind="list" count={4} />
    {:else if !lists.length}
      <div class="empty"><div class="glyph"><ListMusic size={24} /></div><h3>No playlists yet</h3><p>Create one, then use "Add to playlist" on any song or local file. Playlists can mix YouTube songs and your own files.</p></div>
    {:else}
      <div class="pls">
        {#each lists as p (p.id)}
          <button class="pl" onclick={() => app.go({ name: 'localplaylist', id: p.id })}>
            <Art src={p.thumbnail} size={56} radius={8} />
            <span class="meta"><span class="ellipsis name">{p.name}</span><span class="subtle small">{p.count} tracks{p.ytId ? ' - copied from YouTube' : ''}</span></span>
          </button>
        {/each}
      </div>
    {/if}
  {:else if !tracks}<Skeletons kind="list" count={8} />
  {:else if !tracks.length}
    {#if tab === 'cached'}
      <div class="empty"><div class="glyph"><HardDriveDownload size={24} /></div><h3>No cached tracks yet</h3><p>Everything you play is saved here automatically.</p></div>
    {:else if tab === 'liked'}
      <div class="empty"><div class="glyph"><Heart size={24} /></div><h3>No liked songs yet</h3><p>Tap the heart on any song. Likes are kept on this PC{app.auth.signedIn ? ' and synced to YouTube Music' : ''}.</p></div>
    {:else}
      <div class="empty"><div class="glyph"><FolderOpen size={24} /></div><h3>{q ? 'No matching local files' : 'No local files found'}</h3><p>Nava scans {app.settings?.localFolders?.join(', ') || 'your Music folder'} for mp3, m4a, opus, ogg, flac and wav. Add folders in Settings, then Rescan.</p></div>
    {/if}
  {:else}
    <div class="bar">
      <button class="btn primary" onclick={() => player.playList(tracks!, 0)}>Play all</button>
      {#if tab === 'cached'}<button class="btn" onclick={allMp3}><FileAudio size={15} /> Save all as MP3</button>
      {:else if tab === 'liked'}<button class="btn" onclick={syncLiked}><RefreshCw size={15} /> Sync liked songs to MP3</button>
      {:else}<button class="btn" onclick={() => (app.pickFor = $state.snapshot(tracks) as Item[])}><ListMusic size={15} /> Add all to playlist</button>{/if}
      <span class="subtle small">{tracks.length} tracks</span>
    </div>
    <TrackList tracks={tracks} />
  {/if}
</div>

<style>
  .tabs { display: flex; gap: 8px; margin: 4px 0 18px; flex-wrap: wrap; }
  .chip { display: inline-flex; align-items: center; gap: 6px; padding: 7px 15px; border-radius: 999px; font-size: 13px; font-weight: 600; background: var(--surface-2); color: var(--muted); border: 1px solid var(--border); }
  .chip:hover { color: var(--text); }
  .chip.on { background: var(--text); color: var(--bg); }
  .bar { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 14px; }
  .small { font-size: 13px; }
  .search { display: flex; align-items: center; gap: 8px; flex: 1; min-width: 220px; max-width: 420px; padding: 0 12px; height: 38px; border-radius: 10px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); }
  .search input { flex: 1; background: none; border: 0; outline: 0; color: var(--text); font: inherit; }
  .pls { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 8px; }
  .pl { display: flex; align-items: center; gap: 14px; padding: 10px; border-radius: 12px; text-align: left; background: rgba(255, 255, 255, 0.03); }
  .pl:hover { background: rgba(255, 255, 255, 0.07); }
  .meta { display: grid; min-width: 0; gap: 2px; }
  .name { font-weight: 600; }
</style>
