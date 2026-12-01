<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Minus, Square, Copy, X, ChevronLeft } from '@lucide/svelte';
  import { app } from '../lib/state.svelte';

  const win = getCurrentWindow();
  let maximized = $state(false);

  $effect(() => {
    let un: (() => void) | undefined;
    win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    win.onResized(async () => { maximized = await win.isMaximized().catch(() => false); }).then((u) => (un = u));
    return () => un?.();
  });

  const proxyName = $derived(app.settings?.proxies.find((p) => p.id === app.settings?.activeProxy)?.name ?? 'Direct');
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="left" data-tauri-drag-region>
    <button class="icon-btn sm" aria-label="Back" title="Back" onclick={() => app.back()}><ChevronLeft size={18} /></button>
    <span class="wordmark" data-tauri-drag-region>Nava</span>
  </div>
  <div class="center" data-tauri-drag-region>
    <button class="proxy" title="Active proxy - click to manage" onclick={() => app.go({ name: 'settings' })}>
      <span class="dot"></span>{proxyName}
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
    display: flex; align-items: center; justify-content: space-between;
    height: var(--titlebar);
    padding-left: 10px;
    background: rgba(7, 7, 15, 0.6);
    border-bottom: 1px solid var(--border);
  }
  .left { display: flex; align-items: center; gap: 8px; }
  .wordmark {
    font-family: 'Righteous', var(--font); font-size: 20px; letter-spacing: 0.02em;
    background: var(--grad); -webkit-background-clip: text; background-clip: text; color: transparent;
  }
  .center { flex: 1; display: flex; justify-content: center; height: 100%; align-items: center; }
  .proxy {
    display: inline-flex; align-items: center; gap: 8px;
    font-size: 12px; color: var(--muted);
    padding: 4px 10px; border-radius: 999px; border: 1px solid var(--border);
    background: var(--surface);
  }
  .proxy:hover { color: var(--text); }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--turquoise); box-shadow: 0 0 8px var(--turquoise); }
  .controls { display: flex; height: 100%; }
  .controls button {
    width: 46px; height: 100%; display: grid; place-items: center; color: var(--muted);
    transition: background 0.15s, color 0.15s;
  }
  .controls button:hover { background: rgba(255, 255, 255, 0.07); color: var(--text); }
  .controls .close:hover { background: #e81123; color: #fff; }
</style>
