<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errText, fmtBytes, type BackupInfo, type BackupResult } from '../../lib/api';
  import { app } from '../../lib/state.svelte';

  const PARTS: [string, string][] = [
    ['settings', 'Settings'], ['favorites', 'Favourites'], ['playlists', 'Playlists'], ['history', 'Listening history'],
    ['liked', 'Liked songs'], ['disliked', 'Disliked songs'], ['radio', 'Radio stations'], ['files', 'Downloaded files (large)'],
  ];
  const ids = PARTS.map((p) => p[0]);
  const label = (id: string) => PARTS.find((p) => p[0] === id)?.[1] ?? id;

  const bk = $derived(app.settings?.backup ?? { parts: ['all'], dir: '' });
  const sel = $derived(bk.parts.includes('all') ? ids : bk.parts);
  const all = $derived(ids.every((i) => sel.includes(i)));
  const save = (p: Partial<typeof bk>) => app.saveSettings({ backup: { ...$state.snapshot(bk), ...p } });
  const setParts = (parts: string[]) => save({ parts });
  function togglePart(id: string, on: boolean) { setParts(on ? [...new Set([...sel, id])] : sel.filter((x) => x !== id)); }
  const exportParts = () => (all ? ['all'] : [...sel]);

  let busy = $state(false);
  let recent = $state<BackupInfo[]>([]);
  let rest = $state<BackupInfo | null>(null);
  let rparts = $state<string[]>([]);
  let mode = $state<'merge' | 'replace'>('merge');

  const loadRecent = () => api.backupList().then((l) => (recent = l)).catch(() => {});
  onMount(loadRecent);

  const summary = (r: BackupResult) => `${r.parts.map(label).join(', ')} (${fmtBytes(r.bytes)})`;
  async function doExport(path: string | null) {
    if (!sel.length) { app.toast('Pick at least one thing to back up', 'error'); return; }
    busy = true;
    try { const r = await api.backupExport(exportParts(), path); app.toast(`Backed up: ${summary(r)}`, 'success'); loadRecent(); }
    catch (e) { app.toast(errText(e), 'error'); }
    finally { busy = false; }
  }
  async function backupTo() {
    try { const p = await api.backupPick(true); if (p) await doExport(p); } catch (e) { app.toast(errText(e), 'error'); }
  }
  async function inspect(path: string) {
    try {
      const i = await api.backupInspect(path);
      rest = i; rparts = [...i.parts]; mode = 'merge';
    } catch (e) { app.toast(errText(e), 'error'); }
  }
  async function pickRestore() {
    try { const p = await api.backupPick(false); if (p) await inspect(p); } catch (e) { app.toast(errText(e), 'error'); }
  }
  async function doRestore() {
    if (!rest || !rparts.length) return;
    busy = true;
    try {
      await api.backupImport(rest.path, [...rparts], mode);
      try { app.settings = (await api.bootstrap()).settings; } catch { /* keep current */ }
      app.playlistsTick++;
      app.toast('Restored, some changes appear after restart', 'success');
      rest = null; loadRecent();
    } catch (e) { app.toast(errText(e), 'error'); }
    finally { busy = false; }
  }
  const when = (n: number) => new Date(n * 1000).toLocaleString();
</script>

<p class="muted small">Choose what to include:</p>
<div class="parts">
  <label class="chk"><input type="checkbox" checked={all} onchange={(e) => setParts((e.target as HTMLInputElement).checked ? [...ids] : [])} /> <b>Everything</b></label>
  {#each PARTS as [id, l] (id)}
    <label class="chk"><input type="checkbox" checked={sel.includes(id)} onchange={(e) => togglePart(id, (e.target as HTMLInputElement).checked)} /> {l}</label>
  {/each}
</div>
<label class="field"><span>Backup folder</span>
  <input class="input wide" placeholder="Documents\Nava Backups" value={bk.dir} onchange={(e) => save({ dir: (e.target as HTMLInputElement).value.trim() })} spellcheck="false" />
</label>
<div class="btns">
  <button class="btn primary" disabled={busy} onclick={() => doExport(null)}>Back up now</button>
  <button class="btn" disabled={busy} onclick={backupTo}>Back up to…</button>
  <button class="btn" disabled={busy} onclick={pickRestore}>Restore from file…</button>
</div>

{#if rest}
  <div class="restore">
    <h3>Restore {rest.name}</h3>
    <p class="muted small">{when(rest.created)} - {fmtBytes(rest.bytes)}</p>
    <div class="parts">
      {#each rest.parts as id (id)}
        <label class="chk"><input type="checkbox" checked={rparts.includes(id)} onchange={(e) => (rparts = (e.target as HTMLInputElement).checked ? [...rparts, id] : rparts.filter((x) => x !== id))} /> {label(id)}{#if rest.counts?.[id] != null} <span class="muted">({rest.counts[id]})</span>{/if}</label>
      {/each}
    </div>
    <div class="seg">
      <button class:on={mode === 'merge'} onclick={() => (mode = 'merge')}>Merge (keep what is here)</button>
      <button class:on={mode === 'replace'} onclick={() => (mode = 'replace')}>Replace</button>
    </div>
    {#if mode === 'replace'}<p class="warn small">Replace overwrites the chosen parts here with the ones from this file.</p>{/if}
    <div class="btns">
      <button class="btn primary" disabled={busy || !rparts.length} onclick={doRestore}>Restore</button>
      <button class="btn" disabled={busy} onclick={() => (rest = null)}>Cancel</button>
    </div>
  </div>
{/if}

{#if recent.length}
  <h3 class="rh">Recent backups</h3>
  <div class="recent">
    {#each recent as b (b.path)}
      <div class="rrow">
        <div class="rm"><b class="ellipsis">{b.name}</b><span class="muted small">{when(b.created)} - {fmtBytes(b.bytes)} - {b.parts.map(label).join(', ')}</span></div>
        <button class="btn sm" disabled={busy} onclick={() => inspect(b.path)}>Restore</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .small { font-size: 13px; }
  .parts { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 2px 16px; margin-bottom: 8px; }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 13px; margin-top: 8px; color: var(--muted); }
  .field { display: flex; align-items: center; gap: 10px; margin: 10px 0; font-size: 13.5px; }
  .wide { width: 340px; max-width: 100%; }
  .btns { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 10px; }
  .btn.sm { padding: 5px 12px; font-size: 12px; }
  .restore { margin-top: 16px; padding: 14px; border-radius: 10px; background: var(--surface-2); }
  .restore h3, .rh { margin: 0 0 4px; font-size: 14.5px; }
  .rh { margin-top: 18px; }
  .seg { display: flex; gap: 8px; flex-wrap: wrap; margin: 10px 0; }
  .seg button { padding: 7px 14px; border-radius: 999px; font-size: 13px; background: var(--surface); border: 1px solid var(--border); color: var(--muted); }
  .seg button.on { border-color: var(--accent); color: var(--text); background: var(--accent-soft); }
  .warn { color: var(--danger); margin: 0 0 6px; }
  .recent { display: grid; gap: 6px; margin-top: 8px; }
  .rrow { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 10px; background: var(--surface-2); }
  .rm { flex: 1; min-width: 0; display: grid; }
  .ellipsis { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
