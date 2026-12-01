<script lang="ts">
  import { House, Search, Library, Download, Settings, Globe, ShieldCheck } from '@lucide/svelte';
  import { app } from '../lib/state.svelte';
  import { downloads } from '../lib/downloads.svelte';
  import { api, errText } from '../lib/api';

  const items = [
    { name: 'home', label: 'Home', icon: House },
    { name: 'search', label: 'Search', icon: Search },
    { name: 'library', label: 'Library', icon: Library },
    { name: 'downloads', label: 'Downloads', icon: Download },
    { name: 'settings', label: 'Settings', icon: Settings },
  ] as const;

  async function webMode() {
    try { await api.openWebMode(); } catch (e) { app.toast(errText(e), 'error'); }
  }
</script>

<nav class="sidebar" aria-label="Main">
  <ul>
    {#each items as it}
      {@const Icon = it.icon}
      <li>
        <button class="nav" class:active={app.view.name === it.name} onclick={() => app.go({ name: it.name })}>
          <Icon size={19} />
          <span>{it.label}</span>
          {#if it.name === 'downloads' && downloads.active > 0}<span class="badge">{downloads.active}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>

  <div class="spacer"></div>

  <button class="nav web" onclick={webMode} title="Open music.youtube.com with ad blocking">
    <Globe size={18} /><span>Web mode</span>
  </button>
  <div class="account">
    {#if app.auth.signedIn}
      <ShieldCheck size={16} color="var(--turquoise)" />
      <span>Signed in <span class="subtle">({app.auth.method === 'oauth' ? 'Google' : 'in-app'})</span></span>
    {:else}
      <button class="signin" onclick={() => { app.focusAccount = true; app.go({ name: 'settings' }); }}>Sign in with Google</button>
    {/if}
  </div>
</nav>

<style>
  .sidebar {
    grid-area: side;
    display: flex; flex-direction: column;
    padding: 14px 12px;
    border-right: 1px solid var(--border);
    background: rgba(15, 14, 28, 0.55);
    min-height: 0;
  }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  .nav {
    width: 100%; display: flex; align-items: center; gap: 14px;
    padding: 10px 12px; border-radius: 10px;
    color: var(--muted); font-weight: 600; font-size: 14px;
    transition: background 0.15s var(--ease), color 0.15s var(--ease);
    position: relative;
  }
  .nav:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .nav.active { color: var(--text); background: var(--accent-soft); }
  .nav.active::before {
    content: ''; position: absolute; left: -12px; top: 9px; bottom: 9px; width: 3px; border-radius: 0 3px 3px 0; background: var(--accent);
  }
  .badge {
    margin-left: auto; min-width: 20px; height: 20px; padding: 0 6px; border-radius: 10px;
    background: var(--accent); color: #fff; font-size: 11px; display: grid; place-items: center;
  }
  .spacer { flex: 1; }
  .web { margin-bottom: 8px; }
  .account {
    display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--muted);
    padding: 12px; border-radius: 10px; background: var(--surface); border: 1px solid var(--border);
  }
  .signin {
    width: 100%; padding: 8px 10px; border-radius: 999px; font-weight: 600; font-size: 12px;
    background: var(--grad); color: #12060a;
  }
</style>
