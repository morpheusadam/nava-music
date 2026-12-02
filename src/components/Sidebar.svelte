<script lang="ts">
  import { Star, Heart, History, FolderOpen, HardDriveDownload, ListMusic, Plus, ChevronDown, Sparkles, PanelLeftClose, PanelLeftOpen, CirclePlay, ArchiveRestore, Disc3, Shapes, TrendingUp, RadioTower, Server, Shuffle, ThumbsDown, Bot } from '@lucide/svelte';
  import { app, player } from '../lib/state.svelte';
  import { api, errText, type Item, type PlaylistInfo } from '../lib/api';
  import SponsorSidebar from './sponsor/SponsorSidebar.svelte';

  const browse = [
    { name: 'home', label: 'Discover', icon: Disc3 },
    { name: 'explore', label: 'Genres & moods', icon: Shapes },
    { name: 'charts', label: 'Top charts', icon: TrendingUp },
    { name: 'radio', label: 'Radio', icon: RadioTower },
    { name: 'assistant', label: 'Assistant', icon: Bot },
  ] as const;
  const lib = [
    { name: 'mix', label: 'MIX', icon: Shuffle },
    { name: 'favorites', label: 'Favourites', icon: Star },
    { name: 'liked', label: 'Liked', icon: Heart },
    { name: 'history', label: 'Last listened', icon: History },
    { name: 'local', label: 'Local files', icon: FolderOpen },
    { name: 'downloaded', label: 'Downloaded', icon: HardDriveDownload },
    { name: 'server', label: 'Server', icon: Server },
  ] as const;

  const load = (k: string, d: boolean) => { try { const v = localStorage.getItem(k); return v === null ? d : v === '1'; } catch { return d; } };
  const save = (k: string, v: boolean) => { try { localStorage.setItem(k, v ? '1' : '0'); } catch { /* ignore */ } };

  let collapsed = $state(load('nava.sidebar.collapsed', false));
  let plOpen = $state(load('nava.sidebar.playlists', true));
  let hasServer = $derived((app.settings?.servers?.length ?? 0) > 0);
  let lists = $state<PlaylistInfo[]>([]);
  let ytLists = $state<Item[]>([]);
  let creating = $state(false);
  let newName = $state('');
  let over = $state('');
  let ytLoadedFor = '';

  $effect(() => {
    document.documentElement.style.setProperty('--sidebar', collapsed ? '68px' : '232px');
    save('nava.sidebar.collapsed', collapsed);
  });
  $effect(() => { save('nava.sidebar.playlists', plOpen); });

  // Local + smart playlists: refreshed whenever anything bumps playlistsTick.
  $effect(() => {
    void app.playlistsTick;
    api.playlists().then((l) => (lists = l)).catch(() => {});
  });
  // YouTube library playlists: once per sign-in (network-light).
  $effect(() => {
    const key = app.auth.signedIn ? 'in' : 'out';
    if (key === ytLoadedFor) return;
    ytLoadedFor = key;
    if (!app.auth.signedIn) { ytLists = []; return; }
    api.libraryPlaylists().then((l) => (ytLists = l)).catch((e) => api.log('warn', `sidebar YouTube playlists: ${errText(e)}`));
  });

  const isView = (n: string) => app.view.name === n && !app.nowPlayingOpen;
  const isList = (id: string) => app.view.name === 'localplaylist' && (app.view as { id: string }).id === id && !app.nowPlayingOpen;

  async function create() {
    const n = newName.trim();
    if (!n) { creating = false; return; }
    try { const p = await api.playlistCreate(n); newName = ''; creating = false; app.playlistsTick++; app.go({ name: 'localplaylist', id: p.id }); }
    catch (e) { app.toast(errText(e), 'error'); }
  }

  function dragOver(e: DragEvent, key: string, ok: boolean) {
    if (!app.dragItem) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = ok ? 'copy' : 'none';
    over = ok ? key : '';
  }
  async function dropOn(e: DragEvent, p: PlaylistInfo) {
    e.preventDefault(); over = '';
    const it = app.dragItem; app.dragItem = null;
    if (!it || p.smart) return;
    try { await api.playlistAdd(p.id, [it]); app.playlistsTick++; app.toast(`Added "${it.title}" to "${p.name}"`, 'success'); }
    catch (err) { app.toast(errText(err), 'error'); }
  }
  function dropFav(e: DragEvent) {
    e.preventDefault(); over = '';
    const it = app.dragItem; app.dragItem = null;
    if (it?.videoId && !player.fav[it.videoId]) player.toggleFavorite(it);
  }
