<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Heart, Volume2, Volume1, VolumeX, ListMusic, Maximize2, LoaderCircle, HardDriveDownload } from '@lucide/svelte';
  import { fmtTime, artistsText } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Art from './Art.svelte';

  let dragging = $state(false);
  let dragPos = $state(0);
  const cur = $derived(player.current);
  const dur = $derived(player.duration || cur?.duration || 0);
  const shown = $derived(dragging ? dragPos : player.position);
  const pct = $derived(dur ? Math.min(100, (shown / dur) * 100) : 0);
  const bufPct = $derived(dur ? Math.min(100, (player.buffered / dur) * 100) : 0);
  const liked = $derived(cur?.videoId ? !!player.liked[cur.videoId] : false);

  function seekInput(e: Event) { dragging = true; dragPos = Number((e.target as HTMLInputElement).value); }
  function seekCommit(e: Event) { player.seek(Number((e.target as HTMLInputElement).value)); dragging = false; }
</script>

<footer class="bar">
  <div class="now">
    {#if cur}
      <button class="art-btn" title="Now playing" aria-label="Open now playing" onclick={() => (app.nowPlayingOpen = true)}>
        <Art src={cur.thumbnail} size={56} radius={8} />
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
    {/if}
  </div>

  <div class="center">
    <div class="controls">
      <button class="icon-btn sm" class:active={player.shuffle} aria-label="Shuffle" title="Shuffle" onclick={() => (player.shuffle = !player.shuffle)}><Shuffle size={17} /></button>
      <button class="icon-btn" aria-label="Previous" title="Previous (Shift+Left)" onclick={() => player.prev()}><SkipBack size={20} fill="currentColor" /></button>
      <button class="play" aria-label={player.playing ? 'Pause' : 'Play'} title={player.playing ? 'Pause (Space)' : 'Play (Space)'} onclick={() => player.toggle()} disabled={!cur}>
        {#if player.loading && cur}<LoaderCircle size={22} class="spin" />
        {:else if player.playing}<Pause size={22} fill="currentColor" />
        {:else}<Play size={22} fill="currentColor" />{/if}
      </button>
      <button class="icon-btn" aria-label="Next" title="Next (Shift+Right)" onclick={() => player.next()}><SkipForward size={20} fill="currentColor" /></button>
      <button class="icon-btn sm" class:active={player.repeat !== 'off'} aria-label="Repeat: {player.repeat}" title="Repeat: {player.repeat}" onclick={() => player.cycleRepeat()}>
        {#if player.repeat === 'one'}<Repeat1 size={17} />{:else}<Repeat size={17} />{/if}
      </button>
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
    <button class="icon-btn sm" aria-label={player.muted ? 'Unmute' : 'Mute'} title="Mute" onclick={() => player.toggleMute()}>
      {#if player.muted || player.volume === 0}<VolumeX size={18} />{:else if player.volume < 0.5}<Volume1 size={18} />{:else}<Volume2 size={18} />{/if}
    </button>
    <div class="track vol" style:--pct="{(player.muted ? 0 : player.volume) * 100}%" style:--buf="0%">
      <input type="range" min="0" max="1" step="0.01" value={player.muted ? 0 : player.volume} oninput={(e) => player.setVolume(Number((e.target as HTMLInputElement).value))} aria-label="Volume" />
    </div>
    <button class="icon-btn sm" class:active={app.queueOpen} aria-label="Queue" title="Queue (Q)" onclick={() => (app.queueOpen = !app.queueOpen)}><ListMusic size={18} /></button>
  </div>
</footer>

<style>
  .bar {
    grid-area: player; display: grid; grid-template-columns: minmax(200px, 1fr) minmax(320px, 1.4fr) minmax(200px, 1fr);
    align-items: center; gap: 16px; padding: 0 18px;
    background: rgba(15, 14, 28, 0.92); border-top: 1px solid var(--border);
    backdrop-filter: blur(20px);
  }
  .now { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .art-btn { position: relative; border-radius: 8px; overflow: hidden; }
  .expand { position: absolute; inset: 0; display: grid; place-items: center; background: rgba(0, 0, 0, 0.5); color: #fff; opacity: 0; transition: opacity 0.15s; }
  .art-btn:hover .expand { opacity: 1; }
  .meta { min-width: 0; }
  .title { font-weight: 600; font-size: 14px; }
  .sub { font-size: 12.5px; margin-top: 3px; display: flex; gap: 8px; align-items: center; }
  .cached { display: inline-flex; align-items: center; gap: 3px; color: var(--turquoise); font-size: 11px; white-space: nowrap; }
  .liked { color: var(--accent); }
  .center { display: grid; gap: 4px; justify-items: center; }
  .controls { display: flex; align-items: center; gap: 10px; }
  .play {
    width: 42px; height: 42px; border-radius: 50%; display: grid; place-items: center;
    background: var(--text); color: var(--bg); transition: transform 0.12s var(--ease);
  }
  .play:hover { transform: scale(1.06); }
  .play:disabled { opacity: 0.5; transform: none; }
  .seek { display: flex; align-items: center; gap: 10px; width: 100%; max-width: 620px; }
  .t { font-size: 11.5px; color: var(--muted); width: 40px; text-align: center; font-variant-numeric: tabular-nums; }
  .track { position: relative; flex: 1; height: 16px; display: flex; align-items: center; }
  .track::before {
    content: ''; position: absolute; left: 0; right: 0; height: 4px; border-radius: 2px;
    background: linear-gradient(to right, var(--accent) var(--pct), rgba(255, 255, 255, 0.22) var(--pct), rgba(255, 255, 255, 0.22) var(--buf), rgba(255, 255, 255, 0.1) var(--buf));
  }
  .track input { position: relative; width: 100%; margin: 0; appearance: none; background: transparent; height: 16px; cursor: pointer; }
  .track input::-webkit-slider-thumb { appearance: none; width: 12px; height: 12px; border-radius: 50%; background: #fff; opacity: 0; transition: opacity 0.15s; }
  .track:hover input::-webkit-slider-thumb { opacity: 1; }
  .right { display: flex; align-items: center; justify-content: flex-end; gap: 8px; }
  .vol { flex: none; width: 110px; }
</style>
