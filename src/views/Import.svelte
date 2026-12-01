<script lang="ts">
  import { onDestroy } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { FileUp, Link, ListPlus, X, Check, ArrowLeft } from '@lucide/svelte';
  import { api, errText, artistsText, type SrcList, type ImportMatch, type Item } from '../lib/api';
  import { app } from '../lib/state.svelte';
  import Art from '../components/Art.svelte';

  type Row = { m: ImportMatch | null; on: boolean; pick: number };
  let step = $state<'source' | 'matching' | 'review'>('source');
  let src = $state<SrcList | null>(null);
  let url = $state('');
  let busy = $state(false);
  let error = $state('');
  let done = $state(0);
  let cancelled = $state(false);
  let rows = $state<Row[]>([]);
  let name = $state('');
  let creating = $state(false);
  let fileEl = $state<HTMLInputElement>();
  const AUTO = 55; // matches at or above this confidence start checked

  const chosen = $derived(rows.filter((r) => r.on && r.m?.candidates[r.pick]));
  const matched = $derived(rows.filter((r) => r.m?.candidates.length).length);

  async function onFile(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0];
    (e.target as HTMLInputElement).value = '';
    if (!f) return;
    error = ''; busy = true;
    try {
      const text = await f.text();
      const kind = f.name.toLowerCase().endsWith('.csv') ? 'csv' : text.trimStart().startsWith('{') ? 'json' : 'csv';
      begin(await api.importParse(kind, text, f.name));
    } catch (err) { error = errText(err); } finally { busy = false; }
  }

  async function fromUrl() {
    error = ''; busy = true;
    try { begin(await api.importSpotifyUrl(url.trim())); }
    catch (err) { error = errText(err); } finally { busy = false; }
  }

  async function begin(list: SrcList) {
    src = list; name = list.name; done = 0; cancelled = false;
    rows = list.tracks.map(() => ({ m: null, on: false, pick: 0 }));
    step = 'matching';
    const unlisten = await Promise.all([
      listen<{ done: number; total: number }>('import-progress', (e) => { done = e.payload.done; }),
      listen<ImportMatch>('import-result', (e) => { setRow(e.payload); }),
    ]);
    try { (await api.importMatch($state.snapshot(list.tracks) as SrcList['tracks'])).forEach(setRow); }
    catch (err) { error = errText(err); }
    finally { unlisten.forEach((u) => u()); step = 'review'; }
  }

  function setRow(m: ImportMatch) {
    const top = m.candidates[0]?.confidence ?? 0;
    rows[m.index] = { m, on: top >= AUTO, pick: 0 };
  }

  function cancel() { cancelled = true; void api.importCancel(); }
  function back() { step = 'source'; src = null; rows = []; error = ''; }

  async function create() {
    creating = true;
    try {
      const items: Item[] = chosen.map((r) => ({ ...r.m!.candidates[r.pick].item }));
      const pl = await api.playlistCreate(name.trim() || 'Imported playlist', null, items);
      app.toast(`Created "${pl.name}" with ${items.length} songs`, 'success');
      app.go({ name: 'localplaylist', id: pl.id });
    } catch (err) { app.toast(errText(err), 'error'); } finally { creating = false; }
  }

  onDestroy(() => { if (step === 'matching') void api.importCancel(); });
  const pct = (c: number) => `${c}%`;
</script>

