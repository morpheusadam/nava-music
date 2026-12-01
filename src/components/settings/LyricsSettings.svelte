<script lang="ts">
  import { onMount } from 'svelte';
  import { KeyRound, Trash2, FlaskConical, ExternalLink } from '@lucide/svelte';
  import { api, errText, type GeminiStatus } from '../../lib/api';
  import { app } from '../../lib/state.svelte';

  const s = $derived(app.settings!);
  let st = $state<GeminiStatus | null>(null);
  let keyText = $state('');
  let busy = $state(false);
  let results = $state<{ key: string; ok: boolean; message: string }[]>([]);

  onMount(async () => { try { st = await api.geminiStatus(); } catch {} });

  async function saveKeys() {
    busy = true;
    try { st = await api.geminiKeysSet(keyText); keyText = ''; app.toast(`Saved ${st.ownKeys.length} key${st.ownKeys.length === 1 ? '' : 's'} in Windows Credential Manager`, 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
    finally { busy = false; }
  }
  async function clearKeys() { st = await api.geminiKeysClear(); results = []; app.toast('Gemini keys removed', 'success'); }
  async function testKeys() {
    busy = true; results = [];
    try { results = await api.geminiTest(); } catch (e) { app.toast(errText(e), 'error'); }
    finally { busy = false; }
  }
  async function setDualyrics(on: boolean) { await app.saveSettings({ lyricsUseDualyrics: on }); try { st = await api.geminiStatus(); } catch {} }
</script>

<label class="row-toggle">
  <span><b>Persian line under the lyrics</b><small>Shows a Persian translation under every lyric line in Now playing and the full-screen visualizer.</small></span>
  <input type="checkbox" class="switch" checked={s.translateLyrics} onchange={(e) => app.saveSettings({ translateLyrics: (e.target as HTMLInputElement).checked })} />
</label>

<div class="block">
  <b>Translator</b>
  <small>Order: Gemini with your free API key (best, understands the whole song) → free Google Translate (often rate limited) → "Translation unavailable" with a retry button. Results are cached per song.</small>
  <div class="keys">
    {#if st?.ownKeys.length}
      {#each st.ownKeys as k (k)}<span class="key"><KeyRound size={13} /> {k}</span>{/each}
    {:else}
      <span class="subtle small">No own key saved.</span>
    {/if}
  </div>
  <form class="addrow" onsubmit={(e) => { e.preventDefault(); saveKeys(); }}>
    <input class="input grow" type="password" autocomplete="off" spellcheck="false" placeholder="Paste Gemini API key(s) - one per line or comma separated" bind:value={keyText} aria-label="Gemini API keys" />
    <button class="btn" type="submit" disabled={busy || !keyText.trim()}><KeyRound size={15} /> Save key</button>
    <button class="btn" type="button" onclick={testKeys} disabled={busy}><FlaskConical size={15} /> Test</button>
    {#if st?.ownKeys.length}<button class="icon-btn sm" type="button" aria-label="Remove saved keys" title="Remove saved keys" onclick={clearKeys}><Trash2 size={15} /></button>{/if}
  </form>
  <small>Free key: <button class="linkbtn" onclick={() => api.openUrl('https://aistudio.google.com/apikey')}>aistudio.google.com/apikey <ExternalLink size={11} /></button>. Keys are kept only in Windows Credential Manager, never in settings files or logs.</small>
  {#each results as r (r.key)}<p class="small {r.ok ? 'ok' : 'bad'}">{r.key}: {r.ok ? r.message : r.message || 'failed'}</p>{/each}
</div>

<label class="row-toggle">
  <span><b>Use Dualyrics keys</b><small>{st ? (st.dualyricsKeys ? `Dualyrics has ${st.dualyricsKeys} Gemini key${st.dualyricsKeys === 1 ? '' : 's'} on this PC; Nava reads them when needed (nothing is copied).` : 'No Dualyrics keys found on this PC.') : 'Checking...'}</small></span>
  <input type="checkbox" class="switch" checked={s.lyricsUseDualyrics} onchange={(e) => setDualyrics((e.target as HTMLInputElement).checked)} />
</label>

<style>
  .keys { display: flex; gap: 6px; flex-wrap: wrap; margin: 8px 0 2px; }
  .key { display: inline-flex; align-items: center; gap: 6px; padding: 4px 10px; border-radius: 999px; background: var(--surface-2); font-size: 12px; font-family: ui-monospace, monospace; }
  .grow { flex: 1; min-width: 220px; }
</style>
