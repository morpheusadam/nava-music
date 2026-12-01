<script lang="ts">
  import { onMount } from 'svelte';
  import { Download, FolderOpen, CircleCheck, CircleAlert } from '@lucide/svelte';
  import { api } from '../lib/api';
  import { downloads } from '../lib/downloads.svelte';
  import Art from '../components/Art.svelte';
  onMount(() => downloads.load());
</script>

<div class="page">
  <div class="top">
    <h1 class="page-title">Downloads</h1>
    <div class="acts">
      <button class="btn" onclick={() => api.openPath(null)}><FolderOpen size={16} /> Open folder</button>
      <button class="btn" onclick={() => downloads.clear()}>Clear finished</button>
    </div>
  </div>
  {#if !downloads.items.length}
    <div class="empty"><div class="glyph"><Download size={24} /></div><h3>No downloads</h3><p>Use the download button on any track, album or playlist.</p></div>
  {:else}
    <div class="list">
      {#each [...downloads.items].reverse() as d (d.id)}
        <div class="row">
          <Art src={d.thumbnail} size={44} radius={6} />
          <div class="meta">
            <div class="ellipsis title">{d.title}</div>
            <div class="ellipsis muted sub">{d.artist} • {d.format.toUpperCase()} • {d.status}{d.error ? `: ${d.error}` : ''}</div>
            {#if d.status !== 'done' && d.status !== 'error'}<div class="prog"><div style:width="{Math.round(d.progress * 100)}%"></div></div>{/if}
          </div>
          {#if d.status === 'done'}
            <CircleCheck size={18} color="var(--turquoise)" />
            <button class="icon-btn sm" title="Show file" aria-label="Show file" onclick={() => api.openPath(d.path)}><FolderOpen size={16} /></button>
          {:else if d.status === 'error'}<CircleAlert size={18} color="var(--danger)" />{/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .top { display: flex; justify-content: space-between; align-items: center; }
  .acts { display: flex; gap: 8px; }
  .list { display: grid; gap: 4px; }
  .row { display: flex; align-items: center; gap: 14px; padding: 8px 10px; border-radius: 10px; background: var(--surface); }
  .meta { flex: 1; min-width: 0; }
  .title { font-weight: 600; font-size: 14px; }
  .sub { font-size: 12.5px; margin-top: 2px; }
  .prog { height: 4px; border-radius: 2px; background: rgba(255,255,255,.1); margin-top: 6px; overflow: hidden; }
  .prog div { height: 100%; background: var(--grad); transition: width .3s; }
</style>
