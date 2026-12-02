<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { Star, Heart, History, FolderOpen, HardDriveDownload, RefreshCw, ListMusic, Search as SearchIcon, ArchiveRestore, RotateCcw, Play, FileAudio, ThumbsDown, Shuffle } from '@lucide/svelte';
  import { api, errText, GENRES, type Item, type HistoryEntry, type RemovedEntry } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Skeletons from '../components/Skeletons.svelte';

  type Kind = 'favorites' | 'liked' | 'history' | 'local' | 'downloaded' | 'removed' | 'blocked';
  let { kind }: { kind: Kind } = $props();

  const INFO = {
    favorites: { title: 'Favorites', icon: Star, sub: 'Your starred songs. Kept only in Nava, separate from YouTube likes.', empty: 'No favorites yet', hint: 'Tap the star in the player bar, or right-click any song and choose "Add to Favorites".' },
    liked: { title: 'Liked', icon: Heart, sub: 'Songs you liked. Synced with YouTube Music when signed in; new likes are saved as MP3.', empty: 'No liked songs yet', hint: 'Tap the heart on any song.' },
    history: { title: 'Last listened', icon: History, sub: 'Songs you played to the end, newest first. Skipped songs are not shown.', empty: 'Nothing here yet', hint: 'Songs appear here after you listen to them to the end (or at least 90%).' },
    local: { title: 'Local files', icon: FolderOpen, sub: 'Music files on this PC.', empty: 'No local files found', hint: '' },
    downloaded: { title: 'Downloaded', icon: HardDriveDownload, sub: 'Songs saved to your download folder.', empty: 'No downloads yet', hint: 'Right-click any song and choose Download, or Export MP3 from cache.' },
    blocked: { title: 'Disliked songs', icon: ThumbsDown, sub: 'Songs you disliked. They never play, are hidden from every list and are never downloaded. Remove the dislike to allow one again.', empty: 'No disliked songs', hint: 'Tap the thumbs-down in the player bar, or right-click a song and choose "Dislike".' },
    removed: { title: 'Removed by cleanup', icon: ArchiveRestore, sub: 'Songs Smart cleanup removed. Restore puts them back where they were (likes and playlists). Kept for 60 days.', empty: 'Nothing removed', hint: 'Smart cleanup has not removed any songs.' },
  } as const;
  const info = $derived(INFO[kind]);
  const Icon = $derived(INFO[kind].icon);

  let tracks = $state<Item[] | null>(null);
  let hist = $state<HistoryEntry[]>([]);
  let removed = $state<RemovedEntry[]>([]);
  let error = $state('');
  let q = $state('');
  let scanning = $state(false);
  let qTimer: ReturnType<typeof setTimeout> | undefined;

  async function load() {
    error = '';
    try {
      if (kind === 'favorites') tracks = (await api.favorites()).tracks;
      else if (kind === 'liked') tracks = (await api.likedSongs()).tracks;
      else if (kind === 'local') tracks = await api.localTracks(q);
      else if (kind === 'downloaded') tracks = await api.downloadedTracks();
      else if (kind === 'blocked') tracks = await api.blockedList();
      else if (kind === 'history') { hist = await api.lastListened(); tracks = hist.map((h) => h.item); }
      else { removed = await api.cleanupRemoved(); tracks = removed.map((r) => r.item); app.removedCount = removed.length; }
    } catch (e) { error = errText(e); api.log('warn', `${kind} load failed: ${error}`); }
  }
  // ---- Favourites grouped by style
  let genres = $state<Record<string, string>>({});
  let style = $state<string>('all');
  async function loadGenres() { if (kind === 'favorites') { try { genres = await api.favoriteGenres(); } catch { /* keep */ } } }
  let unlisten: (() => void) | undefined;
  onMount(() => {
    load(); loadGenres();
    if (kind === 'favorites') listen('genres-updated', () => loadGenres()).then((u) => (unlisten = u)).catch(() => {});
  });
  onDestroy(() => unlisten?.());
  const gOf = (t: Item) => genres[t.videoId ?? ''] ?? '';
  const pending = $derived(kind === 'favorites' && tracks ? tracks.filter((t) => !gOf(t)).length : 0);
  const groups = $derived.by(() => {
    if (kind !== 'favorites' || !tracks) return [];
    const out = GENRES.map((g) => ({ ...g, tracks: tracks!.filter((t) => gOf(t) === g.id) })).filter((g) => g.tracks.length);
    const unk = tracks.filter((t) => !gOf(t));
    if (unk.length) out.push({ id: 'pending', label: 'Sorting...', tracks: unk });
    return out;
  });
  const shown = $derived(kind === 'favorites' && style !== 'all' ? groups.find((g) => g.id === style)?.tracks ?? [] : tracks ?? []);
  function playStyle(list: Item[], shuffle = false) {
    const l = shuffle ? [...list].sort(() => Math.random() - 0.5) : list;
    player.playList(l, 0);
  }
  // Favorites / dislikes change from anywhere (star button, menu) -> refresh.
  $effect(() => { if (app.playlistsTick && (kind === 'favorites' || kind === 'blocked')) { load(); loadGenres(); } });
  async function unblock(i: number) { const t = tracks?.[i]; if (t) await player.toggleBlock(t); }

  function onQuery() { clearTimeout(qTimer); qTimer = setTimeout(load, 200); }
  async function rescan() {
    scanning = true;
    try { const r = await api.localScan(); app.toast(`Found ${r.total} local files (${r.added} new or changed, ${r.removed} removed)`, 'success'); load(); }
    catch (e) { app.toast(errText(e), 'error'); }
    finally { scanning = false; }
  }
  async function syncLiked() {
    try { const n = await api.syncLikedMp3(); app.toast(`Checking ${n} liked songs - new ones are saved to Music\\Nava\\Liked`, 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
  }
  async function allMp3() {
    const c = (tracks ?? []).filter((t) => t.cached && t.kind !== 'local');
    if (!c.length) { app.toast('None of these songs are cached yet', 'info'); return; }
    try { const n = await api.download($state.snapshot(c) as Item[], 'mp3'); app.toast(`Saving ${n} cached songs as MP3 (no data used)`, 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
  }
  async function restore(i: number) {
    const r = removed[i];
    try { await api.cleanupRestore(r.id); app.toast(`Restored "${r.item.title}"`, 'success'); app.playlistsTick++; load(); }
    catch (e) { app.toast(errText(e), 'error'); }
  }

  const when = (ms: number) => {
    const d = new Date(ms), now = new Date();
    const same = d.toDateString() === now.toDateString();
    const y = new Date(now); y.setDate(now.getDate() - 1);
    const t = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    if (same) return `Today ${t}`;
    if (d.toDateString() === y.toDateString()) return `Yesterday ${t}`;
    return `${d.toLocaleDateString([], { day: 'numeric', month: 'short', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' })} ${t}`;
  };
  const histMeta = (_t: Item, i: number) => { const h = hist[i]; return h ? `${when(h.last)}${h.count > 1 ? `  ·  ${h.count}×` : ''}` : ''; };
  const remMeta = (_t: Item, i: number) => { const r = removed[i]; return r ? `${r.reason}  ·  ${when(r.at)}` : ''; };
</script>

<div class="page">
  <header class="head">
    <div class="glyph"><Icon size={26} /></div>
    <div>
      <h1 class="page-title">{info.title}</h1>
      <p class="muted sub">{info.sub}</p>
    </div>
  </header>

  {#if kind === 'local'}
    <div class="bar">
      <label class="search"><SearchIcon size={15} /><input placeholder="Search your local files" bind:value={q} oninput={onQuery} /></label>
      <button class="btn" onclick={rescan} disabled={scanning}><RefreshCw size={15} /> {scanning ? 'Scanning...' : 'Rescan'}</button>
      <button class="btn" onclick={() => app.go({ name: 'settings' })}>Folders</button>
    </div>
  {/if}

  {#if error}<div class="empty"><h3>Could not load this list</h3><p>{error}</p><button class="btn" onclick={load}><RefreshCw size={15} /> Retry</button></div>
  {:else if !tracks}<Skeletons kind="list" count={8} />
  {:else if !tracks.length}
    <div class="empty"><div class="glyph"><Icon size={24} /></div><h3>{kind === 'local' && q ? 'No matching local files' : info.empty}</h3>
      <p>{kind === 'local' ? `Nava scans ${app.settings?.localFolders?.join(', ') || 'your Music folder'} and your download folder for mp3, m4a, opus, ogg, flac and wav. Add folders in Settings, then Rescan.` : info.hint}</p></div>
  {:else}
    <div class="bar">
      {#if kind !== 'removed' && kind !== 'blocked'}<button class="btn primary" onclick={() => player.playList(shown, 0)}><Play size={15} fill="currentColor" /> Play {kind === 'favorites' && style !== 'all' ? 'this style' : 'all'}</button>{/if}
      {#if kind === 'liked'}<button class="btn" onclick={syncLiked}><RefreshCw size={15} /> Sync liked songs to MP3</button>{/if}
      {#if kind === 'favorites' || kind === 'history'}<button class="btn" onclick={allMp3}><FileAudio size={15} /> Save cached as MP3</button>{/if}
      {#if kind !== 'removed' && kind !== 'blocked'}<button class="btn" onclick={() => (app.pickFor = $state.snapshot(tracks) as Item[])}><ListMusic size={15} /> Add all to playlist</button>{/if}
      <span class="subtle small">{tracks.length} songs{pending ? `  ·  sorting ${pending} by style...` : ''}</span>
    </div>
    {#if kind === 'favorites' && groups.length}
      <nav class="styles" aria-label="Styles">
        <button class="chip" class:on={style === 'all'} onclick={() => (style = 'all')}>All styles <span class="n">{tracks.length}</span></button>
        {#each groups as g (g.id)}<button class="chip" class:on={style === g.id} onclick={() => (style = g.id)}>{g.label} <span class="n">{g.tracks.length}</span></button>{/each}
      </nav>
    {/if}
    {#if kind === 'removed'}
      <TrackList {tracks} contextQueue={false} meta={remMeta} onremove={restore} removeLabel="Restore" />
      <p class="subtle small note"><RotateCcw size={13} /> Use the restore button (or right-click → Restore) to bring a song back.</p>
    {:else if kind === 'history'}
      <TrackList {tracks} meta={histMeta} />
    {:else if kind === 'blocked'}
      <TrackList {tracks} contextQueue={false} onremove={unblock} removeLabel="Remove dislike" />
    {:else if kind === 'favorites' && style === 'all'}
      {#each groups as g (g.id)}
        <section class="group">
          <div class="ghead">
            <h2>{g.label}</h2><span class="subtle small">{g.tracks.length}</span>
            <button class="icon-btn sm" title="Play {g.label}" aria-label="Play {g.label}" onclick={() => playStyle(g.tracks)}><Play size={15} fill="currentColor" /></button>
            <button class="icon-btn sm" title="Shuffle {g.label}" aria-label="Shuffle {g.label}" onclick={() => playStyle(g.tracks, true)}><Shuffle size={15} /></button>
          </div>
          <TrackList tracks={g.tracks} onremove={(i) => player.toggleFavorite(g.tracks[i])} removeLabel="Remove from Favorites" />
        </section>
      {/each}
    {:else if kind === 'favorites'}
      <TrackList tracks={shown} onremove={(i) => player.toggleFavorite(shown[i])} removeLabel="Remove from Favorites" />
    {:else}
      <TrackList {tracks} />
    {/if}
  {/if}
</div>

<style>
  .head { display: flex; align-items: center; gap: 18px; margin-bottom: 18px; }
  .head .glyph { width: 64px; height: 64px; border-radius: 16px; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); flex: none; }
  .head .page-title { margin: 0; }
  .sub { margin: 4px 0 0; font-size: 13.5px; max-width: 640px; }
  .bar { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 14px; }
  .small { font-size: 13px; }
  .styles { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 16px; }
  .styles .n { opacity: 0.6; font-size: 11.5px; margin-inline-start: 4px; }
  .group { margin-bottom: 22px; }
  .ghead { display: flex; align-items: center; gap: 8px; margin: 6px 0 8px; }
  .ghead h2 { margin: 0; font-size: 17px; font-weight: 650; }
  .note { display: flex; align-items: center; gap: 6px; margin-top: 14px; }
  .search { display: flex; align-items: center; gap: 8px; flex: 1; min-width: 220px; max-width: 420px; padding: 0 12px; height: 38px; border-radius: 10px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); }
  .search input { flex: 1; background: none; border: 0; outline: 0; color: var(--text); font: inherit; }
</style>
