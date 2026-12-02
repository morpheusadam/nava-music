<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Heart, Star, Volume2, Volume1, VolumeX, ListMusic, LoaderCircle, Minus, X, Pin, PinOff, Monitor, ChevronDown, Trash2, HardDriveDownload, Music, ListPlus, ThumbsDown } from '@lucide/svelte';
  import { artistsText, fmtTime, img, type Item } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import { levelOf, setLevel } from '../lib/audiofx';
  import { exitPhone, togglePhonePin } from '../lib/phone';
  import Art from './Art.svelte';
  import Pet from './Pet.svelte';
  import { smartPet } from '../lib/smartpet.svelte';

  const win = getCurrentWindow();
  let dragging = $state(false);
  let dragPos = $state(0);
  let listEl = $state<HTMLDivElement>();
  const cur = $derived(player.current);
  const dur = $derived(player.duration || cur?.duration || 0);
  const shown = $derived(dragging ? dragPos : player.position);
  const pct = $derived(dur ? Math.min(100, (shown / dur) * 100) : 0);
  const bufPct = $derived(dur ? Math.min(100, (player.buffered / dur) * 100) : 0);
  const liked = $derived(cur?.videoId ? !!player.liked[cur.videoId] : false);
  const fav = $derived(cur?.videoId ? !!player.fav[cur.videoId] : false);
  const canRate = $derived(!!cur?.videoId && !cur.videoId.startsWith('radio:'));
  const snd = $derived(app.settings?.sound);
  const maxL = $derived(snd?.extra ? 3 : 1);
  const level = $derived(player.muted ? 0 : levelOf(player.volume, snd));
  const upNext = $derived(Math.max(0, player.queue.length - player.index - 1));

  function seekInput(e: Event) { dragging = true; dragPos = Number((e.target as HTMLInputElement).value); }
  function seekCommit(e: Event) { player.seek(Number((e.target as HTMLInputElement).value)); dragging = false; }

  // The Up next sheet scrolls to the playing song when it opens.
  $effect(() => {
    if (!app.phoneQueue || !listEl) return;
    const el = listEl.querySelector<HTMLElement>('.row.cur');
    if (el) listEl.scrollTop = Math.max(0, el.offsetTop - 12);
  });
</script>

