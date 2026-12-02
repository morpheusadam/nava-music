<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    Play, ListStart, ListPlus, Radio, ListMusic, Plus, Star, Heart, Pin, Download, FileAudio,
    MicVocal, UserRound, Disc3, Mic2, Link, FolderOpen, Trash2, ChevronRight, Sparkles, ThumbsDown, Tags, Check,
  } from '@lucide/svelte';
  import { api, errText, isLocal, isLocalFile, GENRES, type Item, type PlaylistInfo } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import { downloads } from '../lib/downloads.svelte';

  const m = $derived(app.menu!);
  const it = $derived(m.item);
  const local = $derived(isLocal(it));
  const vid = $derived(it.videoId ?? '');
  const rtl = typeof document !== 'undefined' && (document.documentElement.dir === 'rtl' || getComputedStyle(document.body).direction === 'rtl');

  let el = $state<HTMLDivElement>();
  let sub = $state<HTMLDivElement>();
  let subOpen = $state(false);
  let gsub = $state<HTMLDivElement>();
  let genreOpen = $state(false);
  let genre = $state('');
  let lists = $state<PlaylistInfo[] | null>(null);
  let pos = $state({ x: 0, y: 0 });
  let subLeft = $state(false);

  const downloaded = $derived(!local && downloads.items.some((d) => d.videoId === vid && d.status === 'done' && d.path));

  function close() { app.menu = null; }
  function run(fn: () => unknown) { close(); Promise.resolve().then(fn).catch((e) => app.toast(errText(e), 'error')); }

  async function place() {
    await tick();
    if (!el) return;
    const r = el.getBoundingClientRect();
    let x = rtl ? m.x - r.width : m.x;
    let y = m.y;
    x = Math.max(8, Math.min(x, innerWidth - r.width - 8));
    y = Math.max(8, Math.min(y, innerHeight - r.height - 8));
    pos = { x, y };
    subLeft = rtl ? true : x + r.width + 240 > innerWidth;
    el.querySelector<HTMLElement>('[role=menuitem]')?.focus();
  }
  onMount(() => { place(); });

  async function openGenre(focus = false) {
    genreOpen = true; subOpen = false;
    if (!genre) api.favoriteGenres().then((g) => { genre = g[vid] ?? ''; }).catch(() => {});
    await tick();
    if (focus) gsub?.querySelector<HTMLElement>('[role=menuitem]')?.focus();
  }
  function setGenre(g: string) {
    run(async () => { await api.genreSet(vid, g); app.playlistsTick++; app.toast(`Style set to ${GENRES.find((x) => x.id === g)?.label}`, 'success'); });
  }

  async function openSub(focus = false) {
    subOpen = true; genreOpen = false;
    if (!lists) { try { lists = (await api.playlists()).filter((p) => !p.smart); } catch { lists = []; } }
    await tick();
    if (focus) sub?.querySelector<HTMLElement>('[role=menuitem]')?.focus();
  }

  function items(root: HTMLElement | undefined) { return root ? [...root.querySelectorAll<HTMLElement>(':scope > [role=menuitem], :scope > .row > [role=menuitem]')] : []; }

  function onKey(e: KeyboardEvent, root: 'main' | 'sub' | 'genre') {
    const box = root === 'main' ? el : root === 'sub' ? sub : gsub;
    const back0 = () => { const wasGenre = root === 'genre'; subOpen = false; genreOpen = false; el?.querySelector<HTMLElement>(wasGenre ? '[data-gsub]' : '[data-sub]')?.focus(); };
    const list = items(box);
    const i = list.indexOf(document.activeElement as HTMLElement);
    const fwd = rtl ? 'ArrowLeft' : 'ArrowRight';
    const back = rtl ? 'ArrowRight' : 'ArrowLeft';
    if (e.key === 'ArrowDown') { e.preventDefault(); list[(i + 1) % list.length]?.focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); list[(i - 1 + list.length) % list.length]?.focus(); }
    else if (e.key === 'Home') { e.preventDefault(); list[0]?.focus(); }
    else if (e.key === 'End') { e.preventDefault(); list[list.length - 1]?.focus(); }
    else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); if (root !== 'main') back0(); else close(); }
    else if (e.key === fwd && root === 'main' && (document.activeElement as HTMLElement)?.dataset.sub !== undefined) { e.preventDefault(); openSub(true); }
    else if (e.key === fwd && root === 'main' && (document.activeElement as HTMLElement)?.dataset.gsub !== undefined) { e.preventDefault(); openGenre(true); }
    else if (e.key === back && root !== 'main') { e.preventDefault(); back0(); }
    else if (e.key === 'Tab') { e.preventDefault(); }
  }

  async function addTo(p: PlaylistInfo) {
    run(async () => { await api.playlistAdd(p.id, [it]); app.playlistsTick++; app.toast(`Added to "${p.name}"`, 'success'); });
  }
  function newList() { run(() => { app.pickFor = [it]; }); }

  function showLyrics() {
    run(async () => {
      if (player.current?.videoId !== vid) await player.playList([it], 0);
      app.nowPlayingOpen = true;
    });
  }
  function copyLink() {
    run(async () => { await navigator.clipboard.writeText(`https://music.youtube.com/watch?v=${vid}`); app.toast('Link copied', 'success'); });
  }
  function dl(fmt?: string) {
    run(async () => { await api.download([it], fmt); app.toast(fmt === 'mp3' ? `Saving "${it.title}" as MP3 (from cache, no data)` : `Downloading "${it.title}"`, 'success'); });
  }