<div class="page">
  <h1 class="page-title">Import a playlist</h1>

  {#if step === 'source'}
    <p class="muted small lead">Bring a Spotify playlist to Nava. Nava finds each song on YouTube Music and makes a local playlist. No login and no key needed.</p>
    <div class="grid">
      <section class="box">
        <h3><FileUp size={16} /> Export file</h3>
        <p class="muted small">A <b>.json</b> from the Nava Spicetify extension (tools/spicetify) or an <b>.csv</b> from Exportify.</p>
        <input bind:this={fileEl} type="file" accept=".json,.csv,application/json,text/csv" hidden onchange={onFile} />
        <button class="btn primary" disabled={busy} onclick={() => fileEl?.click()}>{busy ? 'Reading...' : 'Choose file'}</button>
      </section>
      <section class="box">
        <h3><Link size={16} /> Public playlist link</h3>
        <p class="muted small">Paste the link of a <b>public</b> Spotify playlist (the first ~100 songs are readable).</p>
        <form class="row" onsubmit={(e) => { e.preventDefault(); if (url.trim()) fromUrl(); }}>
          <input class="input" style="flex:1" placeholder="https://open.spotify.com/playlist/..." bind:value={url} />
          <button class="btn primary" type="submit" disabled={busy || !url.trim()}>{busy ? 'Loading...' : 'Load'}</button>
        </form>
      </section>
    </div>
    {#if error}<p class="err">{error}</p>{/if}

  {:else if step === 'matching'}
    <p class="muted">Matching <b>{src?.name}</b> on YouTube Music... {done} / {src?.tracks.length}</p>
    <div class="bar"><div style:width="{src?.tracks.length ? (done / src.tracks.length) * 100 : 0}%"></div></div>
    <div class="row" style="margin-top:14px"><button class="btn" onclick={cancel} disabled={cancelled}><X size={15} /> {cancelled ? 'Stopping...' : 'Cancel'}</button></div>

  {:else if src}
    <div class="row head">
      <button class="icon-btn" aria-label="Back" onclick={back}><ArrowLeft size={18} /></button>
      <input class="input" style="flex:1;max-width:360px" bind:value={name} aria-label="Playlist name" />
      <span class="muted small">{chosen.length} selected - {matched} / {src.tracks.length} matched{cancelled ? ' (stopped early)' : ''}</span>
      <button class="btn primary" disabled={!chosen.length || creating} onclick={create}><ListPlus size={16} /> {creating ? 'Creating...' : 'Create playlist'}</button>
    </div>
    {#if error}<p class="err">{error}</p>{/if}
    <div class="list">
      {#each src.tracks as t, i (i)}
        {@const r = rows[i]}
        {@const c = r.m?.candidates[r.pick]}
        <div class="item" class:miss={!c}>
          <input type="checkbox" aria-label="Include" checked={r.on} disabled={!c} onchange={(e) => (rows[i].on = (e.target as HTMLInputElement).checked)} />
          <div class="src"><div class="ellipsis tt">{t.title}</div><div class="ellipsis muted sub">{t.artists.join(', ')}</div></div>
          <div class="arrow">→</div>
          {#if c}
            <Art src={c.item.thumbnail} size={40} radius={6} />
            <div class="dst">
              <div class="ellipsis tt">{c.item.title}</div>
              <div class="ellipsis muted sub">{artistsText(c.item)}</div>
            </div>
            {#if r.m!.candidates.length > 1}
              <select class="input alt" aria-label="Other matches" value={r.pick} onchange={(e) => (rows[i].pick = Number((e.target as HTMLSelectElement).value))}>
                {#each r.m!.candidates as k, j (j)}<option value={j}>{k.item.title} - {artistsText(k.item)} ({k.confidence}%)</option>{/each}
              </select>
            {/if}
            <span class="conf" class:low={c.confidence < AUTO} title="Match confidence">{#if c.confidence >= AUTO}<Check size={12} />{/if}{pct(c.confidence)}</span>
          {:else}
            <div class="dst muted">{r.m?.error ? 'Search failed' : r.m ? 'No match found' : 'Skipped'}</div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .lead { margin: 0 0 18px; max-width: 640px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 14px; }
  .box { padding: 16px; border-radius: 14px; background: var(--surface); border: 1px solid var(--border); display: grid; gap: 10px; align-content: start; }
  .box h3 { margin: 0; font-size: 15px; display: flex; align-items: center; gap: 8px; }
  .box p { margin: 0; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .head { margin-bottom: 14px; }
  .err { color: #ff8a8a; font-size: 13px; margin-top: 14px; }
  .bar { height: 6px; border-radius: 3px; background: rgba(255, 255, 255, 0.1); overflow: hidden; max-width: 520px; }
  .bar div { height: 100%; background: var(--accent); transition: width 0.2s; }
  .list { display: grid; gap: 4px; }
  .item { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 10px; background: var(--surface); min-width: 0; }
  .item.miss { opacity: 0.55; }
  .src, .dst { flex: 1; min-width: 0; }
  .tt { font-weight: 600; font-size: 13.5px; }
  .sub { font-size: 12px; margin-top: 2px; }
  .arrow { color: var(--subtle); }
  .alt { width: 150px; font-size: 12px; height: 30px; }
  .conf { display: inline-flex; align-items: center; gap: 3px; min-width: 48px; justify-content: center; padding: 2px 8px; border-radius: 999px; font-size: 12px; font-weight: 600; background: var(--accent-soft); color: var(--accent); }
  .conf.low { background: rgba(255, 190, 80, 0.15); color: #ffbe50; }
</style>
