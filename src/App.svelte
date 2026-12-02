<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { api, setLoopback, errText, type AuthStatus, type DownloadItem, type Item } from './lib/api';
  import { app, player, applyAccent } from './lib/state.svelte';
  import { downloads } from './lib/downloads.svelte';
  import Titlebar from './components/Titlebar.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import PlayerBar from './components/PlayerBar.svelte';
  import QueuePanel from './components/QueuePanel.svelte';
  import NowPlaying from './components/NowPlaying.svelte';
  import Toasts from './components/Toasts.svelte';
  import Home from './views/Home.svelte';
  import Search from './views/Search.svelte';
  import Library from './views/Library.svelte';
  import Downloads from './views/Downloads.svelte';
  import SettingsView from './views/Settings.svelte';
  import CollectionView from './views/Collection.svelte';
  import Artist from './views/Artist.svelte';
  import PlaylistPicker from './components/PlaylistPicker.svelte';
  import TrackMenu from './components/TrackMenu.svelte';
  import Tracks from './views/Tracks.svelte';
  import ServerView from './views/Server.svelte';
  import Radio from './views/Radio.svelte';
  import Charts from './views/Charts.svelte';
  import Mix from './views/Mix.svelte';
  import ImportView from './views/Import.svelte';
  import Assistant from './views/Assistant.svelte';
  import { sponsors } from './lib/sponsors.svelte';
  import VizStrip from './components/VizStrip.svelte';
  import Pet from './components/Pet.svelte';
  import VizPicker from './components/VizPicker.svelte';
  import VizFull from './components/VizFull.svelte';
  import { tap } from './lib/viz';
  import FxPanel from './components/FxPanel.svelte';
  import { smartPet, initSmartPet } from './lib/smartpet.svelte';
  import PhonePlayer from './components/PhonePlayer.svelte';
  import { initPhone } from './lib/phone';
  import { bindFx, syncSound, graphNeeded, stepBoost, getSound } from './lib/audiofx';
  import type { SoundSettings } from './lib/api';

  let audioEl: HTMLAudioElement;
  let ready = $state(false);
  let bootError = $state('');
  const vizOn = $derived(!!app.settings?.visualizer?.enabled && !!player.current);

  onMount(() => {
    player.attach(audioEl);
    initPhone();
    initSmartPet();
    void sponsors.init();
    // Extra Sound / FX engine (src/lib/audiofx.ts): it reads and writes settings.sound through this host.
    bindFx({
      get: () => app.settings?.sound,
      set: (s: SoundSettings) => { if (app.settings) app.settings.sound = s; },
      save: (s: SoundSettings) => app.saveSettings({ sound: $state.snapshot(s) as SoundSettings }),
      videoId: () => player.current?.videoId ?? undefined,
      audio: () => audioEl,
    });
    // Visualizer: route audio through the analyser on first play (needs a user gesture; loopback sends ACAO *).
    audioEl.addEventListener('play', () => { if (vizNeeded() || app.vizFull || graphNeeded(getSound()) || petMoodNeeded()) tap(audioEl); });
    const unsubs: Array<() => void> = [];
    (async () => {
      try {
        const b = await api.bootstrap();
        setLoopback(b.base, b.token);
        app.boot = b;
        app.settings = b.settings;
        app.auth = b.auth;
        api.likedIds().then((ids) => { player.liked = Object.fromEntries(ids.map((i) => [i, true])); }).catch(() => {});
        api.favoriteIds().then((ids) => { player.fav = Object.fromEntries(ids.map((i) => [i, true])); }).catch(() => {});
        api.blockedIds().then((ids) => { player.blocked = Object.fromEntries(ids.map((i) => [i, true])); }).catch(() => {});
        api.keepIds().then((ids) => { player.keep = Object.fromEntries(ids.map((i) => [i, true])); }).catch(() => {});
        api.cleanupRemoved().then((r) => (app.removedCount = r.length)).catch(() => {});
        api.unavailableIds().then((ids) => { player.unavailable = Object.fromEntries(ids.map((i) => [i, 'Not available in your region'])); }).catch(() => {});
        player.volume = b.settings.volume ?? 0.8;
        audioEl.volume = player.volume;
        applyAccent(b.settings.accent);
        ready = true;
      } catch (e) {
        bootError = errText(e);
      }
      unsubs.push(await listen<string>('media-control', (e) => {
        const a = e.payload;
        if (a === 'play') player.play();
        else if (a === 'pause') player.pause();
        else if (a === 'toggle') player.toggle();
        else if (a === 'next') player.next();
        else if (a === 'previous') player.prev();
      }));
      unsubs.push(await listen<{ name: string; message: string }>('proxy-switched', (e) => {
        app.toast(e.payload.message, 'info');
        if (app.settings) app.settings.activeProxy = app.settings.proxies.find((p) => p.name === e.payload.name)?.id ?? app.settings.activeProxy;
      }));
      unsubs.push(await listen<{ action: string; tracks?: Item[]; control?: string; playlistId?: string; videoId?: string; on?: boolean }>('ai-action', (e) => {
        const p = e.payload;
        if (p.action === 'play' && p.tracks?.length) player.playList(p.tracks, 0, 'assistant');
        else if ((p.action === 'queue' || p.action === 'queue_next') && p.tracks?.length) player.addToQueue(p.tracks, p.action === 'queue_next');
        else if (p.action === 'control') {
          if (p.control === 'play') player.play();
          else if (p.control === 'pause') player.pause();
          else if (p.control === 'toggle') player.toggle();
          else if (p.control === 'next') player.next();
          else if (p.control === 'previous' || p.control === 'prev') player.prev();
        } else if (p.action === 'playlists-changed') app.playlistsTick++;
        else if ((p.action === 'favorite' || p.action === 'dislike') && p.videoId) {
          const m = p.action === 'favorite' ? 'fav' : 'blocked';
          player[m] = { ...player[m], [p.videoId]: !!p.on };
          app.playlistsTick++;
        }
      }));
      unsubs.push(await listen<string>('playback-error', (e) => app.toast(e.payload, 'error')));
      unsubs.push(await listen<{ videoId: string; message: string; unavailable: boolean }>('playback-failed', (e) => player.failed(e.payload.videoId, e.payload.message, e.payload.unavailable)));
      unsubs.push(await listen<string>('toast', (e) => app.toast(e.payload, 'success')));
      unsubs.push(await listen<string>('auth-error', (e) => app.toast(e.payload, 'error')));
      unsubs.push(await listen<AuthStatus>('auth-changed', (e) => {
        const was = app.auth.signedIn;
        app.auth = e.payload;
        if (e.payload.signedIn) app.toast('Signed in to YouTube Music', 'success');
        // Feeds are per account: drop the cached (e.g. logged-out) pages and refetch Home now.
        if (was !== e.payload.signedIn) { app.pageData.clear(); app.refreshTick++; }
      }));
      unsubs.push(await listen<string>('track-cached', (e) => { player.markCached(e.payload); app.cachedTick++; }));
      unsubs.push(await listen<DownloadItem>('download-progress', (e) => downloads.upsert(e.payload)));
      unsubs.push(await listen<number>('cleanup-done', (e) => {
        const n = e.payload;
        api.cleanupRemoved().then((r) => (app.removedCount = r.length)).catch(() => {});
        if (n > 0) { app.playlistsTick++; app.notice = { text: `Cleanup removed ${n} song${n === 1 ? '' : 's'}`, action: 'Review', go: { name: 'removed' } }; }
      }));
    })();
    return () => unsubs.forEach((u) => u());
  });

  function typing(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable);
  }

  // Tell the backend (AI assistant) what is playing.
  $effect(() => {
    const cur = player.current ?? null, pl = player.playing, n = player.queue.length;
    api.aiNow(cur ? ($state.snapshot(cur) as Item) : null, pl, n).catch(() => {});
  });

  // Extra Sound / FX need the AudioContext even when the visualizer is off.
  const fxNeeded = $derived(!!app.settings?.sound && graphNeeded(app.settings.sound));
  $effect(() => { syncSound(app.settings?.sound); });
  $effect(() => { if ((vizNeeded() || app.vizFull || fxNeeded || petMoodNeeded()) && player.playing) tap(audioEl); });
  // The mood pet listens to the audio too (unless Low resource mode).
  // The Web Audio graph is only created when something reads it (Low resource mode keeps the strip static).
  function vizNeeded() { return !!app.settings?.visualizer?.enabled && !app.settings?.performance?.lowResource; }
  function petMoodNeeded() { const p = app.settings?.pet; return !!p?.enabled && p.moodReactive !== false && !app.settings?.performance?.lowResource; }

  // Back/forward: restore the remembered scroll once the page has rendered; new pages start at the top.
  let mainEl = $state<HTMLElement>();
  $effect(() => {
    const k = JSON.stringify(app.view);
    const want = app.navDir === 'back' ? (app.scrolls[k] ?? 0) : 0;
    const m = mainEl;
    if (!m) return;
    let n = 0, raf = 0;
    const tryIt = () => { m.scrollTop = want; if (Math.abs(m.scrollTop - want) > 2 && n++ < 60) raf = requestAnimationFrame(tryIt); };
    raf = requestAnimationFrame(tryIt);
    return () => cancelAnimationFrame(raf);
  });

  function onMouseUp(e: MouseEvent) {
    if (e.button === 3) { e.preventDefault(); app.back(); }
    else if (e.button === 4) { e.preventDefault(); app.forward(); }
  }

  function onKey(e: KeyboardEvent) {
    if (e.altKey && e.key === 'ArrowLeft') { e.preventDefault(); app.back(); return; }
    if (e.altKey && e.key === 'ArrowRight') { e.preventDefault(); app.forward(); return; }
    if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r')) { e.preventDefault(); app.refreshTick++; return; }
    if (e.key === 'Escape' && app.phone && app.phoneQueue) { app.phoneQueue = false; return; }
    if (e.key === 'Escape' && app.fxOpen) { app.fxOpen = false; return; }
    if (e.key === 'Escape' && app.vizPicker) { app.vizPicker = false; return; }
    if (e.key === 'Escape' && app.vizOnly) { app.vizOnly = false; return; }
    if (e.key === 'F11' || (!typing(e) && !e.ctrlKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === 'f')) { e.preventDefault(); app.vizFull = !app.vizFull; return; }
    if (e.key === 'Escape' && app.vizFull) { app.vizFull = false; return; }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      app.searchFocusTick++;
      return;
    }
    if (e.key === 'Escape') {
      if (app.menu) app.menu = null;
      else if (app.nowPlayingFull) app.nowPlayingFull = false;
      else if (app.nowPlayingOpen) app.nowPlayingOpen = false;
      else if (app.queueOpen) app.queueOpen = false;
      return;
    }
    if (typing(e)) return;
    if (e.code === 'Space') { e.preventDefault(); player.toggle(); }
    else if (e.key === 'ArrowRight' && e.shiftKey) { e.preventDefault(); player.next(); }
    else if (e.key === 'ArrowLeft' && e.shiftKey) { e.preventDefault(); player.prev(); }
    else if (e.key === 'ArrowRight') { e.preventDefault(); player.seek(player.position + 5); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); player.seek(player.position - 5); }
    else if ((e.ctrlKey || e.metaKey) && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { e.preventDefault(); stepBoost(e.key === 'ArrowUp' ? 1 : -1, player.volume, (v) => player.setVolume(v)); }
    else if (e.key.toLowerCase() === 'e' && !e.ctrlKey && !e.altKey && !e.metaKey) app.fxOpen = !app.fxOpen;
    else if (e.key === 'ArrowUp') { e.preventDefault(); player.setVolume(player.volume + 0.05); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); player.setVolume(player.volume - 0.05); }
    else if (e.key.toLowerCase() === 'l' && !e.ctrlKey && e.shiftKey) player.toggleLike();
    else if (e.key.toLowerCase() === 'l' && !e.ctrlKey) app.toggleLyrics();
    else if (e.key.toLowerCase() === 'q' && !e.ctrlKey) { if (app.phone) app.phoneQueue = !app.phoneQueue; else app.queueOpen = !app.queueOpen; }
    else if (e.key.toLowerCase() === 'v' && !e.ctrlKey && vizOn) { if (e.shiftKey) app.cycleVizStyle(); else app.cycleVizSize(); }
  }
