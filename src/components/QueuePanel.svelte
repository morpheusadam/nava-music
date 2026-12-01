<script lang="ts">
  import { X, Trash2, HardDriveDownload, AudioLines } from '@lucide/svelte';
  import { artistsText, fmtTime } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Art from './Art.svelte';
  import SponsorEmpty from './sponsor/SponsorEmpty.svelte';
</script>

<aside class="queue" aria-label="Queue">
  <div class="head">
    <h3>Queue</h3>
    <span class="subtle">{player.queue.length} tracks</span>
    <button class="icon-btn sm" aria-label="Close queue" onclick={() => (app.queueOpen = false)}><X size={17} /></button>
  </div>
  {#if !player.queue.length}
    <div class="empty"><div class="glyph"><AudioLines size={24} /></div><h3>Nothing queued</h3><p>Play a song and Nava fills the queue with a radio mix.</p></div>
    <SponsorEmpty />
  {:else}
    <div class="list">
      {#each player.queue as t, i (t.videoId + ':' + i)}
        <div class="row" class:cur={i === player.index} class:past={i < player.index} role="button" tabindex="0"
          ondblclick={() => player.playAt(i)} onkeydown={(e) => { if (e.key === 'Enter') player.playAt(i); else if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) app.openMenu(e as unknown as MouseEvent, t, i !== player.index ? { onRemove: () => player.removeAt(i), removeLabel: 'Remove from queue' } : {}); }}
          oncontextmenu={(e) => app.openMenu(e, t, i !== player.index ? { onRemove: () => player.removeAt(i), removeLabel: 'Remove from queue' } : {})}>
          <Art src={t.thumbnail} size={40} radius={6} />
          <div class="meta">
            <div class="title ellipsis">{t.title}</div>
            <div class="sub ellipsis muted">{artistsText(t)}</div>
          </div>
          {#if t.cached}<span class="cached" title="Cached"><HardDriveDownload size={13} /></span>{/if}
          <span class="dur subtle">{t.duration ? fmtTime(t.duration) : ''}</span>
          {#if i !== player.index}
            <button class="icon-btn sm rm" aria-label="Remove from queue" title="Remove" onclick={() => player.removeAt(i)}><Trash2 size={14} /></button>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</aside>

<style>
  .queue { grid-area: queue; display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--border); background: rgba(22, 23, 27, 0.6); animation: fade-in 0.2s var(--ease); }
  .head { display: flex; align-items: center; gap: 10px; padding: 16px 14px 10px 18px; }
  h3 { margin: 0; font-size: 16px; }
  .head .subtle { font-size: 12px; flex: 1; }
  .list { overflow-y: auto; padding: 0 8px 16px; display: grid; gap: 2px; align-content: start; }
  .row { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: 8px; cursor: default; }
  .row:hover { background: rgba(255, 255, 255, 0.045); }
  .row.cur { background: var(--accent-soft); }
  .row.cur .title { color: var(--accent); }
  .row.past { opacity: 0.55; }
  .meta { flex: 1; min-width: 0; }
  .title { font-size: 13px; font-weight: 600; }
  .sub { font-size: 12px; margin-top: 2px; }
  .cached { color: var(--turquoise); display: grid; }
  .dur { font-size: 11.5px; font-variant-numeric: tabular-nums; }
  .rm { opacity: 0; }
  .row:hover .rm { opacity: 1; }
</style>
