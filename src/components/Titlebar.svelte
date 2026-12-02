<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Minus, Square, Copy, X, ChevronLeft, ChevronRight, Search, Globe, Download, Smartphone, Settings, UserRound, Bell } from '@lucide/svelte';
  import { app } from '../lib/state.svelte';
  import logo from '../assets/logo.png';
  import { downloads } from '../lib/downloads.svelte';
  import { api, errText } from '../lib/api';
  import { enterPhone } from '../lib/phone';

  const win = getCurrentWindow();
  let maximized = $state(false);
  let q = $state('');
  let input = $state<HTMLInputElement>();

  $effect(() => {
    let un: (() => void) | undefined;
    win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    win.onResized(async () => { maximized = await win.isMaximized().catch(() => false); }).then((u) => (un = u));
    return () => un?.();
  });
  $effect(() => { if (app.searchFocusTick && app.view.name !== 'search') { input?.focus(); input?.select(); } });

  const proxyName = $derived(app.settings?.proxies.find((p) => p.id === app.settings?.activeProxy)?.name ?? 'Direct');
  const is = (n: string) => app.view.name === n && !app.nowPlayingOpen;

  function search(e: SubmitEvent) {
    e.preventDefault();
    const t = q.trim();
    app.go({ name: 'search', q: t || undefined });
    q = '';
    input?.blur();
  }
  async function webMode() {
    try { await api.openWebMode(); } catch (e) { app.toast(errText(e), 'error'); }
  }
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <img class="logo" src={logo} alt="" width="22" height="22" draggable="false" data-tauri-drag-region /><span class="wordmark" data-tauri-drag-region>Nava</span>
    <button class="icon-btn sm phone-btn" aria-label="Phone mode" title="Phone mode" onclick={() => enterPhone()}><Smartphone size={16} /></button>
  </div>
  <nav class="nav" aria-label="Navigation and search" data-tauri-drag-region>
    <button class="icon-btn sm hist" aria-label="Back" title="Back (Alt+Left)" disabled={!app.history.length && !app.nowPlayingOpen} onclick={() => app.back()}><ChevronLeft size={18} /></button>
    <button class="icon-btn sm hist" aria-label="Forward" title="Forward (Alt+Right)" disabled={!app.fwd.length} onclick={() => app.forward()}><ChevronRight size={18} /></button>
    <form class="search" class:on={is('search')} role="search" onsubmit={search}>
      <Search size={16} />
      <input bind:this={input} bind:value={q} placeholder="Search songs, artists, albums, podcasts" aria-label="Search" spellcheck="false" />
      <kbd>Ctrl F</kbd>
    </form>
  </nav>
  <div class="tools" data-tauri-drag-region>
    <button class="proxy" title="Active proxy - click to manage" onclick={() => app.go({ name: 'settings', section: 'network' })}><span class="dot"></span>{proxyName}</button>
    <button class="icon-btn sm" aria-label="Web mode" title="Web mode: music.youtube.com with ad blocking" onclick={webMode}><Globe size={18} /></button>
    <button class="icon-btn sm rel" class:on={is('downloads')} aria-label="Downloads" title="Downloads" onclick={() => app.go({ name: 'downloads' })}>
      <Download size={18} />{#if downloads.active > 0}<span class="badge">{downloads.active}</span>{/if}
    </button>
    <button class="icon-btn sm rel" class:on={is('removed')} aria-label="Notifications" title={app.removedCount ? `${app.removedCount} songs removed by Smart cleanup - restore with one click` : 'No notifications'}
      onclick={() => { if (app.removedCount) app.go({ name: 'removed' }); else app.toast('No notifications', 'info'); }}>
      <Bell size={18} />{#if app.removedCount > 0}<span class="badge dotted"></span>{/if}
    </button>
    <button class="icon-btn sm" class:on={is('settings')} aria-label="Settings" title="Settings" onclick={() => app.go({ name: 'settings' })}><Settings size={18} /></button>
    <button class="avatar" class:in={app.auth.signedIn} aria-label={app.auth.signedIn ? 'Account (signed in)' : 'Sign in with Google'}
      title={app.auth.signedIn ? `Signed in (${app.auth.method === 'oauth' ? 'Google' : 'browser session'})` : 'Sign in with Google'}
      onclick={() => { app.focusAccount = true; app.go({ name: 'settings', section: 'account' }); }}>
      <UserRound size={16} />
    </button>
  </div>
  <div class="controls">
    <button aria-label="Minimize" title="Minimize" onclick={() => win.minimize()}><Minus size={16} /></button>
    <button aria-label={maximized ? 'Restore' : 'Maximize'} title={maximized ? 'Restore' : 'Maximize'} onclick={() => win.toggleMaximize()}>
      {#if maximized}<Copy size={13} />{:else}<Square size={13} />{/if}
    </button>
    <button class="close" aria-label="Close" title="Close" onclick={() => win.close()}><X size={17} /></button>
  </div>
</header>

<style>
  .titlebar {
    grid-area: title;
    display: flex; align-items: center; gap: 12px;
    height: var(--titlebar);
    background: var(--bg);
    border-bottom: 1px solid var(--border);
  }
  .brand { display: flex; align-items: center; gap: 9px; width: var(--sidebar); height: 100%; padding-inline-start: 20px; flex: none; background: var(--sidebar-bg); border-inline-end: 1px solid var(--border); transition: width 0.2s var(--ease); overflow: hidden; }
  .logo { width: 22px; height: 22px; border-radius: 6px; flex: none; }
  .phone-btn { flex: none; margin-inline-start: 2px; }
  .wordmark { font-family: var(--font-display); font-weight: 800; font-size: 20px; letter-spacing: -0.01em; color: var(--text); }
  .nav { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; height: 100%; padding-inline-start: 12px; }
  .hist { background: var(--surface); border-radius: 50%; }
  .hist:disabled { opacity: 0.35; pointer-events: none; }
  .search {
    margin-inline-start: 8px; flex: 1; max-width: 560px; min-width: 160px; height: 38px;
    display: flex; align-items: center; gap: 10px; padding: 0 14px; border-radius: 10px;
    background: var(--surface); border: 1px solid var(--border); color: var(--subtle);
    transition: border-color 0.15s, box-shadow 0.15s;
  }
  .search:focus-within, .search.on { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
  .search input { flex: 1; min-width: 0; background: none; border: 0; outline: 0; color: var(--text); font-size: 13.5px; }
  .search input::placeholder { color: var(--subtle); }
  kbd { font: 600 10.5px var(--font); color: var(--subtle); border: 1px solid var(--border); border-radius: 5px; padding: 1px 5px; }
  .tools { display: flex; align-items: center; gap: 4px; height: 100%; }
  .tools .on { color: var(--accent); background: var(--accent-soft); }
  .rel { position: relative; }
  .badge {
    position: absolute; top: 0; right: 0; min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px;
    background: var(--accent); color: var(--on-accent); font-size: 10px; font-weight: 700; display: grid; place-items: center;
  }
  .badge.dotted { min-width: 8px; width: 8px; height: 8px; padding: 0; top: 6px; right: 7px; box-shadow: 0 0 0 2px var(--bg); }
  .proxy {
    display: inline-flex; align-items: center; gap: 7px; margin-inline-end: 4px;
    font-size: 12px; color: var(--muted); padding: 4px 10px; border-radius: 999px; border: 1px solid var(--border); background: var(--surface);
  }
  .proxy:hover { color: var(--text); }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 8px var(--accent); }
  .avatar {
    width: 32px; height: 32px; border-radius: 50%; display: grid; place-items: center; margin-inline-start: 6px;
    background: var(--surface-2); border: 1px solid var(--border-strong); color: var(--muted);
  }
  .avatar.in { background: var(--accent); color: var(--on-accent); border-color: transparent; }
  .controls { display: flex; height: 100%; flex: none; }
  .controls button {
    width: 46px; height: 100%; display: grid; place-items: center; color: var(--muted);
    transition: background 0.15s, color 0.15s;
  }
  .controls button:hover { background: rgba(255, 255, 255, 0.07); color: var(--text); }
  .controls .close:hover { background: #e81123; color: #fff; }
  @media (max-width: 1080px) { kbd, .proxy { display: none; } }
</style>
