<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Play, Pause, SkipBack, SkipForward, Minimize, Mic2, Palette } from '@lucide/svelte';
  import { api, artistsText, fmtTime, type LyricLine } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import { VIZ_STYLES, nextStyle, styleName } from '../lib/viz';
  import { CATS } from '../lib/viz/types';
  import VizCanvas from './VizCanvas.svelte';
  import Art from './Art.svelte';
  import { translateLyrics } from '../lib/lyrics';

  const win = getCurrentWindow();
  const v = $derived(app.settings!.visualizer);
  const cur = $derived(player.current);
  let wasFull = false;
  let controls = $state(true);
  let hideT: ReturnType<typeof setTimeout> | undefined;
  let lines = $state<LyricLine[]>([]);
  let lyricsFor = '';
  let tr = $state<string[]>([]);
  const showTr = $derived(app.settings?.translateLyrics ?? true);

  function poke() {
    controls = true;
    clearTimeout(hideT);
    hideT = setTimeout(() => (controls = false), 3000);
  }
  function exit() { app.vizFull = false; }
  function save(patch: Partial<typeof v>) { app.saveSettings({ visualizer: { ...$state.snapshot(v), ...patch } }); }

  onMount(() => {
    (async () => { try { wasFull = await win.isFullscreen(); if (!wasFull) await win.setFullscreen(true); } catch (e) { api.log('warn', `fullscreen: ${e}`); } })();
    poke();
    return () => { clearTimeout(hideT); if (!wasFull) win.setFullscreen(false).catch(() => {}); };
  });

  // Synced lyric line (backend caches lyrics per track, so this is normally offline).
  $effect(() => {
    const c = cur;
    if (!v.fullLyrics || !c?.videoId || c.videoId === lyricsFor) return;
    lyricsFor = c.videoId; lines = []; tr = [];
    api.lyrics(c.videoId, c.title, artistsText(c), c.album?.name ?? '', c.duration ?? null)
      .then((l) => {
        if (lyricsFor !== c.videoId) return;
        lines = l.lines ?? [];
        if (showTr && lines.length) translateLyrics(c.videoId!, lines.map((x) => x.text), c.title, artistsText(c))
          .then((t) => { if (lyricsFor === c.videoId) tr = t.lines; }).catch(() => {});
      }).catch(() => {});
  });
  const idx = $derived.by(() => {
    let a = -1;
    for (let i = 0; i < lines.length; i++) { if (lines[i].t <= player.position + 0.25) a = i; else break; }
    return a;
  });
  const line = $derived(idx >= 0 ? lines[idx].text : '');
  const trLine = $derived(showTr && idx >= 0 && tr[idx] && tr[idx] !== line ? tr[idx] : '');
  const dur = $derived(player.duration || cur?.duration || 0);
  const pct = $derived(dur ? Math.min(100, (player.position / dur) * 100) : 0);
  const rtl = (s: string) => /[֐-ࣿיִ-ﻼ]/.test(s);
</script>

<svelte:window onmousemove={poke} onkeydown={poke} />

