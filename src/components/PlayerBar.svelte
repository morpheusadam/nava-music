<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Heart, Star, ThumbsDown, Volume2, Volume1, VolumeX, ListMusic, MicVocal, Maximize2, LoaderCircle, HardDriveDownload, AudioLines, Maximize, Zap, Sparkles, ListPlus } from '@lucide/svelte';
  import { fmtTime, artistsText, type Item } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import { levelOf, setLevel, patchSound } from '../lib/audiofx';
  import Art from './Art.svelte';

  let dragging = $state(false);
  let dragPos = $state(0);
  const cur = $derived(player.current);
  const dur = $derived(player.duration || cur?.duration || 0);
  const shown = $derived(dragging ? dragPos : player.position);
  const pct = $derived(dur ? Math.min(100, (shown / dur) * 100) : 0);
  const bufPct = $derived(dur ? Math.min(100, (player.buffered / dur) * 100) : 0);
  const liked = $derived(cur?.videoId ? !!player.liked[cur.videoId] : false);
  const fav = $derived(cur?.videoId ? !!player.fav[cur.videoId] : false);

  // Extra Sound: the slider runs 0..300 %: element volume up to 100 %, the rest is the boost gain.
  const snd = $derived(app.settings?.sound);
  const extra = $derived(!!snd?.extra);
  const maxL = $derived(extra ? 3 : 1);
  const level = $derived(player.muted ? 0 : levelOf(player.volume, snd));
  const over = $derived(extra && level > 1.001);

  function seekInput(e: Event) { dragging = true; dragPos = Number((e.target as HTMLInputElement).value); }
  function seekCommit(e: Event) { player.seek(Number((e.target as HTMLInputElement).value)); dragging = false; }
</script>

