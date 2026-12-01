<script lang="ts">
  import { onMount } from 'svelte';
  import { Server, Plug, Trash2, Pencil, Plus, Check } from '@lucide/svelte';
  import { api, errText, type ServerCfg, type ServerInfo } from '../../lib/api';
  import { app } from '../../lib/state.svelte';

  const blank = (): ServerCfg => ({ id: '', name: '', url: 'http://fedora.local:4533', username: '', transcode: '', bitrate: 0, scrobble: true });
  let list = $state<ServerInfo[]>([]);
  let edit = $state<ServerCfg | null>(null);
  let password = $state('');
  let busy = $state(false);
  let result = $state<{ ok: boolean; text: string } | null>(null);

  onMount(async () => { try { list = await api.serverList(); } catch {} });

  function sync(l: ServerInfo[]) {
    list = l;
    if (app.settings) app.settings.servers = l.map(({ hasPassword: _h, ...c }) => c);
  }
  async function test() {
    if (!edit) return;
    busy = true; result = null;
    try { result = { ok: true, text: `Connected: ${await api.serverTest($state.snapshot(edit), password)}` }; }
    catch (e) { result = { ok: false, text: errText(e) }; }
    finally { busy = false; }
  }
  async function save() {
    if (!edit) return;
    busy = true; result = null;
    try { sync(await api.serverSave($state.snapshot(edit), password)); edit = null; password = ''; app.toast('Server saved - open it from the sidebar', 'success'); }
    catch (e) { result = { ok: false, text: errText(e) }; }
    finally { busy = false; }
  }
  async function remove(s: ServerInfo) {
    if (!confirm(`Remove the server "${s.name}"? Its saved password is deleted too. Nothing on the server changes.`)) return;
    try { sync(await api.serverRemove(s.id)); app.toast('Server removed', 'success'); } catch (e) { app.toast(errText(e), 'error'); }
  }
</script>

{#each list as s (s.id)}
  <div class="srv">
    <span class="ic"><Server size={18} /></span>
    <div class="grow"><b>{s.name}</b><small>{s.username} @ {s.url}{s.transcode ? ` · ${s.transcode.toUpperCase()} ${s.bitrate || ''}` : ' · original quality'}{s.hasPassword ? '' : ' · password missing'}</small></div>
    <button class="btn sm" onclick={() => app.go({ name: 'server' })}>Open</button>
    <button class="icon-btn sm" aria-label="Edit server" title="Edit" onclick={() => { edit = { ...s }; password = ''; result = null; }}><Pencil size={15} /></button>
    <button class="icon-btn sm" aria-label="Remove server" title="Remove" onclick={() => remove(s)}><Trash2 size={15} /></button>
  </div>
{/each}

{#if edit}
  <form class="form" onsubmit={(e) => { e.preventDefault(); save(); }}>
    <label><span>Server address</span><input class="input" bind:value={edit.url} placeholder="http://fedora.local:4533" spellcheck="false" required /></label>
    <label><span>Name</span><input class="input" bind:value={edit.name} placeholder="Home server" /></label>
    <label><span>User name</span><input class="input" bind:value={edit.username} autocomplete="off" spellcheck="false" required /></label>
    <label><span>Password</span><input class="input" type="password" bind:value={password} autocomplete="off" placeholder={edit.id ? 'Leave empty to keep the saved one' : ''} /></label>
    <label><span>Quality</span>
      <select class="input" bind:value={edit.transcode}>
        <option value="">Original file (best, LAN)</option>
        <option value="opus">Opus (smaller, server converts)</option>
        <option value="mp3">MP3 (smaller, server converts)</option>
      </select>
    </label>
    {#if edit.transcode}
      <label><span>Max bitrate</span>
        <select class="input" bind:value={edit.bitrate}>
          <option value={0}>Server default</option><option value={128}>128 kbps</option><option value={192}>192 kbps</option><option value={256}>256 kbps</option><option value={320}>320 kbps</option>
        </select>
      </label>
    {/if}
    <label class="row-toggle full"><span><b>Report plays to the server</b><small>Scrobble: the server's "recently played" and play counts stay up to date.</small></span><input type="checkbox" class="switch" bind:checked={edit.scrobble} /></label>
    <div class="btns full">
      <button class="btn" type="button" onclick={test} disabled={busy}><Plug size={15} /> Test connection</button>
      <button class="btn primary" type="submit" disabled={busy}><Check size={15} /> Save</button>
      <button class="btn" type="button" onclick={() => { edit = null; result = null; }}>Cancel</button>
    </div>
    {#if result}<p class="small full {result.ok ? 'ok' : 'bad'}">{result.text}</p>{/if}
    <small class="full subtle">Connects directly on your network (never through a proxy). The password is kept only in Windows Credential Manager; Nava sends a one-time token, never the password.</small>
  </form>
{:else}
  <button class="btn" onclick={() => { edit = blank(); password = ''; result = null; }}><Plus size={15} /> Add server</button>
{/if}

<style>
  .srv { display: flex; align-items: center; gap: 12px; padding: 10px 12px; border-radius: 12px; background: var(--surface-2); margin-bottom: 8px; }
  .ic { width: 34px; height: 34px; border-radius: 10px; display: grid; place-items: center; background: var(--accent-soft); color: var(--accent); flex: none; }
  .grow { flex: 1; min-width: 0; display: grid; }
  .grow small { color: var(--subtle); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .form { display: grid; grid-template-columns: 1fr 1fr; gap: 12px 14px; padding: 14px; border-radius: 12px; border: 1px solid var(--border); }
  .form label:not(.row-toggle) { display: grid; gap: 5px; font-size: 12.5px; color: var(--muted); font-weight: 600; }
  .full { grid-column: 1 / -1; }
  .btns { display: flex; gap: 8px; flex-wrap: wrap; }
  @media (max-width: 720px) { .form { grid-template-columns: 1fr; } }
</style>