</script>

<nav class="sidebar" class:collapsed aria-label="Library">
  <div class="scroll">
    {#if !collapsed}<span class="label">Browse music</span>{:else}<span class="rule"></span>{/if}
    <ul>
      {#each browse as it (it.name)}
        {@const Icon = it.icon}
        <li>
          <button class="nav" class:active={isView(it.name)} title={collapsed ? it.label : undefined} aria-current={isView(it.name) ? 'page' : undefined} onclick={() => app.go({ name: it.name })}>
            <Icon size={18} />{#if !collapsed}<span>{it.label}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>

    {#if !collapsed}<span class="label">Your music</span>{:else}<span class="rule"></span>{/if}
    <ul>
      {#each lib as it (it.name)}
        {@const Icon = it.icon}
        <li>
          <button class="nav" class:active={isView(it.name)} class:over={over === it.name} title={collapsed ? it.label : it.name === 'server' && !hasServer ? 'Add your Navidrome / Subsonic server' : undefined}
            aria-current={isView(it.name) ? 'page' : undefined} onclick={() => app.go({ name: it.name })}
            ondragover={(e) => it.name === 'favorites' && dragOver(e, it.name, true)} ondragleave={() => (over = '')} ondrop={(e) => it.name === 'favorites' && dropFav(e)}>
            <Icon size={18} fill={it.name === 'favorites' && isView('favorites') ? 'currentColor' : 'none'} />
            {#if !collapsed}<span>{it.label}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>

    <div class="sec">
      {#if !collapsed}
        <button class="sechead" aria-expanded={plOpen} onclick={() => (plOpen = !plOpen)}>
          Your playlists <span class="count">{lists.length + ytLists.length}</span><span class="chev" class:shut={!plOpen}><ChevronDown size={14} /></span>
        </button>
      {:else}<span class="rule"></span>{/if}
    </div>
    {#if creating && !collapsed}
      <form class="newform" onsubmit={(e) => { e.preventDefault(); create(); }}>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="input" placeholder="Playlist name" bind:value={newName} autofocus onkeydown={(e) => { if (e.key === 'Escape') { creating = false; newName = ''; } }} onblur={() => setTimeout(create, 120)} />
      </form>
    {:else}
      <button class="nav newpl" title={collapsed ? 'New playlist' : undefined} onclick={() => { collapsed = false; plOpen = true; creating = true; }}><Plus size={18} />{#if !collapsed}<span>New playlist</span>{/if}</button>
    {/if}

    {#if plOpen || collapsed}
      <div class="lists">
        {#each lists as p (p.id)}
          <button class="nav pl" class:active={isList(p.id)} class:over={over === p.id} class:nodrop={!!p.smart && !!app.dragItem}
            title={collapsed ? p.name : p.smart ? 'Smart playlist - updates itself' : `${p.count} tracks - drop songs here to add`}
            onclick={() => app.go({ name: 'localplaylist', id: p.id })}
            ondragover={(e) => dragOver(e, p.id, !p.smart)} ondragleave={() => (over = '')} ondrop={(e) => dropOn(e, p)}>
            {#if p.smart}<Sparkles size={16} class="smart" />{:else}<ListMusic size={16} />{/if}
            {#if !collapsed}<span class="ellipsis">{p.name}</span><span class="n">{p.count}</span>{/if}
          </button>
        {/each}
        {#each ytLists as y (y.playlistId ?? y.browseId)}
          <button class="nav pl" title={collapsed ? y.title : 'YouTube Music playlist'} onclick={() => app.open(y)}
            ondragover={(e) => dragOver(e, 'yt', false)}>
            <CirclePlay size={16} />
            {#if !collapsed}<span class="ellipsis">{y.title}</span>{/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <SponsorSidebar {collapsed} />

  <div class="foot">
    {#if app.removedCount > 0}
      <button class="nav removed" class:active={isView('removed')} title="Songs Smart cleanup removed - restore with one click" onclick={() => app.go({ name: 'removed' })}>
        <ArchiveRestore size={16} />{#if !collapsed}<span>Removed by cleanup</span><span class="n">{app.removedCount}</span>{/if}
      </button>
    {/if}
    {#if Object.values(player.blocked).some(Boolean)}
      <button class="nav removed" class:active={isView('blocked')} title="Songs you disliked - they never play" onclick={() => app.go({ name: 'blocked' })}>
        <ThumbsDown size={16} />{#if !collapsed}<span>Disliked songs</span><span class="n">{Object.values(player.blocked).filter(Boolean).length}</span>{/if}
      </button>
    {/if}
    <button class="nav support" title="Support Nava" aria-label="Support Nava" onclick={() => app.openSupport()}><Heart size={14} />{#if !collapsed}<span>Support Nava</span>{/if}</button>
    <button class="nav collapse" aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'} title={collapsed ? 'Expand' : 'Collapse'} onclick={() => (collapsed = !collapsed)}>
      {#if collapsed}<PanelLeftOpen size={17} />{:else}<PanelLeftClose size={17} /><span>Collapse</span>{/if}
    </button>
  </div>
</nav>

<style>
  .sidebar {
    grid-area: side; display: flex; flex-direction: column; min-height: 0;
    border-inline-end: 1px solid var(--border); background: var(--sidebar-bg);
  }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; padding: 14px 12px 8px; scrollbar-width: thin; }
  .label { display: block; padding: 14px 12px 8px; font-size: 11px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase; color: var(--subtle); }
  .label:first-child { padding-top: 4px; }
  .rule { display: block; height: 1px; margin: 10px 8px; background: var(--border); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  .nav {
    width: 100%; display: flex; align-items: center; gap: 13px; padding: 9px 12px; border-radius: 8px;
    color: var(--muted); font-weight: 500; font-size: 13.5px; text-align: start; position: relative;
    transition: background 0.15s var(--ease), color 0.15s var(--ease);
  }
  .collapsed .nav { justify-content: center; padding-inline: 0; }
  .nav:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .nav.active { color: var(--accent); font-weight: 600; }
  .nav.active::before { content: ''; position: absolute; inset-inline-start: -12px; top: 7px; bottom: 7px; width: 3px; border-radius: 0 3px 3px 0; background: var(--accent); }
  .nav.over { background: var(--accent-soft); box-shadow: inset 0 0 0 1.5px var(--accent); color: var(--text); }
  .nav.nodrop { opacity: 0.5; }
  .sec { display: flex; align-items: center; }
  .sechead { flex: 1; display: flex; align-items: center; gap: 6px; padding: 14px 12px 8px; font-size: 11px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase; color: var(--subtle); }
  .sechead:hover { color: var(--text); }
  .chev { display: grid; margin-inline-start: auto; transition: transform 0.15s var(--ease); }
  .chev.shut { transform: rotate(-90deg); }
  .count { font-weight: 600; letter-spacing: 0; }
  .newpl { color: var(--accent); font-weight: 600; }
  .newpl:hover { color: var(--accent); background: var(--accent-soft); }
  .lists { display: grid; gap: 1px; align-content: start; }
  .pl { font-weight: 500; padding-block: 7px; }
  .pl :global(.smart) { color: var(--saffron); }
  .n { margin-inline-start: auto; font-size: 11.5px; color: var(--subtle); font-variant-numeric: tabular-nums; }
  .newform { padding: 2px 4px 6px; }
  .newform .input { width: 100%; height: 32px; }
  .foot { padding: 6px 12px 10px; border-top: 1px solid var(--border); display: grid; gap: 2px; }
  .removed, .collapse { font-size: 12.5px; color: var(--subtle); }
</style>
