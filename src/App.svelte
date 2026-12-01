<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { api, setLoopback, errText, type AuthStatus, type DownloadItem } from './lib/api';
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

  let audioEl: HTMLAudioElement;
  let ready = $state(false);
  let bootError = $state('');

  onMount(() => {
    player.attach(audioEl);
    const unsubs: Array<() => void> = [];
    (async () => {
      try {
        const b = await api.bootstrap();
        setLoopback(b.base, b.token);
        app.boot = b;
        app.settings = b.settings;
        app.auth = b.auth;
        api.likedIds().then((ids) => { player.liked = Object.fromEntries(ids.map((i) => [i, true])); }).catch(() => {});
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
      unsubs.push(await listen<string>('playback-error', (e) => app.toast(e.payload, 'error')));
      unsubs.push(await listen<string>('toast', (e) => app.toast(e.payload, 'success')));
      unsubs.push(await listen<string>('auth-error', (e) => app.toast(e.payload, 'error')));
      unsubs.push(await listen<AuthStatus>('auth-changed', (e) => {
        app.auth = e.payload;
        if (e.payload.signedIn) app.toast('Signed in to YouTube Music', 'success');
      }));
      unsubs.push(await listen<string>('track-cached', (e) => { player.markCached(e.payload); app.cachedTick++; }));
      unsubs.push(await listen<DownloadItem>('download-progress', (e) => downloads.upsert(e.payload)));
    })();
    return () => unsubs.forEach((u) => u());
  });

  function typing(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable);
  }

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      app.go({ name: 'search' });
      app.searchFocusTick++;
      return;
    }
    if (e.key === 'Escape') {
      if (app.nowPlayingOpen) app.nowPlayingOpen = false;
      else if (app.queueOpen) app.queueOpen = false;
      return;
    }
    if (typing(e)) return;
    if (e.code === 'Space') { e.preventDefault(); player.toggle(); }
    else if (e.key === 'ArrowRight' && e.shiftKey) { e.preventDefault(); player.next(); }
    else if (e.key === 'ArrowLeft' && e.shiftKey) { e.preventDefault(); player.prev(); }
    else if (e.key === 'ArrowRight') { e.preventDefault(); player.seek(player.position + 5); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); player.seek(player.position - 5); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); player.setVolume(player.volume + 0.05); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); player.setVolume(player.volume - 0.05); }
    else if (e.key.toLowerCase() === 'l' && !e.ctrlKey) player.toggleLike();
    else if (e.key.toLowerCase() === 'q' && !e.ctrlKey) app.queueOpen = !app.queueOpen;
  }
</script>

<svelte:window onkeydown={onKey} />

<!-- svelte-ignore a11y_media_has_caption -->
<audio bind:this={audioEl} preload="auto"></audio>

<div class="shell" class:queue={app.queueOpen}>
  <Titlebar />
  <Sidebar />
  <main class="main" id="main-scroll">
    {#if bootError}
      <div class="empty"><h3>Nava could not start</h3><p>{bootError}</p></div>
    {:else if ready}
      {#key JSON.stringify(app.view)}
        {#if app.view.name === 'home'}<Home />
        {:else if app.view.name === 'search'}<Search q={app.view.q} />
        {:else if app.view.name === 'library'}<Library />
        {:else if app.view.name === 'downloads'}<Downloads />
        {:else if app.view.name === 'settings'}<SettingsView />
        {:else if app.view.name === 'album'}<CollectionView id={app.view.id} kind="album" />
        {:else if app.view.name === 'playlist'}<CollectionView id={app.view.id} kind="playlist" />
        {:else if app.view.name === 'artist'}<Artist id={app.view.id} />
        {:else if app.view.name === 'localplaylist'}<CollectionView id={app.view.id} kind="local" />
        {/if}
      {/key}
    {/if}
  </main>
  {#if app.queueOpen}<QueuePanel />{/if}
  <PlayerBar />
</div>

{#if app.nowPlayingOpen}<NowPlaying />{/if}
{#if app.pickFor}<PlaylistPicker />{/if}
<Toasts />

<style>
  .shell {
    display: grid;
    height: 100vh;
    grid-template-columns: var(--sidebar) 1fr;
    grid-template-rows: var(--titlebar) 1fr var(--playerbar);
    grid-template-areas: 'title title' 'side main' 'player player';
    background: radial-gradient(1200px 600px at 70% -10%, rgba(255, 61, 110, 0.07), transparent 60%), var(--bg);
  }
  .shell.queue {
    grid-template-columns: var(--sidebar) 1fr 340px;
    grid-template-areas: 'title title title' 'side main queue' 'player player player';
  }
  .main { grid-area: main; overflow-y: auto; overflow-x: hidden; position: relative; }
</style>
