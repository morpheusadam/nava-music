<script lang="ts">
  import { onMount } from 'svelte';
  import { Radar, Plus, Trash2, Check, Copy, LogIn, LogOut, ExternalLink, Activity, Sparkles, ArchiveRestore, Search, UserRound, Network, Play, MicVocal, Library, Server, HardDriveDownload, Palette, Cat, Info, RotateCcw, X, SlidersHorizontal, Gauge, ThumbsDown, Bot, DatabaseBackup } from '@lucide/svelte';
  import { api, errText, fmtBytes, type CacheStats, type BrowserChoice, type CleanupRules, type VisualizerSettings, type DeviceCode, type ProxyProfile, type ProxyTest } from '../lib/api';
  import { app, ACCENTS } from '../lib/state.svelte';
  import VizPicker from '../components/VizPicker.svelte';
  import LyricsSettings from '../components/settings/LyricsSettings.svelte';
  import PetSettings from '../components/settings/PetSettings.svelte';
  import ServersSettings from '../components/settings/ServersSettings.svelte';
  import SoundSettings from '../components/settings/SoundSettings.svelte';
  import AiSettings from '../components/settings/AiSettings.svelte';
  import BackupSettings from '../components/settings/BackupSettings.svelte';
  import AboutSettings from '../components/settings/AboutSettings.svelte';
  import { defaultSound } from '../lib/audiofx';
  import type { Settings as SettingsT } from '../lib/api';

  let { section = '' }: { section?: string } = $props();

  // Category nav + search. Keywords cover every label inside a category, so search finds any setting.
  const CATS = [
    { id: 'account', label: 'Account', icon: UserRound, kw: 'account sign in google login oauth youtube session browser sign out client device code' },
    { id: 'network', label: 'Network', icon: Network, kw: 'network proxy socks http v2ray failover test detect direct port host latency' },
    { id: 'playback', label: 'Playback', icon: Play, kw: 'playback quality audio data saver normal high bitrate kbps' },
    { id: 'sound', label: 'Sound', icon: SlidersHorizontal, kw: 'sound extra sound volume boost 300 equalizer eq bass clarity loudness normalization normalize night mode stereo width effects fx reverb echo 8d nightcore slowed lofi karaoke vocal remover pitch speed chorus flanger phaser tremolo distortion presets headphones speakers' },
    { id: 'lyrics', label: 'Lyrics', icon: MicVocal, kw: 'lyrics translation persian farsi gemini dualyrics bilingual key api translate' },
    { id: 'library', label: 'Library', icon: Library, kw: 'library local folders files music scan rescan smart cleanup remove skipped unplayed grace restore' },
    { id: 'servers', label: 'Servers', icon: Server, kw: 'server navidrome subsonic home lan scrobble transcode opus mp3 bitrate password' },
    { id: 'storage', label: 'Downloads & cache', icon: HardDriveDownload, kw: 'downloads download cache storage opus mp3 320 folder liked auto save limit gb clear' },
    { id: 'appearance', label: 'Appearance', icon: Palette, kw: 'appearance theme accent color colour mint pink pomegranate visualizer sensitivity auto gain style tray window close' },
    { id: 'pet', label: 'Pet', icon: Cat, kw: 'pet cat neko oneko shiba fox kitsune tanuki panda bunny penguin hamster mochi dragon mood desktop companion size chase mouse' },
    { id: 'performance', label: 'Performance', icon: Gauge, kw: 'performance low resource mode cpu ram memory battery fps frame rate light fast' },
    { id: 'ai', label: 'AI assistant', icon: Bot, kw: 'ai assistant chat gemini model provider mcp claude desktop cursor agent control api' },
    { id: 'backup', label: 'Backup', icon: DatabaseBackup, kw: 'backup restore export import save settings favourites favorites playlists history liked disliked radio files merge replace folder' },
    { id: 'about', label: 'About', icon: Info, kw: 'about version nava credits licence license update github telegram website developer support donate sponsor' },
  ] as const;
  type CatId = (typeof CATS)[number]['id'];
  const valid = (x: string): x is CatId => CATS.some((c) => c.id === x);
  let cat = $state<CatId>(valid(section) ? section : app.focusAccount ? 'account' : 'account');
  $effect(() => { if (valid(section)) cat = section; });
  let q = $state('');
  const terms = $derived(q.trim().toLowerCase().split(/\s+/).filter(Boolean));
  const hits = $derived(terms.length ? CATS.filter((c) => terms.every((t) => (c.label.toLowerCase() + ' ' + c.kw).includes(t))).map((c) => c.id) : []);
  const show = (id: CatId) => (terms.length ? hits.includes(id) : cat === id);
  function pickCat(id: CatId) { cat = id; q = ''; document.getElementById('main-scroll')?.scrollTo({ top: 0 }); }

  // Instant save: every change saves at once; a short toast confirms it.
  let seen: unknown = app.settings;
  let saveT: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const cur = app.settings;
    if (cur === seen) return;
    seen = cur;
    clearTimeout(saveT);
    saveT = setTimeout(() => app.toast('Saved', 'success'), 350);
  });

  // Reset a section to the built-in defaults (same values as a fresh install).
  const DEFAULTS: Partial<Record<CatId, () => Partial<SettingsT>>> = {
    playback: () => ({ quality: 'normal' }),
    sound: () => ({ sound: defaultSound() }),
    lyrics: () => ({ translateLyrics: true, lyricsUseDualyrics: true }),
    library: () => ({ cleanup: { enabled: true, unplayedDays: 20, minUnfinished: 8, maxCompletionPct: 30, graceDays: 14 } }),
    storage: () => ({ downloadFormat: 'opus', autoSaveLiked: true, cacheLimitMb: 5120 }),
    appearance: () => ({ accent: 'mint', closeToTray: true, visualizer: { ...$state.snapshot(s.visualizer), enabled: true, style: 'bars', sensitivity: 1, autoGain: true, fullLyrics: true, height: 140, randomPerSong: false } }),
    pet: () => ({ pet: { enabled: true, kind: 'shiba', size: 1, chaseMouse: true, moodReactive: true, debug: false } }),
    network: () => ({ autoFailover: true }),
    performance: () => ({ performance: { lowResource: false, vizFps: 30 } }),
  };
  async function reset(id: CatId) {
    const label = CATS.find((c) => c.id === id)?.label ?? id;
    if (!confirm(`Reset ${label} to the default settings?`)) return;
    await app.saveSettings(DEFAULTS[id]!());
  }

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
  onMount(() => { if (app.focusAccount) { app.focusAccount = false; cat = 'account'; q = ''; } });
  $effect(() => { if (app.focusAccount) { app.focusAccount = false; cat = 'account'; q = ''; } });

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
    } catch (e) {
      // Browser cookie import failed (e.g. Chrome's app-bound encryption): fall back to the in-app sign-in window.
      authErr = `Could not import the session from ${browserName || 'the browser'}: ${errText(e)} Opening sign-in inside Nava instead.`;
      app.toast('Browser import failed - opening sign-in inside Nava', 'info');
      browserName = '';
      try { await api.openSignin(); } catch (e2) { authErr = errText(e2); }
    }
    finally { importing = false; }
  }
  let browsers = $state<BrowserChoice | null>(null);
  onMount(() => { api.signinBrowsers().then((b) => (browsers = b)).catch(() => {}); });
  async function pickBrowser(id: string) {
    await app.saveSettings({ signinBrowser: id });
    try { browsers = await api.signinBrowsers(); } catch {}
  }
  // Smart cleanup rules.
  const rules = $derived(s.cleanup);
  function setRule(k: keyof CleanupRules, v: number | boolean) { app.saveSettings({ cleanup: { ...$state.snapshot(s.cleanup), [k]: v } as CleanupRules }); }
  function setViz(p: Partial<VisualizerSettings>) { app.saveSettings({ visualizer: { ...$state.snapshot(s.visualizer), ...p } as VisualizerSettings }); }
  let cleaning = $state(false);
  async function cleanupNow() {
    cleaning = true;
    try { const n = await api.cleanupRun(); const r = await api.cleanupRemoved(); app.removedCount = r.length; if (n) app.playlistsTick++; app.toast(n ? `Cleanup removed ${n} song${n === 1 ? '' : 's'}` : 'Nothing to clean up', 'success'); }
    catch (e) { app.toast(errText(e), 'error'); }
    finally { cleaning = false; }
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

<div class="page settings">
  <aside class="snav" aria-label="Settings categories">
    <h1 class="page-title">Settings</h1>
    <label class="sbox"><Search size={15} /><input placeholder="Search settings" bind:value={q} aria-label="Search settings" spellcheck="false" />{#if q}<button class="clr" aria-label="Clear search" onclick={() => (q = '')}><X size={14} /></button>{/if}</label>
    <nav>
      {#each CATS as c (c.id)}
        {@const Icon = c.icon}
        <button class="snav-item" class:on={!terms.length && cat === c.id} class:hit={terms.length > 0 && hits.includes(c.id)} aria-current={!terms.length && cat === c.id ? 'page' : undefined} onclick={() => pickCat(c.id)}><Icon size={17} /><span>{c.label}</span></button>
      {/each}
    </nav>
  </aside>
  <div class="sbody">
    {#if terms.length && !hits.length}
      <div class="empty"><div class="glyph"><Search size={22} /></div><h3>No setting matches "{q}"</h3><p>Try a simpler word, like proxy, lyrics, cache or colour.</p></div>
    {/if}
    {#if show('account')}
      <div class="group" id="set-account">
        <header class="ghead"><div><h2>Account</h2><p class="muted small">Sign in to sync likes, playlists and your personalized home.</p></div></header>
  <section class="card" bind:this={accountEl}>
    {#if app.auth.signedIn}
      <p class="small"><span class="ok">Signed in{accountName ? ` as ${accountName}` : ''}</span> <span class="muted">({app.auth.method === 'oauth' ? 'Google OAuth' : 'YouTube session'})</span></p>
      <button class="btn" onclick={signOut}><LogOut size={15} /> Sign out</button>
    {:else}
      <p class="muted small">Sign in to sync likes and see your library. Nava opens the Google sign-in page in the browser below and then imports the YouTube session from it. If that browser blocks the import (new Chrome versions do), Nava opens its own sign-in window instead. No Google Cloud setup needed.</p>
      {#if browsers?.browsers.length}
        <label class="field">Sign-in browser
          <select class="input" value={browsers.selected ?? ''} onchange={(e) => pickBrowser((e.target as HTMLSelectElement).value)}>
            {#each browsers.browsers as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
          </select>
          {#if browsers.profile}<span class="subtle small">profile: {browsers.profile}</span>{/if}
        </label>
      {/if}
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
      </div>
    {/if}
    {#if show('network')}
      <div class="group" id="set-network">
        <header class="ghead"><div><h2>Network</h2><p class="muted small">Every request goes through the active proxy; the window itself never touches the internet.</p></div><button class="btn sm ghost" onclick={() => reset('network')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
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
      </div>
    {/if}
    {#if show('playback')}
      <div class="group" id="set-playback">
        <header class="ghead"><div><h2>Playback</h2><p class="muted small">How songs stream.</p></div><button class="btn sm ghost" onclick={() => reset('playback')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
    <p class="muted small">Audio quality for YouTube Music streams. Higher quality uses more data; cached songs replay with zero data.</p>
    <div class="seg">
      {#each [['saver', 'Data saver (~50 kbps)'], ['normal', 'Normal (~70 kbps)'], ['high', 'High (~160 kbps)']] as [v, l]}
        <button class:on={s.quality === v} onclick={() => app.saveSettings({ quality: v as 'saver' | 'normal' | 'high' })}>{l}</button>
      {/each}
    </div>
  </section>
      </div>
    {/if}
    {#if show('sound')}
      <div class="group" id="set-sound">
        <header class="ghead"><div><h2>Sound</h2><p class="muted small">Extra Sound (boost, equalizer, loudness) and live effects. Everything is built from native audio nodes and applies instantly.</p></div><button class="btn sm ghost" onclick={() => reset('sound')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
    <SoundSettings />
  </section>
      </div>
    {/if}
    {#if show('lyrics')}
      <div class="group" id="set-lyrics">
        <header class="ghead"><div><h2>Lyrics</h2><p class="muted small">Synced lyrics with an optional Persian translation line.</p></div><button class="btn sm ghost" onclick={() => reset('lyrics')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
    <LyricsSettings />
  </section>
      </div>
    {/if}
    {#if show('library')}
      <div class="group" id="set-library">
        <header class="ghead"><div><h2>Library</h2><p class="muted small">Your local music folders and the automatic cleanup of stale songs.</p></div><button class="btn sm ghost" onclick={() => reset('library')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
    <h3 class="ctitle">Local folders</h3>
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
    <h3 class="ctitle">Import playlists</h3>
    <p class="muted small">Bring a Spotify playlist into Nava: Spicetify export, Exportify CSV or a public playlist link. Songs are matched on YouTube Music.</p>
    <div class="addrow"><button class="btn" onclick={() => app.go({ name: 'import' })}>Import a playlist</button></div>
  </section>
  <section class="card">
    <h3 class="ctitle">Smart cleanup</h3>
    <p class="muted small">Keeps Favorites, Liked and your playlists fresh. Removed songs go to <button class="linkbtn" onclick={() => app.go({ name: 'removed' })}>Removed by cleanup</button> for 60 days and come back with one click. Songs marked <b>Never auto-remove</b> and songs added in the last {rules.graceDays} days are never touched.</p>
    <label class="chk"><input type="checkbox" checked={rules.enabled} onchange={(e) => setRule('enabled', (e.target as HTMLInputElement).checked)} /> Run Smart cleanup once a day at startup</label>
    <div class="rules">
      <label>Remove songs not played for <input class="input num" type="number" min="1" max="3650" value={rules.unplayedDays} onchange={(e) => setRule('unplayedDays', Math.max(1, Number((e.target as HTMLInputElement).value) || 20))} /> days</label>
      <label>Remove songs skipped at least <input class="input num" type="number" min="1" max="999" value={rules.minUnfinished} onchange={(e) => setRule('minUnfinished', Math.max(1, Number((e.target as HTMLInputElement).value) || 8))} /> times with under <input class="input num" type="number" min="1" max="100" value={rules.maxCompletionPct} onchange={(e) => setRule('maxCompletionPct', Math.min(100, Math.max(1, Number((e.target as HTMLInputElement).value) || 30)))} /> % finished</label>
      <label>Never touch songs added in the last <input class="input num" type="number" min="0" max="365" value={rules.graceDays} onchange={(e) => setRule('graceDays', Math.max(0, Number((e.target as HTMLInputElement).value) || 0))} /> days</label>
    </div>
    <div class="addrow">
      <button class="btn" onclick={cleanupNow} disabled={cleaning}><Sparkles size={15} /> {cleaning ? 'Cleaning...' : 'Run now'}</button>
      <button class="btn" onclick={() => app.go({ name: 'removed' })}><ArchiveRestore size={15} /> Removed by cleanup{app.removedCount ? `  (${app.removedCount})` : ''}</button>
      <button class="btn" onclick={() => app.go({ name: 'blocked' })}><ThumbsDown size={15} /> Disliked songs</button>
    </div>
    {#if app.auth.signedIn}<p class="subtle small">Removing a liked song also un-likes it on YouTube Music; Restore likes it again.</p>{/if}
  </section>
      </div>
    {/if}
    {#if show('servers')}
      <div class="group" id="set-servers">
        <header class="ghead"><div><h2>Servers</h2><p class="muted small">Your own music server (Navidrome or any Subsonic server) on your home network.</p></div></header>
  <section class="card">
    <ServersSettings />
  </section>
      </div>
    {/if}
    {#if show('storage')}
      <div class="group" id="set-storage">
        <header class="ghead"><div><h2>Downloads & cache</h2><p class="muted small">Saved files and the play-as-you-go cache that makes replays free.</p></div><button class="btn sm ghost" onclick={() => reset('storage')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
    <h3 class="ctitle">Downloads</h3>
    <div class="seg">
      <button class:on={s.downloadFormat === 'opus'} onclick={() => app.saveSettings({ downloadFormat: 'opus' })}>Opus (original, no re-encode)</button>
      <button class:on={s.downloadFormat === 'mp3'} onclick={() => app.saveSettings({ downloadFormat: 'mp3' })}>MP3 320</button>
    </div>
    <p class="muted small">Folder: {s.downloadDir}</p>
    <label class="chk"><input type="checkbox" checked={s.autoSaveLiked} onchange={(e) => app.saveSettings({ autoSaveLiked: (e.target as HTMLInputElement).checked })} /> Auto-save liked songs as MP3 (to {s.downloadDir}\Liked)</label>
  </section>
  <section class="card">
    <h3 class="ctitle">Cache</h3>
    {#if stats}
      <p class="muted small">{stats.tracks} tracks • {fmtBytes(stats.bytes)} of {fmtBytes(stats.limitBytes)} • downloaded {fmtBytes(stats.networkBytes)} • <span class="ok">saved {fmtBytes(stats.savedBytes)} by replaying from cache</span></p>
    {/if}
    <div class="addrow">
      <label class="small muted">Limit (GB) <input class="input port" type="number" min="1" value={Math.round(s.cacheLimitMb / 1024)} onchange={(e) => app.saveSettings({ cacheLimitMb: Math.max(1, Number((e.target as HTMLInputElement).value)) * 1024 })} /></label>
      <button class="btn" onclick={clearCache}>Clear cache</button>
    </div>
  </section>
      </div>
    {/if}
    {#if show('appearance')}
      <div class="group" id="set-appearance">
        <header class="ghead"><div><h2>Appearance</h2><p class="muted small">Colours, visualizer and window behaviour.</p></div><button class="btn sm ghost" onclick={() => reset('appearance')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
    <h3 class="ctitle">Accent colour</h3>
    <p class="muted small">Accent colour for buttons, the active page and progress bars. Mint is the default; the original pink is still here.</p>
    <div class="seg">
      {#each Object.entries(ACCENTS) as [k, a]}<button class:on={s.accent === k} onclick={() => app.saveSettings({ accent: k })}><span class="sw" style:background={a.color}></span>{a.name}</button>{/each}
    </div>
  </section>
  <section class="card">
    <h3 class="ctitle">Visualizer</h3>
    <label class="chk"><input type="checkbox" checked={s.visualizer.enabled} onchange={(e) => setViz({ enabled: (e.target as HTMLInputElement).checked })} /> Show the audio visualizer above the player bar (F = full screen)</label>
    <p class="subtle">Drag the strip's top edge or Ctrl+wheel to resize · V cycles Small / Medium / Half / Full / Visualizer only · Shift+V next style</p>
    <VizPicker inline />
    <div class="rules">
      <label>Sensitivity <input type="range" min="0.3" max="2.5" step="0.1" value={s.visualizer.sensitivity} onchange={(e) => setViz({ sensitivity: Number((e.target as HTMLInputElement).value) })} /> <span class="subtle">{s.visualizer.sensitivity.toFixed(1)}×</span></label>
      <label class="chk"><input type="checkbox" checked={s.visualizer.autoGain} onchange={(e) => setViz({ autoGain: (e.target as HTMLInputElement).checked })} /> Auto-gain (keeps quiet and loud songs at a similar height)</label>
      <label class="chk"><input type="checkbox" checked={s.visualizer.fullLyrics} onchange={(e) => setViz({ fullLyrics: (e.target as HTMLInputElement).checked })} /> Show the synced lyrics line in full screen</label>
    </div>
  </section>
  <section class="card">
    <h3 class="ctitle">Window</h3>
    <label class="chk"><input type="checkbox" checked={s.closeToTray} onchange={(e) => app.saveSettings({ closeToTray: (e.target as HTMLInputElement).checked })} /> Close button hides Nava to the tray</label>
  </section>
      </div>
    {/if}
    {#if show('pet')}
      <div class="group" id="set-pet">
        <header class="ghead"><div><h2>Pet</h2><p class="muted small">A small kawaii friend on the player bar that feels the music with you.</p></div><button class="btn sm ghost" onclick={() => reset('pet')}><RotateCcw size={14} /> Reset section</button></header>
  <section class="card">
    <PetSettings />
  </section>
      </div>
    {/if}
    {#if show('performance')}
      <div class="group" id="set-performance">
        <header class="ghead"><div><h2>Performance</h2><p class="muted small">Keep Nava light on CPU, memory and battery.</p></div><button class="btn sm ghost" onclick={() => reset('performance')}><RotateCcw size={14} /> Reset section</button></header>
        <section class="card">
          <label class="row-toggle">
            <span><b>Low resource mode</b><small>No visualizer animation, a still pet, and no fetching of upcoming tracks in advance. Playback itself is unchanged.</small></span>
            <input type="checkbox" class="switch" checked={!!s.performance?.lowResource} onchange={(e) => app.saveSettings({ performance: { ...$state.snapshot(s.performance), lowResource: (e.target as HTMLInputElement).checked } })} />
          </label>
          <div class="block">
            <b>Visualizer frame rate</b>
            <div class="perf-seg">
              {#each [[30, '30 fps (lighter)'], [60, '60 fps (smoother)']] as [v, l] (v)}<button class="chip" class:on={(s.performance?.vizFps ?? 30) === v} onclick={() => app.saveSettings({ performance: { ...$state.snapshot(s.performance), vizFps: v as number } })}>{l}</button>{/each}
            </div>
          </div>
          <small class="subtle">Animations pause by themselves while the window is minimized or hidden.</small>
        </section>
      </div>
    {/if}
    {#if show('ai')}
      <div class="group" id="set-ai">
        <header class="ghead"><div><h2>AI assistant</h2><p class="muted small">Chat with Nava, and let other AI apps control it.</p></div></header>
        <section class="card"><AiSettings /></section>
      </div>
    {/if}
    {#if show('backup')}
      <div class="group" id="set-backup">
        <header class="ghead"><div><h2>Backup</h2><p class="muted small">Save your library and settings to a file, or restore them.</p></div></header>
        <section class="card"><BackupSettings /></section>
      </div>
    {/if}
    {#if show('about')}
      <div class="group" id="set-about">
        <header class="ghead"><div><h2>About</h2><p class="muted small">Version, links, credits and how to support Nava.</p></div></header>
        <AboutSettings />
      </div>
    {/if}
  </div>
</div>

<style>
  .settings { display: grid; grid-template-columns: 230px minmax(0, 1fr); gap: 32px; align-items: start; }
  .snav { position: sticky; top: 0; display: grid; gap: 10px; }
  .snav .page-title { margin: 0 0 6px; }
  .sbox { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 10px 0 12px; border-radius: 10px; background: var(--surface); border: 1px solid var(--border); color: var(--subtle); }
  .sbox:focus-within { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
  .sbox input { flex: 1; min-width: 0; background: none; border: 0; outline: 0; color: var(--text); font-size: 13.5px; }
  .clr { display: grid; color: var(--subtle); }
  .snav nav { display: grid; gap: 2px; margin-top: 4px; }
  .snav-item { position: relative; display: flex; align-items: center; gap: 12px; padding: 9px 12px; border-radius: 8px; color: var(--muted); font-size: 13.5px; font-weight: 500; text-align: start; transition: background 0.15s, color 0.15s; }
  .snav-item:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .snav-item.on { color: var(--accent); background: var(--accent-soft); font-weight: 600; }
  .snav-item.hit { color: var(--text); }
  .snav-item.hit::after { content: ''; width: 6px; height: 6px; border-radius: 50%; background: var(--accent); margin-inline-start: auto; }
  .sbody { min-width: 0; max-width: 880px; padding-top: 4px; }
  .group { margin-bottom: 28px; }
  .ghead { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; margin-bottom: 14px; }
  .ghead h2 { font-family: var(--font-display); font-size: 22px; font-weight: 700; margin: 0 0 4px; }
  .ghead p { margin: 0; }
  .ghost { background: transparent; color: var(--muted); flex: none; }
  .ghost:hover { color: var(--text); }
  .ctitle { margin: 0 0 6px; font-size: 14.5px; font-weight: 600; }
  .card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 18px 20px; margin-bottom: 14px; }
  h2 { margin: 0 0 8px; font-size: 16px; }
  @media (max-width: 900px) { .settings { grid-template-columns: 1fr; } .snav { position: static; } .snav nav { grid-auto-flow: column; overflow-x: auto; } }
  .small { font-size: 13px; }
  .plist { display: grid; gap: 6px; margin: 12px 0; }
  .prow { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 10px; background: var(--surface-2); border: 1px solid transparent; }
  .prow.on { border-color: var(--accent); }
  .radio { width: 20px; height: 20px; border-radius: 50%; border: 2px solid var(--border-strong); display: grid; place-items: center; color: var(--on-accent); }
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
  .rules { display: grid; gap: 10px; margin: 10px 0 12px; font-size: 13.5px; }
  .rules label { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .num { width: 76px; height: 32px; }
  .field { display: flex; align-items: center; gap: 10px; margin: 8px 0 10px; font-size: 13.5px; }
  .field select { min-width: 180px; }
  h2 :global(svg) { vertical-align: -2px; color: var(--saffron); }
  .perf-seg { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 6px; }
</style>
