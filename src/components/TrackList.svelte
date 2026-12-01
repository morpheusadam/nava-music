<script lang="ts">
  import { Play, Pause, Download, ListPlus, HardDriveDownload, Radio, Heart, FileAudio, ListMusic, X, GripVertical, Ellipsis } from '@lucide/svelte';
  import { api, fmtTime, errText, type Item } from '../lib/api';
  import { app, player, hoverResolve, listResolve } from '../lib/state.svelte';
  import Art from './Art.svelte';

  let { tracks, showArt = true, showAlbum = true, numbered = false, contextQueue = true, ytPlaylist = false, onremove, onmove, removeLabel = 'Remove from this playlist', meta }:
    { tracks: Item[]; showArt?: boolean; showAlbum?: boolean; numbered?: boolean; contextQueue?: boolean; ytPlaylist?: boolean;
      onremove?: (i: number) => void; onmove?: (from: number, to: number) => void; removeLabel?: string; meta?: (t: Item, i: number) => string } = $props();
  function menu(e: MouseEvent, t: Item, i: number) { app.openMenu(e, t, onremove ? { onRemove: () => onremove(i), removeLabel } : {}); }
  let dragFrom = $state(-1);
  let dragOver = $state(-1);
  function drop(i: number) { if (onmove && dragFrom >= 0 && dragFrom !== i) onmove(dragFrom, i); dragFrom = -1; dragOver = -1; }

  function isCurrent(t: Item) { return !!t.videoId && player.current?.videoId === t.videoId; }

  function play(i: number) {
    const t = tracks[i];
    if (isCurrent(t)) { player.toggle(); return; }
    if (contextQueue && tracks.length > 1) player.playList(tracks, i);
    else player.playRadio(t);
  }

  async function dl(t: Item) {
    try {
      await api.download([$state.snapshot(t) as Item]);
      app.toast(`Downloading "${t.title}"`, 'success');
    } catch (e) { app.toast(errText(e), 'error'); }
  }

  async function mp3(t: Item) {
    try {
      await api.download([$state.snapshot(t) as Item], 'mp3');
      app.toast(`Saving "${t.title}" as MP3${t.cached ? ' (from cache, no data)' : ''}`, 'success');
    } catch (e) { app.toast(errText(e), 'error'); }
  }

  function openArtist(t: Item, idx: number) {
    const a = t.artists[idx];
    if (a?.id) app.go({ name: 'artist', id: a.id });
  }
  $effect(() => { if (tracks?.length) listResolve(tracks); });
</script>

