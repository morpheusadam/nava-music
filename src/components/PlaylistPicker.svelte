<script lang="ts">
  import { onMount } from 'svelte';
  import { ListMusic, Plus, X } from '@lucide/svelte';
  import { api, errText, type PlaylistInfo } from '../lib/api';
  import { app } from '../lib/state.svelte';
  import Art from './Art.svelte';

  let lists = $state<PlaylistInfo[] | null>(null);
  let name = $state('');
  const items = $derived(app.pickFor ?? []);

  onMount(async () => { try { lists = (await api.playlists()).filter((p) => !p.smart); } catch (e) { lists = []; app.toast(errText(e), 'error'); } });

  function close() { app.pickFor = null; }

  async function addTo(p: PlaylistInfo) {
    try {
      const n = await api.playlistAdd(p.id, items);
      app.playlistsTick++;
      app.toast(n === 1 ? `Added to "${p.name}"` : `Added ${n} tracks to "${p.name}"`, 'success');
      close();
    } catch (e) { app.toast(errText(e), 'error'); }
  }

  async function create() {
    if (!name.trim()) return;
    try {
      const p = await api.playlistCreate(name.trim(), null, items);
      app.playlistsTick++;
      app.toast(`Created "${p.name}"`, 'success');
      close();
    } catch (e) { app.toast(errText(e), 'error'); }
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape') close(); }} />

<div class="scrim" role="presentation" onclick={close}></div>
<div class="dlg" role="dialog" aria-label="Add to playlist">
  <header>
    <h3><ListMusic size={18} /> Add to playlist</h3>
    <button class="icon-btn sm" aria-label="Close" onclick={close}><X size={18} /></button>
  </header>
  <p class="subtle small">{items.length === 1 ? items[0].title : `${items.length} tracks`}</p>
  <form class="new" onsubmit={(e) => { e.preventDefault(); create(); }}>
    <input class="input" placeholder="New playlist name" bind:value={name} />
    <button class="btn primary" type="submit" disabled={!name.trim()}><Plus size={15} /> Create</button>
  </form>
  <div class="lists">
    {#if lists === null}<p class="subtle small">Loading...</p>
    {:else if !lists.length}<p class="subtle small">No playlists yet - create one above.</p>
    {:else}
      {#each lists as p (p.id)}
        <button class="pl" onclick={() => addTo(p)}>
          <Art src={p.thumbnail} size={40} radius={6} />
          <span class="meta"><span class="ellipsis">{p.name}</span><span class="subtle small">{p.count} tracks{p.ytId ? ' - from YouTube' : ''}</span></span>
        </button>
      {/each}
    {/if}
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.5); z-index: 80; animation: fade-in 0.15s var(--ease); }
  .dlg { position: fixed; z-index: 81; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(420px, 92vw); max-height: 70vh; display: flex; flex-direction: column; gap: 10px; padding: 18px; border-radius: 16px; background: var(--surface); border: 1px solid var(--border); box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6); }
  header { display: flex; align-items: center; justify-content: space-between; }
  h3 { margin: 0; display: flex; align-items: center; gap: 8px; font-size: 16px; }
  p { margin: 0; }
  .small { font-size: 12.5px; }
  .new { display: flex; gap: 8px; }
  .new .input { flex: 1; min-width: 0; }
  .lists { overflow-y: auto; display: grid; gap: 2px; }
  .pl { display: flex; align-items: center; gap: 12px; padding: 6px 8px; border-radius: 10px; text-align: left; }
  .pl:hover { background: rgba(255, 255, 255, 0.06); }
  .meta { display: grid; min-width: 0; }
</style>
