<script lang="ts">
  import { onMount } from 'svelte';
  import { Play, Shuffle, Download, ListPlus, CircleAlert, RefreshCw, Pencil, Trash2, Copy } from '@lucide/svelte';
  import { api, errText, fmtTime, type Collection, type Item } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Art from '../components/Art.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Skeletons from '../components/Skeletons.svelte';
  import Crumbs from '../components/Crumbs.svelte';

  let { id, kind, preset = null }: { id: string; kind: 'album' | 'playlist' | 'liked' | 'local'; preset?: Collection | null } = $props();
  const pageKey = `col:${kind}:${id}`;
  // Remote albums/playlists come back from the page cache when navigating back (no refetch).
  let col = $state<Collection | null>(preset ?? (kind === 'album' || kind === 'playlist' ? app.getPage<Collection>(pageKey) ?? null : null));
  let error = $state('');

  const total = $derived(col?.tracks.reduce((a, t) => a + (t.duration ?? 0), 0) ?? 0);
  const cachedN = $derived(col?.tracks.filter((t) => t.cached).length ?? 0);

  async function load() {
    error = '';
    try {
      const c = kind === 'album' ? await api.album(id) : kind === 'liked' ? await api.likedSongs() : kind === 'local' ? await api.playlistGet(id) : await api.playlist(id);
      col = c;
      if (kind === 'album' || kind === 'playlist') app.setPage(pageKey, c);
    } catch (e) { if (!col) error = errText(e); api.log('warn', `${kind} ${id} load failed: ${errText(e)}`); }
  }
  onMount(() => { if (!col) load(); });
  // F5 / Ctrl+R: refetch, keeping the current list on screen until the new one arrives.
  let seenTick = app.refreshTick;
  $effect(() => { if (app.refreshTick !== seenTick) { seenTick = app.refreshTick; load(); } });

  $effect(() => {
    if (!app.cachedTick || !col) return;
    const ids = col.tracks.map((t) => t.videoId).filter(Boolean) as string[];
    api.cachedIds(ids).then((c) => { const s = new Set(c); if (col) col.tracks = col.tracks.map((t) => (t.kind === 'local' ? t : { ...t, cached: !!t.videoId && s.has(t.videoId) })); }).catch(() => {});
  });

  function shuffled(): Item[] { const a = [...(col?.tracks ?? [])]; for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; } return a; }

  async function rename() {
    const n = prompt('Playlist name', col?.title ?? '');
    if (!n?.trim()) return;
    try { await api.playlistRename(id, n.trim()); if (col) col.title = n.trim(); app.playlistsTick++; } catch (e) { app.toast(errText(e), 'error'); }
  }
  async function remove() {
    if (!confirm(`Delete the playlist "${col?.title}"? Your songs and files are not touched.`)) return;
    try { await api.playlistDelete(id); app.playlistsTick++; app.toast('Playlist deleted', 'success'); app.back(); } catch (e) { app.toast(errText(e), 'error'); }
  }
  async function removeAt(i: number) {
    try { await api.playlistRemove(id, i); if (col) col.tracks = col.tracks.filter((_, j) => j !== i); app.playlistsTick++; } catch (e) { app.toast(errText(e), 'error'); }
  }
  async function moveItem(from: number, to: number) {
    if (!col) return;
    const a = [...col.tracks]; const [it] = a.splice(from, 1); a.splice(to, 0, it); col.tracks = a;
    try { await api.playlistMove(id, from, to); } catch (e) { app.toast(errText(e), 'error'); load(); }
  }
  async function copyLocal() {
    if (!col) return;
    try {
      const p = await api.playlistCreate(col.title, col.playlistId ?? id, $state.snapshot(col.tracks) as Item[]);
      app.playlistsTick++;
      app.toast(`Saved "${p.name}" as a local playlist - you can add local files to it`, 'success');
      app.go({ name: 'localplaylist', id: p.id });
    } catch (e) { app.toast(errText(e), 'error'); }
  }

  async function downloadAll() {
    if (!col) return;
    try { const n = await api.download($state.snapshot(col.tracks) as Item[]); app.toast(`Queued ${n} downloads`, 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
  }
</script>

<div class="page">
  {#if error}
    <div class="empty"><div class="glyph"><CircleAlert size={24} /></div><h3>Could not open this {kind}</h3><p>{error}</p><button class="btn" onclick={load}><RefreshCw size={15} /> Retry</button></div>
  {:else if !col}
    <Skeletons kind="header" /><Skeletons kind="list" count={10} />
  {:else}
    {#if kind !== 'liked'}<Crumbs label={col.title} />{/if}
    <header class="hero">
      <Art src={col.thumbnail} size={220} radius={14} />
      <div class="info">
        <span class="kind">{kind === 'liked' ? 'Your library' : col.kind === 'smartPlaylist' ? 'Smart playlist - updates itself' : kind === 'local' ? 'Local playlist' : col.kind || kind}</span>
        <h1>{col.title}</h1>
        <p class="muted">{col.subtitle}</p>
        <p class="subtle small">{col.tracks.length} tracks{total ? ` • ${fmtTime(total)}` : ''}{cachedN ? ` • ${cachedN} cached` : ''}{col.secondSubtitle ? ` • ${col.secondSubtitle}` : ''}</p>
        <div class="actions">
          <button class="btn primary" onclick={() => player.playList(col!.tracks, 0)} disabled={!col.tracks.length}><Play size={16} fill="currentColor" /> Play</button>
          <button class="btn" onclick={() => player.playList(shuffled(), 0)} disabled={!col.tracks.length}><Shuffle size={16} /> Shuffle</button>
          <button class="btn" onclick={() => player.addToQueue(col!.tracks)} disabled={!col.tracks.length}><ListPlus size={16} /> Queue</button>
          {#if kind !== 'local'}<button class="btn" onclick={downloadAll} disabled={!col.tracks.length}><Download size={16} /> Download all</button>{/if}
          {#if kind === 'playlist' || kind === 'album'}<button class="btn" onclick={copyLocal} disabled={!col.tracks.length} title="Copy into a local playlist that can also hold your local files"><Copy size={16} /> Save as local playlist</button>{/if}
          {#if kind === 'local' && col.kind !== 'smartPlaylist'}
            <button class="btn" onclick={rename}><Pencil size={15} /> Rename</button>
            <button class="btn" onclick={remove}><Trash2 size={15} /> Delete</button>
          {/if}
        </div>
      </div>
    </header>
    {#if col.description}<p class="desc muted">{col.description}</p>{/if}
    {#if col.tracks.length}
      {#if kind === 'local'}
        {#if col.kind === 'smartPlaylist'}<TrackList tracks={col.tracks} />
      {:else}<TrackList tracks={col.tracks} ytPlaylist={!!col.playlistId} onremove={removeAt} onmove={moveItem} />{/if}
      {:else}
        <TrackList tracks={col.tracks} numbered={kind === 'album'} showArt={kind !== 'album'} showAlbum={kind !== 'album'} />
      {/if}
    {:else}
      <div class="empty"><h3>No tracks</h3><p>This {kind} is empty.</p></div>
    {/if}
  {/if}
</div>

<style>
  .hero { display: flex; gap: 28px; align-items: flex-end; margin-bottom: 24px; }
  .hero :global(.art) { box-shadow: 0 20px 50px rgba(0, 0, 0, 0.5); }
  .info { min-width: 0; }
  .kind { font-size: 12px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase; color: var(--accent); }
  h1 { font-size: 40px; letter-spacing: -0.03em; margin: 6px 0 8px; line-height: 1.1; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  p { margin: 0 0 4px; }
  .small { font-size: 13px; }
  .actions { display: flex; gap: 10px; margin-top: 16px; flex-wrap: wrap; }
  .desc { font-size: 13.5px; line-height: 1.6; max-width: 860px; margin: -6px 0 20px; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
</style>