</script>

<svelte:window onkeydown={onKey} onmouseup={onMouseUp} />

<!-- svelte-ignore a11y_media_has_caption -->
<audio bind:this={audioEl} preload="auto" crossorigin="anonymous"></audio>

<div class="shell" class:queue={app.queueOpen && !app.vizOnly} class:vizonly={app.vizOnly && vizOn} class:phone={app.phone} inert={app.phone}>
  {#if !(app.vizOnly && vizOn)}<Titlebar /><Sidebar />{/if}
  <div class="mainwrap">
  <main class="main" id="main-scroll" bind:this={mainEl} inert={app.nowPlayingOpen}>
    {#if bootError}
      <div class="empty"><h3>Nava could not start</h3><p>{bootError}</p></div>
    {:else if ready}
      {#key JSON.stringify(app.view)}
       <div class="page-anim" class:back={app.navDir === 'back'}>
        {#if app.view.name === 'home'}<Home />
        {:else if app.view.name === 'search'}<Search q={app.view.q} />
        {:else if app.view.name === 'explore'}<Home feed="explore" />
        {:else if app.view.name === 'charts'}<Charts />
        {:else if app.view.name === 'mix'}<Mix />
        {:else if app.view.name === 'radio'}<Radio />
        {:else if app.view.name === 'library'}<Library />
        {:else if app.view.name === 'favorites' || app.view.name === 'liked' || app.view.name === 'history' || app.view.name === 'local' || app.view.name === 'downloaded' || app.view.name === 'removed' || app.view.name === 'blocked'}<Tracks kind={app.view.name} />
        {:else if app.view.name === 'downloads'}<Downloads />
        {:else if app.view.name === 'import'}<ImportView />
        {:else if app.view.name === 'settings'}<SettingsView section={app.view.section} />
        {:else if app.view.name === 'album'}<CollectionView id={app.view.id} kind="album" />
        {:else if app.view.name === 'playlist'}<CollectionView id={app.view.id} kind="playlist" />
        {:else if app.view.name === 'artist'}<Artist id={app.view.id} />
        {:else if app.view.name === 'localplaylist'}<CollectionView id={app.view.id} kind="local" />
        {:else if app.view.name === 'assistant'}<Assistant />
        {:else if app.view.name === 'server'}<ServerView id={app.view.id} tab={app.view.tab} />
        {/if}
       </div>
      {/key}
      {#if vizOn}<div class="vizpad" aria-hidden="true" style:height="{Math.max(0, Math.min(app.vizPx, 400) - 12)}px"></div>{/if}
    {/if}
  </main>
  {#if vizOn}<VizStrip />{/if}
  {#if smartPet.visible && !app.nowPlayingOpen && !app.phone}<Pet />{/if}
  {#if app.nowPlayingOpen}<NowPlaying />{/if}
  </div>
  {#if app.queueOpen && !(app.vizOnly && vizOn)}<QueuePanel />{/if}
  <PlayerBar />
</div>

<!-- Phone mode is a layout switch only: the shell above (and the <audio> element) stay mounted. -->
{#if app.phone}<PhonePlayer />{/if}
{#if app.pickFor}<PlaylistPicker />{/if}
{#if app.menu}<TrackMenu />{/if}
{#if app.vizFull && app.settings}<VizFull />{/if}
{#if app.vizPicker && app.settings}<VizPicker />{/if}
{#if app.fxOpen && app.settings?.sound}<FxPanel />{/if}
{#if app.notice}
  <div class="notice" role="status">
    <span>{app.notice.text}</span>
    <button class="btn primary sm" onclick={() => { if (app.notice?.go) app.go(app.notice.go); app.notice = null; }}>{app.notice.action}</button>
    <button class="icon-btn sm" aria-label="Dismiss" onclick={() => (app.notice = null)}>×</button>
  </div>
{/if}
<Toasts />

<style>
  .shell {
    display: grid;
    height: 100vh;
    grid-template-columns: var(--sidebar) 1fr;
    grid-template-rows: var(--titlebar) 1fr var(--playerbar);
    grid-template-areas: 'title title' 'side main' 'player player';
    background: var(--bg);
  }
  .shell.queue {
    grid-template-columns: var(--sidebar) 1fr 340px;
    grid-template-areas: 'title title title' 'side main queue' 'player player player';
  }
  .shell.phone { visibility: hidden; pointer-events: none; }
  .mainwrap { grid-area: main; position: relative; min-height: 0; min-width: 0; display: grid; }
  .main { overflow-y: auto; overflow-x: hidden; position: relative; min-height: 0; }
  .vizpad { height: 96px; flex: none; }
  .shell.vizonly { grid-template-columns: 1fr; grid-template-rows: 1fr var(--playerbar); grid-template-areas: 'main' 'player'; }
  .page-anim { animation: page-in 0.2s var(--ease) both; }
  .page-anim.back { animation-name: page-back; }
  @keyframes page-in { from { opacity: 0; transform: translateX(14px); } to { opacity: 1; transform: none; } }
  @keyframes page-back { from { opacity: 0; transform: translateX(-14px); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) { .page-anim { animation: none; } }
  .notice {
    position: fixed; z-index: 80; bottom: calc(var(--playerbar) + 16px); left: 50%; transform: translateX(-50%);
    display: flex; align-items: center; gap: 12px; padding: 10px 10px 10px 18px; border-radius: 14px;
    background: var(--surface); border: 1px solid var(--border-strong); box-shadow: 0 16px 40px rgba(0,0,0,.5); font-size: 13.5px;
    animation: fade-in 0.2s var(--ease);
  }
</style>
