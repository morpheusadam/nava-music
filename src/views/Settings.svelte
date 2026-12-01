<script lang="ts">
  import { onMount } from 'svelte';
  import { Radar, Plus, Trash2, Check, Copy, LogIn, LogOut, ExternalLink, Activity } from '@lucide/svelte';
  import { api, errText, fmtBytes, type CacheStats, type DeviceCode, type ProxyProfile, type ProxyTest } from '../lib/api';
  import { app, ACCENTS } from '../lib/state.svelte';

  let stats = $state<CacheStats | null>(null);
  let tests = $state<Record<string, ProxyTest | 'run'>>({});
  let nk = $state<'http' | 'socks5'>('http');
  let nh = $state('127.0.0.1');
  let np = $state(10808);

  onMount(async () => { try { stats = await api.cacheStats(); localCount = await api.localCount(); } catch {} });
  let localCount = $state<number | null>(null);
  let newFolder = $state('');
  let scanning = $state(false);
  async function rescan() {
    scanning = true;
    try { const r = await api.localScan(); localCount = r.total; app.toast(`Found ${r.total} local files in ${r.folders} folders`, 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
    finally { scanning = false; }
  }
  async function addFolder() {
    const f = newFolder.trim().replace(/^"|"$/g, '');
    if (!f || s.localFolders?.includes(f)) return;
    await app.saveSettings({ localFolders: [...(s.localFolders ?? []), f] });
    newFolder = '';
    rescan();
  }
  const s = $derived(app.settings!);

  async function test(p: ProxyProfile) {
    tests[p.id] = 'run';
    try { tests[p.id] = await api.proxyTest($state.snapshot(p) as ProxyProfile); }
    catch (e) { tests[p.id] = { id: p.id, ok: false, latencyMs: 0, geoOk: false, streamOk: false, error: errText(e) }; }
    return tests[p.id] as ProxyTest;
  }
  async function testAll() {
    const res = await Promise.all(s.proxies.filter((p) => p.kind !== 'direct').map(test));
    const active = res.find((r) => r.id === s.activeProxy);
    if (!active?.streamOk) {
      const good = res.find((r) => r.streamOk);
      if (good) { await app.saveSettings({ activeProxy: good.id }); app.toast(`Switched to ${s.proxies.find((p) => p.id === good.id)?.name} - it can stream`, 'success'); }
      else app.toast('No proxy can stream right now', 'error');
    }
  }

  // Account (Google sign-in)
  let clientId = $state(app.settings?.oauthClientId ?? '');
  let clientSecret = $state('');
  let code = $state<DeviceCode | null>(null);
  let authBusy = $state(false);
  let authErr = $state('');
  let accountEl = $state<HTMLElement>();
  onMount(() => { if (app.focusAccount) { app.focusAccount = false; setTimeout(() => accountEl?.scrollIntoView({ behavior: 'smooth', block: 'start' }), 50); } });

  async function startDevice() {
    authErr = ''; code = null; authBusy = true;
    try { code = await api.authDeviceStart(clientId.trim(), clientSecret.trim()); }
    catch (e) { authErr = errText(e); }
    finally { authBusy = false; }
  }
  async function copyCode() { if (code) { try { await navigator.clipboard.writeText(code.userCode); app.toast('Code copied', 'success'); } catch {} } }
  async function signinInside() { try { await api.openSignin(); } catch (e) { authErr = errText(e); } }
  async function signOut() { await api.signOut(); app.auth = await api.authStatus(); code = null; accountName = ''; }
  $effect(() => { if (app.auth.signedIn) code = null; });

  // Default-browser sign-in (no Google Cloud setup): open login in the browser, then import its session.
  let browserName = $state('');
  let importing = $state(false);
  let accountName = $state('');
  let showAdvanced = $state(false);
  async function browserStart() {
    authErr = '';
    try { const b = await api.signinBrowserStart(); browserName = b.name; } catch (e) { authErr = errText(e); }
  }
  async function browserDone() {
    authErr = ''; importing = true;
    try {
      accountName = await api.signinBrowserImport();
      app.auth = await api.authStatus(); browserName = '';
      app.toast(`Signed in as ${accountName}`, 'success');
    } catch (e) { authErr = errText(e); }
    finally { importing = false; }
  }
  onMount(async () => { if (app.auth.signedIn) { try { accountName = (await api.accountName()) ?? ''; } catch {} } });
  async function detect() {
    try { app.settings = await api.proxyDetect(); app.toast('Local proxies detected', 'success'); } catch (e) { app.toast(errText(e), 'error'); }
  }
  function add() {
    const p: ProxyProfile = { id: `custom-${Date.now()}`, name: `${nk.toUpperCase()} ${nh}:${np}`, kind: nk, host: nh.trim(), port: Number(np) };
    app.saveSettings({ proxies: [...s.proxies, p] });
  }
  function remove(id: string) { app.saveSettings({ proxies: s.proxies.filter((p) => p.id !== id) }); }
  async function clearCache() { try { stats = await api.clearCache(); app.toast('Cache cleared', 'success'); } catch (e) { app.toast(errText(e), 'error'); } }
</script>

<div class="page">
  <h1 class="page-title">Settings</h1>

  <section class="card">
    <h2>Network</h2>
    <p class="muted small">All traffic (InnerTube, audio, images, lyrics, yt-dlp) goes through the active proxy. The UI itself never touches the internet.</p>
    <div class="plist">
      {#each s.proxies as p (p.id)}
        {@const t = tests[p.id]}
        <div class="prow" class:on={s.activeProxy === p.id}>
          <button class="radio" aria-label="Use {p.name}" onclick={() => app.saveSettings({ activeProxy: p.id })}>{#if s.activeProxy === p.id}<Check size={14} />{/if}</button>
          <div class="pmeta"><b>{p.name}</b><span class="subtle">{p.kind === 'direct' ? 'No proxy' : `${p.kind}://${p.host}:${p.port}`}</span></div>
          <span class="res">
            {#if t === 'run'}<span class="subtle">testing...</span>
            {:else if t}{#if t.ok && t.streamOk}<span class="ok">{t.latencyMs} ms • streams OK</span>{:else if t.ok}<span class="bad" title={t.error ?? ''}>{t.geoOk ? 'reachable, streams blocked' : 'region blocked'}</span>{:else}<span class="bad" title={t.error ?? ''}>failed</span>{/if}{/if}
          </span>
          <button class="btn sm" onclick={() => test(p)}>Test</button>
          {#if p.id.startsWith('custom-')}<button class="icon-btn sm" aria-label="Remove" onclick={() => remove(p.id)}><Trash2 size={15} /></button>{/if}
        </div>
      {/each}
    </div>
    <div class="addrow">
      <select class="input" bind:value={nk} aria-label="Type"><option value="http">HTTP</option><option value="socks5">SOCKS5</option></select>
      <input class="input" bind:value={nh} aria-label="Host" />
      <input class="input port" type="number" bind:value={np} aria-label="Port" />
      <button class="btn" onclick={add}><Plus size={15} /> Add</button>
      <button class="btn" onclick={detect}><Radar size={15} /> Auto-detect</button>
      <button class="btn" onclick={testAll}><Activity size={15} /> Test all & pick best</button>
    </div>
    <label class="chk"><input type="checkbox" checked={s.autoFailover} onchange={(e) => app.saveSettings({ autoFailover: (e.target as HTMLInputElement).checked })} /> Switch to the next working proxy automatically</label>
  </section>

  <section class="card" bind:this={accountEl} id="account">
    <h2>Account</h2>
    {#if app.auth.signedIn}
      <p class="small"><span class="ok">Signed in{accountName ? ` as ${accountName}` : ''}</span> <span class="muted">({app.auth.method === 'oauth' ? 'Google OAuth' : 'YouTube session'})</span></p>
      <button class="btn" onclick={signOut}><LogOut size={15} /> Sign out</button>
    {:else}
      <p class="muted small">Sign in to sync likes and see your library. Nava opens the Google sign-in page in your default browser and then imports the YouTube session from it. No Google Cloud setup needed.</p>
      <div class="addrow">
        <button class="btn grad" onclick={browserStart}><LogIn size={15} /> Sign in with Google</button>
        <button class="btn" onclick={signinInside}><ExternalLink size={15} /> Sign in inside Nava</button>
      </div>
      {#if browserName}
        <div class="code">
          <span class="small">Sign in to Google in <b>{browserName}</b> (it just opened). When music.youtube.com shows your avatar, click Done.</span>
          <div class="addrow"><button class="btn grad" onclick={browserDone} disabled={importing}><Check size={15} /> {importing ? 'Importing your session...' : 'Done'}</button></div>
        </div>
      {/if}
      {#if authErr}<p class="bad small">{authErr}</p>{/if}
      <button class="linkbtn small" onclick={() => (showAdvanced = !showAdvanced)}>{showAdvanced ? 'Hide' : 'Advanced:'} Google OAuth client (device code)</button>
      {#if showAdvanced}
      <div class="addrow">
        <input class="input wide" bind:value={clientId} placeholder="OAuth Client ID" aria-label="OAuth Client ID" spellcheck="false" />
        <input class="input wide" type="password" bind:value={clientSecret} placeholder={app.boot?.hasClientSecret ? 'Client secret (saved)' : 'Client secret'} aria-label="Client secret" />
      </div>
      <div class="addrow">
        <button class="btn" onclick={startDevice} disabled={authBusy || !clientId.trim()}><LogIn size={15} /> {authBusy ? 'Contacting Google...' : 'Get device code'}</button>
      </div>
      {#if code}
        <div class="code">
          <span class="muted small">Enter this code at <b>{code.verificationUrl}</b> (opened in your browser, code copied):</span>
          <div class="big">{code.userCode}<button class="icon-btn sm" aria-label="Copy code" onclick={copyCode}><Copy size={16} /></button></div>
          <span class="subtle small">Waiting for you to approve in the browser...</span>
        </div>
      {/if}
      {/if}
    {/if}
  </section>

  <section class="card">
    <h2>Playback</h2>
    <div class="seg">
      {#each [['saver', 'Data saver (~50 kbps)'], ['normal', 'Normal (~70 kbps)'], ['high', 'High (~160 kbps)']] as [v, l]}
        <button class:on={s.quality === v} onclick={() => app.saveSettings({ quality: v as 'saver' | 'normal' | 'high' })}>{l}</button>
      {/each}
    </div>
  </section>

  <section class="card">
    <h2>Cache</h2>
    {#if stats}
      <p class="muted small">{stats.tracks} tracks • {fmtBytes(stats.bytes)} of {fmtBytes(stats.limitBytes)} • downloaded {fmtBytes(stats.networkBytes)} • <span class="ok">saved {fmtBytes(stats.savedBytes)} by replaying from cache</span></p>
    {/if}
    <div class="addrow">
      <label class="small muted">Limit (GB) <input class="input port" type="number" min="1" value={Math.round(s.cacheLimitMb / 1024)} onchange={(e) => app.saveSettings({ cacheLimitMb: Math.max(1, Number((e.target as HTMLInputElement).value)) * 1024 })} /></label>
      <button class="btn" onclick={clearCache}>Clear cache</button>
    </div>
  </section>

  <section class="card">
    <h2>Library</h2>
    <p class="muted small">Local music folders (mp3, m4a, opus, ogg, flac, wav). They are rescanned in the background at every start{localCount !== null ? ` • ${localCount} files indexed` : ''}.</p>
    {#each s.localFolders ?? [] as f, i (f)}
      <div class="addrow">
        <span class="small ellipsis" style="flex:1">{f}</span>
        <button class="icon-btn sm" aria-label="Remove folder" title="Remove folder" onclick={() => app.saveSettings({ localFolders: s.localFolders.filter((_, j) => j !== i) }).then(rescan)}><Trash2 size={15} /></button>
      </div>
    {/each}
    <form class="addrow" onsubmit={(e) => { e.preventDefault(); addFolder(); }}>
      <input class="input" style="flex:1" placeholder="C:\Users\you\Music\Albums" bind:value={newFolder} />
      <button class="btn" type="submit" disabled={!newFolder.trim()}><Plus size={15} /> Add folder</button>
      <button class="btn" type="button" onclick={rescan} disabled={scanning}>{scanning ? 'Scanning...' : 'Rescan now'}</button>
    </form>
  </section>

  <section class="card">
    <h2>Downloads</h2>
    <div class="seg">
      <button class:on={s.downloadFormat === 'opus'} onclick={() => app.saveSettings({ downloadFormat: 'opus' })}>Opus (original, no re-encode)</button>
      <button class:on={s.downloadFormat === 'mp3'} onclick={() => app.saveSettings({ downloadFormat: 'mp3' })}>MP3 320</button>
    </div>
    <p class="muted small">Folder: {s.downloadDir}</p>
    <label class="chk"><input type="checkbox" checked={s.autoSaveLiked} onchange={(e) => app.saveSettings({ autoSaveLiked: (e.target as HTMLInputElement).checked })} /> Auto-save liked songs as MP3 (to {s.downloadDir}\Liked)</label>
  </section>

  <section class="card">
    <h2>Appearance & window</h2>
    <div class="seg">
      {#each Object.entries(ACCENTS) as [k, a]}<button class:on={s.accent === k} onclick={() => app.saveSettings({ accent: k })}><span class="sw" style:background={a.color}></span>{a.name}</button>{/each}
    </div>
    <label class="chk"><input type="checkbox" checked={s.closeToTray} onchange={(e) => app.saveSettings({ closeToTray: (e.target as HTMLInputElement).checked })} /> Close button hides Nava to the tray</label>
  </section>
  <p class="subtle small">Nava {app.boot?.version}</p>
</div>

<style>
  .card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 18px 20px; margin-bottom: 16px; max-width: 900px; }
  h2 { margin: 0 0 8px; font-size: 16px; }
  .small { font-size: 13px; }
  .plist { display: grid; gap: 6px; margin: 12px 0; }
  .prow { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 10px; background: var(--surface-2); border: 1px solid transparent; }
  .prow.on { border-color: var(--accent); }
  .radio { width: 20px; height: 20px; border-radius: 50%; border: 2px solid var(--border-strong); display: grid; place-items: center; color: #fff; }
  .prow.on .radio { background: var(--accent); border-color: var(--accent); }
  .pmeta { flex: 1; display: grid; font-size: 13px; }
  .pmeta span { font-size: 12px; }
  .res { font-size: 12px; min-width: 120px; text-align: right; }
  .ok { color: var(--turquoise); }
  .bad { color: var(--danger); }
  .btn.sm { padding: 5px 12px; font-size: 12px; }
  .addrow { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin: 8px 0; }
  .addrow .input { width: 160px; }
  .addrow .port { width: 90px; }
  .addrow .wide { width: 320px; }
  .code { display: grid; gap: 6px; margin-top: 12px; padding: 14px; border-radius: 10px; background: var(--surface-2); }
  .big { display: flex; align-items: center; gap: 10px; font-size: 32px; font-weight: 700; letter-spacing: 0.12em; font-variant-numeric: tabular-nums; color: var(--turquoise); }
  .linkbtn { color: var(--muted); text-decoration: underline; margin-top: 6px; }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 13px; margin-top: 10px; color: var(--muted); }
  .seg { display: flex; gap: 8px; flex-wrap: wrap; margin: 8px 0; }
  .seg button { padding: 8px 14px; border-radius: 999px; font-size: 13px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); display: inline-flex; align-items: center; gap: 8px; }
  .seg button.on { border-color: var(--accent); color: var(--text); background: var(--accent-soft); }
  .sw { width: 12px; height: 12px; border-radius: 50%; }
</style>