<div class="vf" class:nocursor={!controls} role="dialog" aria-label="Full-screen visualizer">
  <div class="canvas"><VizCanvas style={v.style} sensitivity={v.sensitivity} autoGain={v.autoGain} scale={1.15} /></div>
  {#if cur}
    <div class="info">
      <Art src={cur.thumbnail} size="56px" radius={10} />
      <div class="meta">
        <h1 class="ellipsis">{cur.title}</h1>
        <p class="ellipsis">{artistsText(cur)}</p>
              </div>
    </div>
    {#if v.fullLyrics && line}
      {#key idx}
        <div class="duo" class:up={controls}>
          <p class="orig" dir={rtl(line) ? 'rtl' : 'ltr'}>{line}</p>
          {#if trLine}<p class="fa" dir="rtl">{trLine}</p>{/if}
        </div>
      {/key}
    {/if}
  {/if}
  <div class="bottom" class:hide={!controls}>
    <div class="prog"><span class="t">{fmtTime(player.position)}</span><div class="track"><div class="fill" style:width="{pct}%"></div></div><span class="t">{fmtTime(dur)}</span></div>
    <div class="ctl">
      <div class="side">
        <select class="sel" aria-label="Visualizer style" value={v.style} onchange={(e) => save({ style: (e.target as HTMLSelectElement).value as typeof v.style })}>
          {#each CATS as c (c)}<optgroup label={c}>{#each VIZ_STYLES.filter((s) => s.cat === c) as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</optgroup>{/each}
        </select>
        <button class="icon-btn" aria-label="Next style" title="Next style ({styleName(nextStyle(v.style))})" onclick={() => save({ style: nextStyle(v.style) })}><Palette size={18} /></button>
      </div>
      <div class="mid">
        <button class="icon-btn" aria-label="Previous" onclick={() => player.prev()}><SkipBack size={22} fill="currentColor" /></button>
        <button class="pp" aria-label={player.playing ? 'Pause' : 'Play'} onclick={() => player.toggle()}>
          {#if player.playing}<Pause size={26} fill="currentColor" />{:else}<Play size={26} fill="currentColor" />{/if}
        </button>
        <button class="icon-btn" aria-label="Next" onclick={() => player.next()}><SkipForward size={22} fill="currentColor" /></button>
      </div>
      <div class="side end">
        <button class="icon-btn" class:on={v.fullLyrics} aria-label="Lyrics line" title={v.fullLyrics ? 'Hide lyrics line' : 'Show lyrics line'} onclick={() => save({ fullLyrics: !v.fullLyrics })}><Mic2 size={18} /></button>
        <button class="icon-btn" aria-label="Exit full screen" title="Exit (Esc / F)" onclick={exit}><Minimize size={18} /></button>
      </div>
    </div>
  </div>
</div>

<style>
  .vf { position: fixed; inset: 0; z-index: 120; background: radial-gradient(1200px 700px at 50% 120%, rgba(46, 230, 166, 0.08), transparent 60%), #0b0c0f; animation: fade-in 0.3s var(--ease); overflow: hidden; }
  .vf.nocursor { cursor: none; }
  .canvas { position: absolute; inset: 0; }
  .info { position: absolute; top: 16px; left: 20px; max-width: min(46vw, 640px); display: flex; align-items: center; gap: 12px; padding: 8px 14px 8px 8px; border-radius: 14px; background: rgba(5, 5, 11, 0.35); backdrop-filter: blur(6px); pointer-events: none; z-index: 1; }
  .meta { min-width: 0; text-shadow: 0 1px 8px rgba(0, 0, 0, 0.8); }
  h1 { margin: 0; font-size: 16px; font-weight: 700; line-height: 1.25; }
  .meta p { margin: 2px 0 0; color: var(--muted); font-size: 12px; }
  .duo { position: absolute; left: 50%; bottom: 9vh; transform: translateX(-50%); width: min(90vw, 1100px); text-align: center; z-index: 1; pointer-events: none; transition: bottom 0.4s var(--ease); animation: duo-in 0.35s var(--ease); text-shadow: 0 2px 18px rgba(0, 0, 0, 0.9); }
  .duo.up { bottom: 150px; }
  .duo p { margin: 0; }
  .orig { font-size: clamp(22px, 3.2vw, 44px); font-weight: 800; line-height: 1.25; color: #fff; letter-spacing: -0.01em; }
  .fa { margin-top: 10px !important; font-family: 'Vazirmatn', var(--font); font-size: clamp(18px, 2.4vw, 32px); font-weight: 600; line-height: 1.5; color: var(--accent); }
  @keyframes duo-in { from { opacity: 0; transform: translate(-50%, 10px); } to { opacity: 1; transform: translate(-50%, 0); } }
  .bottom { z-index: 1; position: absolute; left: 0; right: 0; bottom: 0; padding: 18px 4vw 22px; background: linear-gradient(180deg, transparent, rgba(0, 0, 0, 0.75)); transition: opacity 0.4s var(--ease), transform 0.4s var(--ease); }
  .bottom.hide { opacity: 0; transform: translateY(16px); pointer-events: none; }
  .prog { display: flex; align-items: center; gap: 12px; font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .track { flex: 1; height: 4px; border-radius: 2px; background: rgba(255, 255, 255, 0.15); overflow: hidden; }
  .fill { height: 100%; background: var(--accent); }
  .ctl { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; margin-top: 12px; }
  .side { display: flex; align-items: center; gap: 6px; }
  .side.end { justify-content: flex-end; }
  .side .on { color: var(--accent); }
  .mid { display: flex; align-items: center; gap: 18px; }
  .pp { width: 58px; height: 58px; border-radius: 50%; display: grid; place-items: center; background: #fff; color: #0e0f12; }
  .sel { background: rgba(0, 0, 0, 0.5); color: var(--text); border: 1px solid var(--border); border-radius: 8px; padding: 6px 10px; font: inherit; font-size: 13px; }
</style>
