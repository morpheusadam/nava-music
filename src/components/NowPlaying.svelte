<script lang="ts">
  import { ChevronDown, Mic2, ListMusic, Heart, Languages } from '@lucide/svelte';
  import { api, artistsText, img, type Lyrics, type LyricLine } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Art from './Art.svelte';

  let lyrics = $state<Lyrics | null>(null);
  let lyricsLoading = $state(false);
  let tr = $state<string[]>([]);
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
    lyrics = null; tr = []; trFor = ''; lyricsLoading = true;
    api.lyrics(c.videoId, c.title, artistsText(c), c.album?.name ?? '', c.duration ?? null)
      .then((l) => { if (lastId === c.videoId) lyrics = l; })
      .catch(() => { if (lastId === c.videoId) lyrics = { synced: null, plain: null }; })
      .finally(() => { if (lastId === c.videoId) lyricsLoading = false; });
  });

  // Persian translation under each line (cached per track in the backend).
  $effect(() => {
    const id = lastId;
    const src = lines.length ? lines.map((l) => l.text) : plainLines;
    if (!showTr || !src.length || trFor === id) return;
    trFor = id;
    api.lyricsTranslate(id || null, src, 'fa')
      .then((t) => { if (lastId === id) tr = t; })
      .catch((e) => api.log('warn', `lyrics translation failed: ${e}`));
  });

  $effect(() => {
    const i = active;
    if (i < 0 || !box) return;
    const el = box.querySelector<HTMLElement>(`[data-i="${i}"]`);
    el?.scrollIntoView({ block: 'center', behavior: 'smooth' });
  });

  const liked = $derived(!!(cur?.videoId && player.liked[cur.videoId]));
</script>

<div class="np" role="dialog" aria-label="Now playing">
  {#if cur?.thumbnail}<div class="bg" style:background-image="url('{img(cur.thumbnail)}')"></div>{/if}
  <div class="veil"></div>
  <header data-tauri-drag-region>
    <button class="icon-btn" aria-label="Close now playing" title="Close (Esc)" onclick={() => (app.nowPlayingOpen = false)}><ChevronDown size={22} /></button>
    <span class="label subtle">Now playing</span>
    <div class="hr">
      <button class="icon-btn" class:on={showTr} aria-label="Persian translation" title={showTr ? 'Hide Persian translation' : 'Show Persian translation'} onclick={() => app.saveSettings({ translateLyrics: !showTr })}><Languages size={19} /></button>
      <button class="icon-btn" aria-label="Queue" onclick={() => { app.nowPlayingOpen = false; app.queueOpen = true; }}><ListMusic size={19} /></button>
    </div>
  </header>
  {#if cur}
    <div class="body">
      <div class="left">
        <div class="cover"><Art src={cur.thumbnail} size="min(46vh, 440px)" radius={18} /></div>
        <div class="titlerow">
          <h1 class="ellipsis">{cur.title}</h1>
          <button class="icon-btn heart" class:on={liked} aria-label={liked ? 'Unlike' : 'Like'} title={liked ? 'Unlike' : 'Like'} onclick={() => player.toggleLike()}><Heart size={22} fill={liked ? 'currentColor' : 'none'} /></button>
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
              {#if showTr && tr[i] && tr[i] !== l.text}<span class="tr" dir="rtl">{tr[i]}</span>{/if}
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
  .np { position: fixed; inset: 0 0 var(--playerbar) 0; z-index: 50; overflow: hidden; background: var(--bg); animation: fade-in 0.25s var(--ease); display: flex; flex-direction: column; }
  .bg { position: absolute; inset: -60px; background-size: cover; background-position: center; filter: blur(70px) saturate(1.4); opacity: 0.55; transform: scale(1.1); }
  .veil { position: absolute; inset: 0; background: linear-gradient(180deg, rgba(7, 7, 15, 0.35), rgba(7, 7, 15, 0.85)); }
  header { position: relative; display: flex; align-items: center; justify-content: space-between; padding: 8px 14px; height: var(--titlebar); }
  .hr { display: flex; gap: 4px; }
  .hr .on { color: var(--accent); }
  .label { font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; }
  .body { position: relative; flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr); gap: 48px; padding: 20px 56px 28px; align-items: center; }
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
  .tr { font-family: 'Vazirmatn', var(--font); font-size: 0.66em; font-weight: 500; text-align: right; direction: rtl; color: inherit; opacity: 0.8; }
  .plain { font-size: 18px; line-height: 1.7; color: var(--muted); display: grid; gap: 6px; }
  .pl.rtl { direction: rtl; text-align: right; font-family: 'Vazirmatn', var(--font); }
  .pl .tr { font-size: 15px; opacity: 0.75; }
  .src { font-size: 12px; margin-top: 18px; }
  .l1, .l2 { height: 26px; border-radius: 8px; width: 70%; }
  .l2 { width: 50%; }
</style>