<div class="list" role="list">
  {#each tracks as t, i (i)}
    {@const cur = isCurrent(t)}
    {@const local = t.kind === 'local'}
    <div class="row" class:cur class:off={!!t.videoId && !!player.unavailable[t.videoId]} title={t.videoId && player.unavailable[t.videoId] ? 'Not available in your region - skipped when playing' : undefined} class:over={dragOver === i} role="listitem" ondblclick={() => play(i)} onpointerenter={() => hoverResolve(t)} onpointerleave={() => hoverResolve(null)} style:animation-delay={`${Math.min(i, 15) * 30}ms`}
      oncontextmenu={(e) => menu(e, t, i)} onkeydown={(e) => { if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) menu(e as unknown as MouseEvent, t, i); }}
      draggable={!!t.videoId} ondragstart={(e) => { dragFrom = onmove ? i : -1; app.dragItem = $state.snapshot(t) as Item; e.dataTransfer?.setData('text/plain', t.title); if (e.dataTransfer) e.dataTransfer.effectAllowed = 'copyMove'; }}
      ondragover={(e) => { if (onmove) { e.preventDefault(); dragOver = i; } }} ondragleave={() => { if (dragOver === i) dragOver = -1; }}
      ondrop={(e) => { e.preventDefault(); drop(i); }} ondragend={() => { dragFrom = -1; dragOver = -1; app.dragItem = null; }}>
      <div class="lead">
        {#if onmove}<span class="grip" title="Drag to reorder"><GripVertical size={15} /></span>{/if}
        {#if numbered}<span class="num">{i + 1}</span>{/if}
        {#if showArt}<Art src={t.thumbnail} size={44} radius={6} />{/if}
        <button class="play" aria-label={cur && player.playing ? 'Pause' : 'Play'} title={cur && player.playing ? 'Pause' : 'Play'} onclick={() => play(i)}>
          {#if cur && player.playing}<Pause size={18} fill="currentColor" />{:else}<Play size={18} fill="currentColor" />{/if}
        </button>
      </div>
      <div class="meta">
        <div class="title ellipsis" class:accent={cur}>{t.title}
          {#if t.kind === 'video'}<span class="tag">Video</span>{/if}
          {#if local}<span class="tag local" title={ytPlaylist ? 'Local file - stays on this PC, never sent to YouTube' : 'Local file on this PC'}>{ytPlaylist ? 'Local only' : 'Local'}</span>{/if}
        </div>
        <div class="sub ellipsis muted">
          {#each t.artists as a, ai}
            {#if ai > 0}<span>, </span>{/if}
            {#if a.id}<span class="link" role="link" tabindex="-1" onclick={() => openArtist(t, ai)} onkeydown={() => {}}>{a.name}</span>{:else}<span>{a.name}</span>{/if}
          {:else}{t.subtitle}{/each}
        </div>
      </div>
      {#if showAlbum}
        <div class="album ellipsis muted">
          {#if t.album?.id}
            <span class="link" role="link" tabindex="-1" onclick={() => app.go({ name: 'album', id: t.album!.id! })} onkeydown={() => {}}>{t.album.name}</span>
          {:else}{t.album?.name ?? ''}{/if}
        </div>
      {/if}
      <div class="right">
        {#if t.cached && !local}<span class="cached" title="Cached - plays offline with zero data"><HardDriveDownload size={15} /></span>{/if}
        {#if t.videoId}
          {@const lk = !!player.liked[t.videoId]}
          <button class="icon-btn sm heart" class:on={lk} aria-label={lk ? 'Unlike' : 'Like'} title={lk ? 'Unlike' : 'Like'} onclick={() => player.toggleLike(t)}><Heart size={16} fill={lk ? 'currentColor' : 'none'} /></button>
        {/if}
        <div class="actions">
          {#if t.cached && !local}<button class="icon-btn sm" aria-label="Save as MP3" title="Save as MP3 (from cache)" onclick={() => mp3(t)}><FileAudio size={16} /></button>{/if}
          {#if !local}<button class="icon-btn sm" aria-label="Start radio" title="Start radio" onclick={() => player.playRadio(t)}><Radio size={16} /></button>{/if}
          <button class="icon-btn sm" aria-label="Add to playlist" title="Add to playlist" onclick={() => (app.pickFor = [$state.snapshot(t) as Item])}><ListMusic size={16} /></button>
          <button class="icon-btn sm" aria-label="Add to queue" title="Add to queue" onclick={() => player.addToQueue([t])}><ListPlus size={16} /></button>
          {#if !local}<button class="icon-btn sm" aria-label="Download" title="Download" onclick={() => dl(t)}><Download size={16} /></button>{/if}
          {#if onremove}<button class="icon-btn sm" aria-label={removeLabel} title={removeLabel} onclick={() => onremove(i)}><X size={16} /></button>{/if}
        </div>
        {#if meta}<span class="metatext subtle">{meta(t, i)}</span>{/if}
        <button class="icon-btn sm more" aria-label="More actions" aria-haspopup="menu" title="More (right-click)" onclick={(e) => menu(e, t, i)}><Ellipsis size={17} /></button>
        <span class="dur muted">{t.duration ? fmtTime(t.duration) : ''}</span>
      </div>
    </div>
  {/each}
</div>

<style>
  .row.off { opacity: 0.42; }
  .list { display: grid; gap: 2px; }
  .heart { opacity: 0; }
  .row:hover .heart, .heart.on { opacity: 1; }
  .heart.on { color: var(--accent); }
  .row {
    display: grid; grid-template-columns: auto minmax(0, 1.6fr) minmax(0, 1fr) auto;
    align-items: center; gap: 14px;
    padding: 6px 10px; border-radius: 10px;
    transition: background 0.15s var(--ease);
    animation: fade-in 0.3s var(--ease) both;
  }
  .row:hover { background: rgba(255, 255, 255, 0.045); }
  .row.cur { background: var(--accent-soft); }
  .lead { position: relative; display: flex; align-items: center; gap: 12px; }
  .num { width: 22px; text-align: right; color: var(--subtle); font-variant-numeric: tabular-nums; }
  .play {
    position: absolute; right: 0; width: 44px; height: 44px; border-radius: 6px;
    display: grid; place-items: center; color: #fff; background: rgba(0, 0, 0, 0.55);
    opacity: 0; transition: opacity 0.15s var(--ease);
  }
  .row:hover .play, .row.cur .play, .play:focus-visible { opacity: 1; }
  .meta { min-width: 0; }
  .title { font-weight: 600; font-size: 14px; }
  .title.accent { color: var(--accent); }
  .tag.local { background: var(--accent-soft); color: var(--accent); }
  .row.over { box-shadow: inset 0 2px 0 var(--accent); }
  .grip { color: var(--subtle); cursor: grab; display: grid; place-items: center; }
  .tag { font-size: 10px; font-weight: 700; padding: 1px 6px; border-radius: 4px; background: var(--surface-2); color: var(--muted); margin-left: 6px; vertical-align: middle; }
  .sub { font-size: 13px; margin-top: 2px; }
  .album { font-size: 13px; }
  .right { display: flex; align-items: center; gap: 6px; }
  .actions { display: flex; opacity: 0; transition: opacity 0.15s var(--ease); }
  .row:hover .actions, .actions:focus-within { opacity: 1; }
  .cached { color: var(--turquoise); display: grid; place-items: center; }
  .more { opacity: 0; }
  .row:hover .more, .more:focus-visible { opacity: 1; }
  .metatext { font-size: 12px; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .dur { width: 48px; text-align: right; font-variant-numeric: tabular-nums; font-size: 13px; }
</style>
