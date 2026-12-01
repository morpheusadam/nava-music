<script lang="ts">
  import { ChevronDown, Mic2, MicVocal, ListMusic, Heart, Languages, Star, Maximize2, Minimize2, Ellipsis, RotateCw, Loader } from '@lucide/svelte';
  import { api, artistsText, img, type Lyrics, type LyricLine } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Art from './Art.svelte';
  import { translateLyrics, PROVIDER_LABEL } from '../lib/lyrics';
  import { setMoodLyrics } from '../lib/mood';

  let lyrics = $state<Lyrics | null>(null);
  let lyricsLoading = $state(false);
  let tr = $state<string[]>([]);
  let trState = $state<'idle' | 'loading' | 'ok' | 'same' | 'error'>('idle');
  let trErr = $state('');
  let trProvider = $state('');
  let trFor = '';
  let box = $state<HTMLDivElement>();
  let lastId = '';
  const cur = $derived(player.current);
  const showTr = $derived(app.settings?.translateLyrics ?? true);

  // Fallback parser (the backend already returns parsed lines).
  function parseLrc(s: string): LyricLine[] {
    const out: LyricLine[] = [];
    for (const raw of s.split(/\r?\n/)) {
      const tags = [...raw.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)];
      if (!tags.length) continue;
      const text = raw.replace(/\[[^\]]*\]/g, '').trim();
      for (const m of tags) out.push({ t: Number(m[1]) * 60 + Number(m[2]), text });
    }
    return out.sort((a, b) => a.t - b.t);
  }

  const lines = $derived(lyrics?.lines?.length ? lyrics.lines : lyrics?.synced ? parseLrc(lyrics.synced) : []);
  const plainLines = $derived(!lines.length && lyrics?.plain ? lyrics.plain.split(/\r?\n/) : []);
  const active = $derived.by(() => {
    let a = -1;
    for (let i = 0; i < lines.length; i++) { if (lines[i].t <= player.position + 0.25) a = i; else break; }
    return a;
  });
  const isRtl = (s: string) => /[֐-ࣿיִ-ﻼ]/.test(s);

  $effect(() => {
    const c = cur;
    if (!c?.videoId || c.videoId === lastId) return;
    lastId = c.videoId;
    lyrics = null; tr = []; trFor = ''; trState = 'idle'; trErr = ''; lyricsLoading = true;
    api.lyrics(c.videoId, c.title, artistsText(c), c.album?.name ?? '', c.duration ?? null)
      .then((l) => { if (lastId === c.videoId) { lyrics = l; setMoodLyrics(c.videoId, l?.lines?.length ? l.lines.map((x) => x.text).join(' ') : (l?.plain ?? l?.synced ?? '')); } })
      .catch(() => { if (lastId === c.videoId) lyrics = { synced: null, plain: null }; })
      .finally(() => { if (lastId === c.videoId) lyricsLoading = false; });
  });

  // Persian translation under each line: Gemini (own key) -> Google Translate -> "unavailable" (cached per track).
  function runTr(force = false) {
    const id = lastId, c = cur;
    const src = lines.length ? lines.map((l) => l.text) : plainLines;
    if (!src.length || !c) return;
    trFor = id; trState = 'loading'; trErr = '';
    translateLyrics(id, src, c.title, artistsText(c), force)
      .then((t) => { if (lastId !== id) return; tr = t.lines; trProvider = t.provider; trState = t.provider === 'same' || !t.lines.length ? 'same' : 'ok'; })
      .catch((e) => { if (lastId !== id) return; trState = 'error'; trErr = String(e?.message ?? e); api.log('warn', `lyrics translation failed: ${trErr}`); });
  }
  $effect(() => {
    const id = lastId;
    const n = lines.length || plainLines.length;
    if (!showTr || !n || trFor === id) return;
    runTr();
  });

  $effect(() => {
    const i = active;
    if (i < 0 || !box) return;
    const el = box.querySelector<HTMLElement>(`[data-i="${i}"]`);
    // Scroll only the lyrics box (scrollIntoView would also scroll the main area and shift the page).
    if (el) { const b = box.getBoundingClientRect(), r = el.getBoundingClientRect(); box.scrollBy({ top: r.top - b.top - b.height / 2 + r.height / 2, behavior: 'smooth' }); }
  });

  const liked = $derived(!!(cur?.videoId && player.liked[cur.videoId]));
  const fav = $derived(!!(cur?.videoId && player.fav[cur.videoId]));
  function close() { app.nowPlayingFull = false; app.nowPlayingOpen = false; }