</script>

<svelte:window onresize={close} onblur={close} />

<div class="scrim" role="presentation" onclick={close} oncontextmenu={(e) => { e.preventDefault(); close(); }}></div>
<div class="menu" bind:this={el} role="menu" tabindex="-1" aria-label="Track actions: {it.title}" dir={rtl ? 'rtl' : 'ltr'}
  style:left="{pos.x}px" style:top="{pos.y}px" onkeydown={(e) => onKey(e, 'main')}>
  <div class="head ellipsis" aria-hidden="true">{it.title}</div>
  <button role="menuitem" onclick={() => run(() => player.playList([it], 0))}><Play size={16} /> Play now</button>
  <button role="menuitem" onclick={() => run(() => player.addToQueue([it], true))}><ListStart size={16} /> Play next</button>
  <button role="menuitem" onclick={() => run(() => player.addToQueue([it]))}><ListPlus size={16} /> Add to queue</button>
  {#if !local}<button role="menuitem" onclick={() => run(() => player.playRadio(it))}><Radio size={16} /> Start radio</button>{/if}
  <hr />
  <div class="row" role="none" onmouseenter={() => openSub()} onmouseleave={() => (subOpen = false)}>
    <button role="menuitem" data-sub aria-haspopup="menu" aria-expanded={subOpen} onclick={() => openSub(true)}><ListMusic size={16} /> Add to playlist <span class="chev"><ChevronRight size={15} /></span></button>
    {#if subOpen}
      <div class="menu sub" class:left={subLeft} bind:this={sub} role="menu" tabindex="-1" aria-label="Add to playlist" onkeydown={(e) => onKey(e, 'sub')}>
        <button role="menuitem" onclick={newList}><Plus size={16} /> New playlist...</button>
        {#if lists === null}<span class="note">Loading...</span>
        {:else}
          {#each lists as p (p.id)}<button role="menuitem" onclick={() => addTo(p)}><ListMusic size={16} /> <span class="ellipsis">{p.name}</span></button>{/each}
        {/if}
      </div>
    {/if}
  </div>
  <button role="menuitem" onclick={() => run(async () => { if (player.current?.videoId !== vid) await player.playList([it], 0); app.lyricsOnly = true; app.nowPlayingOpen = true; })}><MicVocal size={16} /> {player.current?.videoId === vid ? 'Lyrics' : 'Play with lyrics'}</button>
    <button role="menuitem" onclick={() => run(() => player.toggleFavorite(it))}><Star size={16} fill={player.fav[vid] ? 'currentColor' : 'none'} /> {player.fav[vid] ? 'Remove from Favorites' : 'Add to Favorites'}</button>
  <button role="menuitem" onclick={() => run(() => player.toggleLike(it))}><Heart size={16} fill={player.liked[vid] ? 'currentColor' : 'none'} /> {player.liked[vid] ? 'Unlike' : 'Like'}</button>
  {#if player.fav[vid] && !local}
    <div class="row" role="none" onmouseenter={() => openGenre()} onmouseleave={() => (genreOpen = false)}>
      <button role="menuitem" data-gsub aria-haspopup="menu" aria-expanded={genreOpen} onclick={() => openGenre(true)}><Tags size={16} /> Set style <span class="chev"><ChevronRight size={15} /></span></button>
      {#if genreOpen}
        <div class="menu sub" class:left={subLeft} bind:this={gsub} role="menu" tabindex="-1" aria-label="Set style" onkeydown={(e) => onKey(e, 'genre')}>
          {#each GENRES as g (g.id)}<button role="menuitem" onclick={() => setGenre(g.id)}>{#if genre === g.id}<Check size={16} />{:else}<span class="dot"></span>{/if} {g.label}</button>{/each}
        </div>
      {/if}
    </div>
  {/if}
  <button role="menuitem" onclick={() => run(() => player.toggleKeep(it))}><Pin size={16} fill={player.keep[vid] ? 'currentColor' : 'none'} /> {player.keep[vid] ? 'Allow auto-remove' : 'Never auto-remove'}</button>
  {#if !local}
    <hr />
    <button role="menuitem" onclick={() => dl()}><Download size={16} /> Download</button>
    {#if it.cached}<button role="menuitem" onclick={() => dl('mp3')}><FileAudio size={16} /> Export MP3 from cache</button>{/if}
  {/if}
  <hr />
  {#if it.artists?.[0]?.id}<button role="menuitem" onclick={() => run(() => app.go({ name: 'artist', id: it.artists[0].id! }))}><UserRound size={16} /> Go to artist</button>{/if}
  {#if it.album?.id}<button role="menuitem" onclick={() => run(() => app.go({ name: 'album', id: it.album!.id! }))}><Disc3 size={16} /> Go to album</button>{/if}
  <button role="menuitem" onclick={showLyrics}><Mic2 size={16} /> Show lyrics</button>
  {#if !local}<button role="menuitem" onclick={copyLink}><Link size={16} /> Copy link</button>{/if}
  {#if isLocalFile(it) || downloaded}<button role="menuitem" onclick={() => run(() => api.revealTrack(it))}><FolderOpen size={16} /> Show in folder</button>{/if}
  {#if !vid.startsWith('radio:')}
    <hr />
    <button role="menuitem" class="danger" onclick={() => run(() => player.toggleBlock(it))}><ThumbsDown size={16} /> {player.blocked[vid] ? 'Remove dislike' : 'Dislike - never play again'}</button>
  {/if}
  {#if m.onRemove}
    <hr />
    <button role="menuitem" class="danger" onclick={() => run(m.onRemove!)}><Trash2 size={16} /> {m.removeLabel ?? 'Remove'}</button>
  {/if}
  {#if player.fav[vid] || player.keep[vid]}<span class="note"><Sparkles size={12} /> {player.keep[vid] ? 'Protected from Smart cleanup' : 'In Favorites'}</span>{/if}
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 90; }
  .menu {
    position: fixed; z-index: 91; min-width: 232px; max-width: 300px; padding: 6px;
    background: var(--surface); border: 1px solid var(--border); border-radius: 12px;
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.55); animation: fade-in 0.12s var(--ease);
    display: grid; gap: 1px; outline: none;
  }
  .head { font-size: 11.5px; color: var(--subtle); padding: 4px 10px 6px; max-width: 280px; }
  button[role='menuitem'] {
    display: flex; align-items: center; gap: 10px; width: 100%; padding: 7px 10px; border-radius: 8px;
    font-size: 13px; color: var(--text); text-align: start; white-space: nowrap;
  }
  button[role='menuitem'] :global(svg) { flex: none; color: var(--muted); }
  button[role='menuitem']:hover, button[role='menuitem']:focus-visible, button[role='menuitem']:focus { background: var(--accent-soft); outline: none; }
  button[role='menuitem']:hover :global(svg), button[role='menuitem']:focus :global(svg) { color: var(--accent); }
  .danger { color: #ff6b81 !important; }
  .chev { margin-inline-start: auto; display: grid; }
  [dir='rtl'] .chev { transform: scaleX(-1); }
  hr { border: 0; border-top: 1px solid var(--border); margin: 4px 6px; }
  .row { position: relative; }
  .sub { position: absolute; top: -6px; left: calc(100% + 4px); max-height: 50vh; overflow-y: auto; }
  .sub.left { left: auto; right: calc(100% + 4px); }
  .dot { width: 16px; flex: none; }
  .note { display: flex; align-items: center; gap: 6px; font-size: 11px; color: var(--subtle); padding: 6px 10px 2px; }
</style>