<footer class="bar">
  <div class="now" role="presentation" oncontextmenu={(e) => cur && app.openMenu(e, cur)}>
    {#if cur}
      <button class="art-btn" title="Now playing / lyrics" aria-label="Toggle now playing" onclick={() => { if (app.nowPlayingOpen) { app.nowPlayingOpen = false; app.nowPlayingFull = false; } else { app.lyricsOnly = false; app.nowPlayingOpen = true; } }}>
        <Art src={cur.thumbnail} size={48} radius={8} />
        <span class="expand"><Maximize2 size={16} /></span>
      </button>
      <div class="meta">
        <div class="title ellipsis">{cur.title}</div>
        <div class="sub ellipsis muted">
          {artistsText(cur)}
          {#if cur.cached}<span class="cached" title="Playing from cache - zero data"><HardDriveDownload size={12} /> cached</span>{/if}
        </div>
      </div>
      <button class="icon-btn sm" class:liked aria-label={liked ? 'Unlike' : 'Like'} title={liked ? 'Unlike' : 'Like'} onclick={() => player.toggleLike()}>
        <Heart size={17} fill={liked ? 'currentColor' : 'none'} />
      </button>
      <button class="icon-btn sm star" class:fav aria-label={fav ? 'Remove from Favorites' : 'Add to Favorites'} title={fav ? 'Remove from Favorites' : 'Add to Favorites'} onclick={() => player.toggleFavorite(cur)}>
        <Star size={17} fill={fav ? 'currentColor' : 'none'} />
      </button>
      {#if cur.videoId && !cur.videoId.startsWith('radio:')}
        <button class="icon-btn sm" aria-label="Add to playlist" title="Add to playlist" onclick={() => (app.pickFor = [$state.snapshot(cur) as Item])}>
          <ListPlus size={17} />
        </button>
        <button class="icon-btn sm" aria-label="Dislike - never play this song again" title="Dislike - never play this song again" onclick={() => player.toggleBlock(cur)}>
          <ThumbsDown size={16} />
        </button>
      {/if}
    {/if}
  </div>

  <div class="center">
    <div class="controls">
      <button class="icon-btn" aria-label="Previous" title="Previous (Shift+Left)" onclick={() => player.prev()}><SkipBack size={18} fill="currentColor" /></button>
      <button class="play" aria-label={player.playing ? 'Pause' : 'Play'} title={player.playing ? 'Pause (Space)' : 'Play (Space)'} onclick={() => player.toggle()} disabled={!cur}>
        {#if player.loading && cur}<LoaderCircle size={18} class="spin" />
        {:else if player.playing}<Pause size={18} fill="currentColor" />
        {:else}<Play size={18} fill="currentColor" class="nudge" />{/if}
      </button>
      <button class="icon-btn" aria-label="Next" title="Next (Shift+Right)" onclick={() => player.next()}><SkipForward size={18} fill="currentColor" /></button>
    </div>
    <div class="seek">
      <span class="t">{fmtTime(shown)}</span>
      <div class="track" style:--pct="{pct}%" style:--buf="{bufPct}%">
        <input type="range" min="0" max={dur || 1} step="0.5" value={shown} oninput={seekInput} onchange={seekCommit} aria-label="Seek" disabled={!cur} />
      </div>
      <span class="t">{fmtTime(dur)}</span>
    </div>
  </div>

  <div class="right">
    <button class="icon-btn sm" class:active={player.shuffle} aria-label="Shuffle" aria-pressed={player.shuffle} title="Shuffle" onclick={() => (player.shuffle = !player.shuffle)}><Shuffle size={17} /></button>
    <button class="icon-btn sm" class:active={player.repeat !== 'off'} aria-label="Repeat: {player.repeat}" title="Repeat: {player.repeat}" onclick={() => player.cycleRepeat()}>
      {#if player.repeat === 'one'}<Repeat1 size={17} />{:else}<Repeat size={17} />{/if}
    </button>
    <span class="sep" aria-hidden="true"></span>
    <button class="icon-btn sm" aria-label={player.muted ? 'Unmute' : 'Mute'} title="Mute" onclick={() => player.toggleMute()}>
      {#if player.muted || player.volume === 0}<VolumeX size={18} />{:else if player.volume < 0.5}<Volume1 size={18} />{:else}<Volume2 size={18} />{/if}
    </button>
    <div class="track vol" class:xs={extra} style:--pct="{(level / maxL) * 100}%" style:--one="{100 / maxL}%" style:--buf="0%">
      <input type="range" min="0" max={maxL} step="0.01" value={level} oninput={(e) => setLevel(Number((e.target as HTMLInputElement).value), (v) => player.setVolume(v))} aria-label="Volume" title={extra ? 'Volume with Extra Sound boost (Ctrl+Up / Ctrl+Down)' : 'Volume'} />
    </div>
    {#if extra}<span class="vpct" class:over aria-live="off">{Math.round(level * 100)}%</span>{/if}
    {#if snd}
      <button class="icon-btn sm xbtn" class:active={extra} aria-label="Extra Sound" aria-pressed={extra} title={extra ? 'Extra Sound on (boost, EQ, loudness) - click to turn off' : 'Extra Sound: boost up to 300 %, EQ, loudness'} onclick={() => patchSound({ extra: !extra })}>
        <Zap size={17} fill={extra ? 'currentColor' : 'none'} />{#if extra && snd.boost > 1.001}<span class="bbadge">+{Math.round((snd.boost - 1) * 100)}%</span>{/if}
      </button>
      <button class="icon-btn sm" class:active={app.fxOpen || snd.fxOn} aria-label="Sound effects (E)" aria-pressed={app.fxOpen} data-fx-btn title="Sound effects (E)" onclick={() => (app.fxOpen = !app.fxOpen)}><Sparkles size={17} /></button>
    {/if}
    {#if app.settings?.visualizer}
      <button class="icon-btn sm" class:active={app.settings.visualizer.enabled} aria-label="Visualizer" title={app.settings.visualizer.enabled ? 'Hide visualizer' : 'Show visualizer'} onclick={() => app.saveSettings({ visualizer: { ...$state.snapshot(app.settings!.visualizer), enabled: !app.settings!.visualizer.enabled } })}><AudioLines size={18} /></button>
      <button class="icon-btn sm" aria-label="Full-screen visualizer" title="Full-screen visualizer (F)" onclick={() => (app.vizFull = true)}><Maximize size={17} /></button>
    {/if}
    <button class="icon-btn sm" class:active={app.nowPlayingOpen && app.lyricsOnly} aria-label="Lyrics (L)" aria-pressed={app.nowPlayingOpen && app.lyricsOnly} title="Lyrics (L)" onclick={() => app.toggleLyrics()}><MicVocal size={18} /></button>
    <button class="icon-btn sm" class:active={app.queueOpen} aria-label="Queue" title="Queue (Q)" onclick={() => (app.queueOpen = !app.queueOpen)}><ListMusic size={18} /></button>
  </div>
</footer>

<style>
  .bar {
    grid-area: player; display: grid; grid-template-columns: minmax(200px, 1fr) minmax(320px, 1.4fr) minmax(200px, 1fr);
    align-items: center; gap: 16px; padding: 0 18px;
    background: var(--sidebar-bg); border-top: 1px solid var(--border);
  }
  .now { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .art-btn { position: relative; border-radius: 8px; overflow: hidden; }
  .expand { position: absolute; inset: 0; display: grid; place-items: center; background: rgba(0, 0, 0, 0.5); color: #fff; opacity: 0; transition: opacity 0.15s; }
  .art-btn:hover .expand { opacity: 1; }
  .meta { min-width: 0; }
  .title { font-weight: 600; font-size: 13.5px; }
  .sub { font-size: 12px; margin-top: 2px; display: flex; gap: 8px; align-items: center; }
  .cached { display: inline-flex; align-items: center; gap: 3px; color: var(--accent); font-size: 11px; white-space: nowrap; }
  .liked { color: var(--accent); }
  .center { display: grid; gap: 2px; justify-items: center; }
  .controls { display: flex; align-items: center; gap: 14px; }
  .play {
    width: 38px; height: 38px; border-radius: 50%; display: grid; place-items: center;
    background: transparent; color: var(--text); border: 2px solid var(--text);
    transition: transform 0.12s var(--ease), border-color 0.15s, color 0.15s;
  }
  .play:hover { transform: scale(1.06); border-color: var(--accent); color: var(--accent); }
  .play:disabled { opacity: 0.4; transform: none; }
  .play :global(.nudge) { margin-left: 2px; }
  .seek { display: flex; align-items: center; gap: 10px; width: 100%; max-width: 620px; }
  .t { font-size: 11px; color: var(--subtle); width: 40px; text-align: center; font-variant-numeric: tabular-nums; }
  .track { position: relative; flex: 1; height: 14px; display: flex; align-items: center; }
  .track::before {
    content: ''; position: absolute; left: 0; right: 0; height: 3px; border-radius: 2px;
    background: linear-gradient(to right, var(--accent) var(--pct), rgba(255, 255, 255, 0.2) var(--pct), rgba(255, 255, 255, 0.2) var(--buf), rgba(255, 255, 255, 0.08) var(--buf));
    transition: height 0.15s;
  }
  .track:hover::before { height: 5px; }
  .track input { position: relative; width: 100%; margin: 0; appearance: none; background: transparent; height: 14px; cursor: pointer; }
  .track input::-webkit-slider-thumb { appearance: none; width: 12px; height: 12px; border-radius: 50%; background: var(--accent); opacity: 0; transition: opacity 0.15s; }
  .track:hover input::-webkit-slider-thumb { opacity: 1; }
  .right { display: flex; align-items: center; justify-content: flex-end; gap: 6px; }
  .sep { width: 1px; height: 20px; background: var(--border-strong); margin: 0 4px; }
  .vol { flex: none; width: 96px; }
  .vol.xs { width: 118px; }
  .vol.xs::before { background: linear-gradient(to right, var(--text) 0, var(--text) min(var(--pct), var(--one)), var(--accent) min(var(--pct), var(--one)), var(--accent) var(--pct), rgba(255, 255, 255, 0.2) var(--pct)); }
  .vpct { font-size: 11px; width: 34px; text-align: right; color: var(--subtle); font-variant-numeric: tabular-nums; }
  .vpct.over { color: var(--accent); font-weight: 600; }
  .xbtn { position: relative; gap: 3px; }
  .bbadge { font-size: 10px; font-weight: 700; color: var(--accent); }
  .star.fav { color: var(--saffron); }
  :global(.icon-btn.active) { color: var(--accent); }
</style>