</script>

<div class="np" class:full={app.nowPlayingFull} role="region" aria-label="Now playing">
  {#if cur?.thumbnail}<div class="bg" style:background-image="url('{img(cur.thumbnail)}')"></div>{/if}
  <div class="veil"></div>
  <header data-tauri-drag-region={app.nowPlayingFull ? true : undefined}>
    <button class="icon-btn" aria-label="Close now playing" title="Close (Esc)" onclick={close}><ChevronDown size={22} /></button>
    <span class="label subtle">Now playing</span>
    <div class="hr">
      <button class="icon-btn" class:on={app.lyricsOnly} aria-label="Lyrics only" aria-pressed={app.lyricsOnly} title={app.lyricsOnly ? 'Show cover and lyrics (L)' : 'Lyrics only (L)'} onclick={() => (app.lyricsOnly = !app.lyricsOnly)}><MicVocal size={19} /></button>
      <button class="icon-btn" class:on={showTr} aria-label="Persian translation" title={showTr ? 'Hide Persian translation' : 'Show Persian translation'} onclick={() => app.saveSettings({ translateLyrics: !showTr })}><Languages size={19} /></button>
      {#if showTr && (lines.length || plainLines.length)}
        {#if trState === 'loading'}<span class="trchip"><Loader size={13} class="spin" /> ترجمه فارسی...</span>
        {:else if trState === 'ok'}<span class="trchip ok" title="Persian translation by {PROVIDER_LABEL[trProvider]}">فارسی · {PROVIDER_LABEL[trProvider]}</span>
        {:else if trState === 'error'}<button class="trchip bad" title={trErr} onclick={() => runTr(true)}>Translation unavailable <RotateCw size={13} /></button>{/if}
      {/if}
      <button class="icon-btn" aria-label="Queue" title="Queue" onclick={() => { close(); app.queueOpen = true; }}><ListMusic size={19} /></button>
      <button class="icon-btn" aria-label={app.nowPlayingFull ? 'Exit full screen' : 'Full screen'} title={app.nowPlayingFull ? 'Exit full screen (Esc)' : 'Full screen'} onclick={() => (app.nowPlayingFull = !app.nowPlayingFull)}>
        {#if app.nowPlayingFull}<Minimize2 size={18} />{:else}<Maximize2 size={18} />{/if}
      </button>
    </div>
  </header>
  {#if cur}
    <div class="body" class:lyrics-only={app.lyricsOnly}>
      <div class="left">
        <div class="cover" role="presentation" oncontextmenu={(e) => app.openMenu(e, cur)}><Art src={cur.thumbnail} size="min(44vh, 30vw, 440px)" radius={18} /></div>
        <div class="titlerow">
          <h1 class="ellipsis" oncontextmenu={(e) => app.openMenu(e, cur)}>{cur.title}</h1>
          <button class="icon-btn star" class:on={fav} aria-label={fav ? 'Remove from Favorites' : 'Add to Favorites'} title={fav ? 'Remove from Favorites' : 'Add to Favorites'} onclick={() => player.toggleFavorite(cur)}><Star size={21} fill={fav ? 'currentColor' : 'none'} /></button>
          <button class="icon-btn heart" class:on={liked} aria-label={liked ? 'Unlike' : 'Like'} title={liked ? 'Unlike' : 'Like'} onclick={() => player.toggleLike()}><Heart size={22} fill={liked ? 'currentColor' : 'none'} /></button>
          <button class="icon-btn" aria-label="More actions" aria-haspopup="menu" title="More" onclick={(e) => app.openMenu(e, cur)}><Ellipsis size={20} /></button>
        </div>
        <p class="muted ellipsis">{artistsText(cur)}{cur.album?.name ? ` - ${cur.album.name}` : ''}</p>
      </div>
      <div class="lyrics" bind:this={box}>
        {#if lyricsLoading}
          <div class="skeleton l1"></div><div class="skeleton l2"></div><div class="skeleton l1"></div>
        {:else if lines.length}
          {#each lines as l, i (i)}
            <button class="line" class:on={i === active} class:past={i < active} class:rtl={isRtl(l.text)} data-i={i} onclick={() => player.seek(l.t)}>
              <span>{l.text || '...'}</span>
              {#if showTr && tr[i] && tr[i] !== l.text}<span class="tr" dir="rtl">{tr[i]}</span>{:else if showTr && trState === 'loading' && l.text}<span class="tr ghost" aria-hidden="true"></span>{/if}
            </button>
          {/each}
        {:else if plainLines.length}
          <div class="plain">
            {#each plainLines as p, i (i)}
              <div class="pl" class:rtl={isRtl(p)}>{p || ' '}
                {#if showTr && p.trim() && tr[i] && tr[i] !== p}<div class="tr" dir="rtl">{tr[i]}</div>{/if}
              </div>
            {/each}
            <p class="subtle src">Lyrics from YouTube Music (not synced)</p>
          </div>
        {:else}
          <div class="empty"><div class="glyph"><Mic2 size={24} /></div><h3>No lyrics found</h3><p>No lyrics on LRCLIB or YouTube Music for this track.</p></div>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .np { position: absolute; inset: 0; z-index: 20; overflow: hidden; background: var(--bg); animation: fade-in 0.25s var(--ease); display: flex; flex-direction: column; }
  .bg { position: absolute; inset: -60px; background-size: cover; background-position: center; filter: blur(70px) saturate(1.4); opacity: 0.55; transform: scale(1.1); }
  .veil { position: absolute; inset: 0; background: linear-gradient(180deg, rgba(14, 15, 18, 0.35), rgba(14, 15, 18, 0.85)); }
  .np.full { position: fixed; inset: 0 0 var(--playerbar) 0; z-index: 60; }
  .star.on { color: var(--saffron); }
  .np:not(.full) .body { padding: 12px 32px 24px; gap: 32px; }
  header { position: relative; display: flex; align-items: center; justify-content: space-between; padding: 8px 14px; height: var(--titlebar); }
  .hr { display: flex; gap: 4px; align-items: center; }
  .hr .on { color: var(--accent); }
  .label { font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; }
  .body { position: relative; flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr); gap: 48px; padding: 20px 56px 28px; align-items: center; }
  .body.lyrics-only { grid-template-columns: minmax(0, 1fr); max-width: 900px; width: 100%; margin: 0 auto; }
  .body.lyrics-only .left { display: none; }
  .left { display: grid; justify-items: center; gap: 6px; min-width: 0; }
  .cover :global(.art) { box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6); }
  .titlerow { display: flex; align-items: center; gap: 8px; max-width: 100%; margin-top: 22px; }
  h1 { margin: 0; font-size: 28px; letter-spacing: -0.02em; min-width: 0; }
  .heart.on { color: var(--accent); }
  p { margin: 0; font-size: 15px; max-width: 100%; }
  .lyrics { height: 100%; overflow-y: auto; padding: 30vh 8px; display: grid; gap: 14px; align-content: start; scrollbar-width: none; mask-image: linear-gradient(transparent, #000 18%, #000 82%, transparent); }
  .lyrics::-webkit-scrollbar { display: none; }
  .line { display: grid; gap: 4px; text-align: left; font-size: 26px; font-weight: 700; line-height: 1.3; color: rgba(255, 255, 255, 0.38); transition: color 0.3s var(--ease), transform 0.3s var(--ease); transform-origin: left center; }
  .line.rtl { text-align: right; direction: rtl; transform-origin: right center; font-family: 'Vazirmatn', var(--font); }
  .line.past { color: rgba(255, 255, 255, 0.55); }
  .line.on { color: #fff; transform: scale(1.03); }
  .line:hover { color: rgba(255, 255, 255, 0.8); }
  .tr { font-family: 'Vazirmatn', var(--font); font-size: 0.74em; font-weight: 600; line-height: 1.5; text-align: right; direction: rtl; color: inherit; opacity: 0.85; }
  .line.on .tr { color: var(--accent); opacity: 1; }
  .tr.ghost { display: block; height: 0.9em; width: 45%; justify-self: end; border-radius: 6px; background: rgba(255, 255, 255, 0.07); }
  .trchip { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 10px; border-radius: 999px; font-size: 12px; font-family: 'Vazirmatn', var(--font); background: rgba(255, 255, 255, 0.08); color: var(--muted); align-self: center; }
  .trchip.ok { color: var(--text); }
  .trchip.bad { color: var(--danger); font-family: var(--font); }
  .trchip :global(.spin) { animation: spin 1s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .plain { font-size: 18px; line-height: 1.7; color: var(--muted); display: grid; gap: 6px; }
  .pl.rtl { direction: rtl; text-align: right; font-family: 'Vazirmatn', var(--font); }
  .pl .tr { font-size: 15px; opacity: 0.75; }
  .src { font-size: 12px; margin-top: 18px; }
  .l1, .l2 { height: 26px; border-radius: 8px; width: 70%; }
  .l2 { width: 50%; }
</style>