<section class="phone" aria-label="Phone player">
  {#if cur?.thumbnail}<div class="bg" style:background-image="url('{img(cur.thumbnail)}')" aria-hidden="true"></div>{/if}
  <div class="veil" aria-hidden="true"></div>

  <header class="top" data-tauri-drag-region>
    <button class="icon-btn sm" aria-label="Back to desktop layout" title="Desktop mode" onclick={() => exitPhone()}><Monitor size={17} /></button>
    <span class="label" data-tauri-drag-region>{app.phoneQueue ? 'Up next' : 'Now playing'}</span>
    <button class="icon-btn sm" class:active={app.phonePin} aria-label={app.phonePin ? 'Unpin: stop keeping on top' : 'Pin: keep on top'} aria-pressed={app.phonePin} title={app.phonePin ? 'Always on top: on' : 'Always on top'} onclick={() => togglePhonePin()}>
      {#if app.phonePin}<PinOff size={16} />{:else}<Pin size={16} />{/if}
    </button>
    <button class="icon-btn sm" aria-label="Minimize" title="Minimize" onclick={() => win.minimize()}><Minus size={17} /></button>
    <button class="icon-btn sm close" aria-label="Close" title="Close" onclick={() => win.close()}><X size={17} /></button>
  </header>

  <div class="body">
    <div class="art" role="presentation" oncontextmenu={(e) => cur && app.openMenu(e, cur)}>
      {#if smartPet.visible}<Pet compact />{/if}
      {#key cur?.videoId}
        <div class="cover"><Art src={cur?.thumbnail} size="min(86vw, 44vh)" radius={22} /></div>
      {/key}
    </div>

    <div class="info">
      <div class="meta">
        {#if cur}
          <div class="title ellipsis" title={cur.title}>{cur.title}</div>
          <div class="artist ellipsis" title={artistsText(cur)}>
            {artistsText(cur)}
            {#if cur.cached}<span class="cached" title="Playing from cache"><HardDriveDownload size={12} /></span>{/if}
          </div>
        {:else}
          <div class="title">Nothing playing</div>
          <div class="artist">Open the desktop layout to pick music</div>
        {/if}
      </div>
      <button class="icon-btn like" class:on={liked} aria-label={liked ? 'Unlike' : 'Like'} aria-pressed={liked} title={liked ? 'Unlike' : 'Like'} disabled={!cur} onclick={() => player.toggleLike()}>
        <Heart size={24} fill={liked ? 'currentColor' : 'none'} />
      </button>
    </div>

    <div class="seek">
      <div class="track" style:--pct="{pct}%" style:--buf="{bufPct}%">
        <input type="range" min="0" max={dur || 1} step="0.5" value={shown} oninput={seekInput} onchange={seekCommit} aria-label="Seek" disabled={!cur} />
      </div>
      <div class="times"><span>{fmtTime(shown)}</span><span>{fmtTime(dur)}</span></div>
    </div>

    <div class="controls">
      <button class="icon-btn" class:active={player.shuffle} aria-label="Shuffle" aria-pressed={player.shuffle} title="Shuffle" onclick={() => (player.shuffle = !player.shuffle)}><Shuffle size={20} /></button>
      <button class="icon-btn big" aria-label="Previous" title="Previous" onclick={() => player.prev()}><SkipBack size={28} fill="currentColor" /></button>
      <button class="play" aria-label={player.playing ? 'Pause' : 'Play'} title={player.playing ? 'Pause' : 'Play'} onclick={() => player.toggle()} disabled={!cur}>
        {#if player.loading && cur}<LoaderCircle size={30} class="spin" />
        {:else if player.playing}<Pause size={30} fill="currentColor" />
        {:else}<Play size={30} fill="currentColor" class="nudge" />{/if}
      </button>
      <button class="icon-btn big" aria-label="Next" title="Next" onclick={() => player.next()}><SkipForward size={28} fill="currentColor" /></button>
      <button class="icon-btn" class:active={player.repeat !== 'off'} aria-label="Repeat: {player.repeat}" title="Repeat: {player.repeat}" onclick={() => player.cycleRepeat()}>
        {#if player.repeat === 'one'}<Repeat1 size={20} />{:else}<Repeat size={20} />{/if}
      </button>
    </div>

    <div class="foot">
      <button class="icon-btn sm" aria-label={player.muted ? 'Unmute' : 'Mute'} title="Mute" onclick={() => player.toggleMute()}>
        {#if player.muted || player.volume === 0}<VolumeX size={18} />{:else if player.volume < 0.5}<Volume1 size={18} />{:else}<Volume2 size={18} />{/if}
      </button>
      <div class="track vol" style:--pct="{(level / maxL) * 100}%" style:--buf="0%">
        <input type="range" min="0" max={maxL} step="0.01" value={level} oninput={(e) => setLevel(Number((e.target as HTMLInputElement).value), (v) => player.setVolume(v))} aria-label="Volume" />
      </div>
      <button class="icon-btn sm" aria-label="Add to playlist" title="Add to playlist" disabled={!canRate} onclick={() => cur && (app.pickFor = [$state.snapshot(cur) as Item])}>
        <ListPlus size={19} />
      </button>
      <button class="icon-btn sm" aria-label="Dislike - never play this song again" title="Dislike - never play this song again" disabled={!canRate} onclick={() => cur && player.toggleBlock(cur)}>
        <ThumbsDown size={17} />
      </button>
      <button class="icon-btn sm star" class:fav aria-label={fav ? 'Remove from Favorites' : 'Add to Favorites'} aria-pressed={fav} title={fav ? 'Remove from Favorites' : 'Add to Favorites'} disabled={!canRate} onclick={() => cur && player.toggleFavorite(cur)}>
        <Star size={18} fill={fav ? 'currentColor' : 'none'} />
      </button>
      <button class="queue-btn" class:active={app.phoneQueue} aria-label="Up next" aria-expanded={app.phoneQueue} onclick={() => (app.phoneQueue = !app.phoneQueue)}>
        <ListMusic size={17} /><span>Up next{upNext ? ` (${upNext})` : ''}</span>
      </button>
    </div>
  </div>

  {#if app.phoneQueue}
    <button class="scrim" aria-label="Close queue" onclick={() => (app.phoneQueue = false)}></button>
    <div class="sheet" role="dialog" aria-label="Up next">
      <div class="grab"><button aria-label="Close queue" onclick={() => (app.phoneQueue = false)}><ChevronDown size={22} /></button></div>
      <div class="sh-head"><h3>Up next</h3><span>{player.queue.length} tracks</span></div>
      {#if !player.queue.length}
        <div class="none"><Music size={26} /><p>Nothing queued yet.</p></div>
      {:else}
        <div class="list" bind:this={listEl}>
          {#each player.queue as t, i (t.videoId + ':' + i)}
            <div class="row" class:cur={i === player.index} class:past={i < player.index} role="button" tabindex="0"
              onclick={() => player.playAt(i)} onkeydown={(e) => { if (e.key === 'Enter') player.playAt(i); }}
              oncontextmenu={(e) => app.openMenu(e, t, i !== player.index ? { onRemove: () => player.removeAt(i), removeLabel: 'Remove from queue' } : {})}>
              <Art src={t.thumbnail} size={42} radius={8} />
              <div class="rmeta">
                <div class="rtitle ellipsis">{t.title}</div>
                <div class="rsub ellipsis">{artistsText(t)}</div>
              </div>
              <span class="dur">{t.duration ? fmtTime(t.duration) : ''}</span>
              {#if i !== player.index}
                <button class="icon-btn sm rm" aria-label="Remove from queue" title="Remove" onclick={(e) => { e.stopPropagation(); player.removeAt(i); }}><Trash2 size={15} /></button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .phone {
    position: fixed; inset: 0; z-index: 60; overflow: hidden;
    display: flex; flex-direction: column; background: var(--bg);
    animation: ph-in 0.25s var(--ease) both;
  }
  .bg { position: absolute; inset: -40px; background-size: cover; background-position: center; filter: blur(46px) saturate(1.25); opacity: 0.5; transform: scale(1.1); }
  .veil { position: absolute; inset: 0; background: linear-gradient(180deg, rgba(22, 23, 27, 0.35) 0%, rgba(22, 23, 27, 0.78) 55%, var(--bg) 100%); }
  .top { position: relative; z-index: 2; display: flex; align-items: center; gap: 4px; height: 46px; padding: 0 8px; flex: none; }
  .label { flex: 1; text-align: center; font-size: 12px; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); }
  .top .close:hover { background: #e81123; color: #fff; }
  .body { position: relative; z-index: 1; flex: 1; min-height: 0; display: flex; flex-direction: column; padding: 4px 24px 18px; gap: 14px; }

  .art { position: relative; flex: 1; min-height: 0; display: grid; place-items: center; }
  .cover { border-radius: 22px; box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55), 0 0 0 1px var(--border); animation: cover-in 0.35s var(--ease) both; }
  .cover :global(.art) { max-width: 100%; }

  .info { display: flex; align-items: center; gap: 10px; flex: none; }
  .meta { flex: 1; min-width: 0; }
  .title { font-family: var(--font-display); font-weight: 700; font-size: 21px; line-height: 1.2; }
  .artist { margin-top: 3px; font-size: 14px; color: var(--muted); display: flex; align-items: center; gap: 6px; }
  .cached { color: var(--accent); display: inline-grid; }
  .like { width: 44px; height: 44px; flex: none; }
  .like.on { color: var(--accent); }

  .seek { flex: none; }
  .times { display: flex; justify-content: space-between; margin-top: 2px; font-size: 11.5px; color: var(--subtle); font-variant-numeric: tabular-nums; }
  .track { position: relative; flex: 1; height: 20px; display: flex; align-items: center; }
  .track::before {
    content: ''; position: absolute; left: 0; right: 0; height: 4px; border-radius: 2px;
    background: linear-gradient(to right, var(--accent) var(--pct), rgba(255, 255, 255, 0.22) var(--pct), rgba(255, 255, 255, 0.22) var(--buf), rgba(255, 255, 255, 0.1) var(--buf));
    transition: height 0.15s;
  }
  .track:hover::before { height: 6px; }
  .track input { position: relative; width: 100%; margin: 0; appearance: none; background: transparent; height: 20px; cursor: pointer; }
  .track input::-webkit-slider-thumb { appearance: none; width: 14px; height: 14px; border-radius: 50%; background: var(--text); box-shadow: 0 1px 6px rgba(0, 0, 0, 0.5); }
  .track input:disabled { cursor: default; }

  .controls { flex: none; display: flex; align-items: center; justify-content: space-between; }
  .controls .icon-btn { width: 42px; height: 42px; }
  .controls .icon-btn.big { width: 52px; height: 52px; color: var(--text); }
  .play {
    width: 72px; height: 72px; border-radius: 50%; display: grid; place-items: center; flex: none;
    background: var(--accent); color: var(--on-accent); box-shadow: 0 10px 28px var(--accent-soft);
    transition: transform 0.12s var(--ease), filter 0.15s;
  }
  .play:hover { filter: brightness(1.08); transform: scale(1.04); }
  .play:active { transform: scale(0.95); }
  .play:disabled { opacity: 0.4; transform: none; }
  .play :global(.nudge) { margin-left: 3px; }

  .foot { flex: none; display: flex; align-items: center; gap: 2px; }
  .vol { height: 20px; }
  .star.fav { color: var(--saffron); }
  .queue-btn {
    display: inline-flex; align-items: center; gap: 7px; height: 34px; padding: 0 13px; margin-inline-start: 4px; border-radius: 999px; flex: none;
    background: var(--surface-2); border: 1px solid var(--border); font-size: 12.5px; font-weight: 600; color: var(--muted);
    transition: background 0.15s, color 0.15s;
  }
  .queue-btn:hover { background: var(--elevated); color: var(--text); }
  .queue-btn.active { color: var(--accent); background: var(--accent-soft); border-color: transparent; }
  .icon-btn:disabled { opacity: 0.35; pointer-events: none; }

  .scrim { position: absolute; inset: 0; z-index: 3; background: rgba(0, 0, 0, 0.5); animation: fade-in 0.2s var(--ease) both; cursor: default; }
  .sheet {
    position: absolute; z-index: 4; left: 0; right: 0; bottom: 0; height: 72%;
    display: flex; flex-direction: column; background: var(--surface); border-radius: 22px 22px 0 0;
    border-top: 1px solid var(--border-strong); box-shadow: 0 -18px 50px rgba(0, 0, 0, 0.5);
    animation: sheet-in 0.28s var(--ease) both;
  }
  .grab { display: grid; place-items: center; height: 30px; flex: none; }
  .grab button { color: var(--muted); display: grid; place-items: center; width: 60px; height: 30px; }
  .grab button:hover { color: var(--text); }
  .sh-head { display: flex; align-items: baseline; gap: 10px; padding: 0 20px 8px; flex: none; }
  .sh-head h3 { margin: 0; font-size: 17px; flex: 1; }
  .sh-head span { font-size: 12px; color: var(--subtle); }
  .list { flex: 1; min-height: 0; overflow-y: auto; padding: 0 10px 14px; display: grid; gap: 2px; align-content: start; position: relative; }
  .row { display: flex; align-items: center; gap: 11px; padding: 7px 10px; border-radius: 12px; cursor: pointer; }
  .row:hover { background: rgba(255, 255, 255, 0.05); }
  .row.cur { background: var(--accent-soft); }
  .row.cur .rtitle { color: var(--accent); }
  .row.past { opacity: 0.55; }
  .rmeta { flex: 1; min-width: 0; }
  .rtitle { font-size: 13.5px; font-weight: 600; }
  .rsub { font-size: 12px; color: var(--muted); margin-top: 1px; }
  .dur { font-size: 11.5px; color: var(--subtle); font-variant-numeric: tabular-nums; }
  .rm { opacity: 0; }
  .row:hover .rm, .row:focus-within .rm { opacity: 1; }
  .none { flex: 1; display: grid; place-content: center; justify-items: center; gap: 6px; color: var(--subtle); }

  @keyframes ph-in { from { opacity: 0; } to { opacity: 1; } }
  @keyframes cover-in { from { opacity: 0; transform: scale(0.94); } to { opacity: 1; transform: none; } }
  @keyframes sheet-in { from { transform: translateY(100%); } to { transform: none; } }
  @media (max-width: 350px) { .queue-btn span { display: none; } .queue-btn { padding: 0 10px; } }
  @media (max-height: 640px) { .title { font-size: 18px; } .body { gap: 10px; padding-bottom: 12px; } .play { width: 62px; height: 62px; } }
  @media (prefers-reduced-motion: reduce) { .phone, .cover, .sheet, .scrim { animation: none; } }
</style>
