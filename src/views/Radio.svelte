<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { RadioTower, Shuffle, RefreshCw, Play, Pause, Heart, Search, ArrowLeft, LoaderCircle, Music2, X } from '@lucide/svelte';
  import { api, errText, stationItem, isRadio, type Item, type Ref, type Section, type Station, type Mood, type MoodGroup } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import Card from '../components/Card.svelte';
  import Art from '../components/Art.svelte';
  import Skeletons from '../components/Skeletons.svelte';

  type Tab = 'foryou' | 'moods' | 'live' | 'favs';
  const TABS: { id: Tab; label: string }[] = [
    { id: 'foryou', label: 'For You' }, { id: 'moods', label: 'Moods & Genres' }, { id: 'live', label: 'Live Radio' }, { id: 'favs', label: 'Favorites' },
  ];
  const FEATURED = [
    { id: 'persian', label: 'Persian / Iran' }, { id: 'top_click', label: 'Top clicked' }, { id: 'top_vote', label: 'Top voted' },
    { id: 'lofi', label: 'Lo-fi' }, { id: 'jazz', label: 'Jazz' }, { id: 'classical', label: 'Classical' }, { id: 'news', label: 'News' },
  ];

  function store(k: string, v?: string): string | null {
    try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch { /* storage blocked */ }
    return null;
  }
  // Back / forward restore what each tab showed (lists, the open mood, live search) instead of an empty page.
  type Snap = {
    recent: Item[] | null; loved: Item[]; artists: { ref: Ref; thumb: string | null }[]; mixes: Item[];
    moods: MoodGroup[] | null; mood: Mood | null; moodSections: Section[] | null;
    stations: Station[] | null; featured: string; searched: string; query: string; by: 'name' | 'country' | 'language' | 'tag';
  };
  const snapKey = 'snap:' + JSON.stringify(app.view);
  const snap = app.getPage<Snap>(snapKey);
  const saved = store('nava.radio.tab');
  let tab = $state<Tab>(TABS.some((t) => t.id === saved) ? (saved as Tab) : 'foryou');
  function pickTab(t: Tab) { tab = t; store('nava.radio.tab', t); ensure(); }

  // ------------------------------------------------------------ For You
  let recent = $state<Item[] | null>(snap?.recent ?? null);
  let loved = $state<Item[]>(snap?.loved ?? []);
  let artists = $state<{ ref: Ref; thumb: string | null }[]>(snap?.artists ?? []);
  let mixes = $state<Item[]>(snap?.mixes ?? []);
  let forYouError = $state('');
  let busyKey = $state('');

  const yt = (i: Item) => !!i.videoId && !i.videoId.startsWith('local:') && !i.videoId.startsWith('srv:') && !isRadio(i);

  async function loadMixes() {
    const cached = app.getPage<Item[]>('radio-mixes', 30 * 60_000);
    if (cached) { mixes = cached; return; }
    try {
      const f = await api.homeFeed();
      const seen = new Set<string>();
      const out: Item[] = [];
      for (const s of f.sections) {
        const mixy = /mix|made for you|mixed for|supermix|discover|your daily/i.test(s.title);
        for (const it of s.items) {
          const pid = it.playlistId || '';
          const isMix = it.kind === 'playlist' && (/^RD(?!AMVM)/.test(pid) || mixy);
          const key = pid || it.browseId || it.title;
          if (isMix && !seen.has(key)) { seen.add(key); out.push(it); }
        }
      }
      mixes = out.slice(0, 14);
      app.setPage('radio-mixes', mixes);
    } catch { mixes = []; }
  }

  async function loadForYou() {
    forYouError = '';
    try {
      const [h, f] = await Promise.all([api.lastListened(), api.favorites().catch(() => null)]);
      const seenArtist = new Set<string>();
      recent = h.map((e) => e.item).filter(yt).filter((i) => {
        const a = (i.artists?.[0]?.name || i.subtitle || '').toLowerCase();
        if (seenArtist.has(a)) return false;
        seenArtist.add(a); return true;
      }).slice(0, 18);
      const ids = new Set(recent.map((i) => i.videoId));
      loved = (f?.tracks ?? []).filter(yt).filter((i) => !ids.has(i.videoId)).slice(0, 18);
      const refs = new Map<string, { ref: Ref; thumb: string | null }>();
      for (const i of [...recent, ...loved]) for (const a of i.artists ?? []) if (a.id && !refs.has(a.id)) refs.set(a.id, { ref: a, thumb: i.thumbnail ?? null });
      artists = [...refs.values()].slice(0, 12);
    } catch (e) { forYouError = errText(e); recent = []; }
    if (app.auth.signedIn) loadMixes(); else mixes = [];
  }

  async function startArtist(a: Ref) {
    if (!a.id || busyKey) return;
    busyKey = `a:${a.id}`;
    try {
      const q = await api.radioArtist(a.id);
      if (!q.length) throw new Error('No songs in this radio');
      await player.playList(q, 0, `radio-artist:${a.id}`);
    } catch (e) { app.toast(errText(e), 'error'); }
    finally { busyKey = ''; }
  }

  function surprise() {
    const pool = [...(recent ?? []), ...loved];
    if (pool.length) player.playRadio(pool[Math.floor(Math.random() * pool.length)], 'radio');
  }

  // ------------------------------------------------------------ Moods & Genres
  let moods = $state<MoodGroup[] | null>(snap?.moods ?? null);
  let moodError = $state('');
  let mood = $state<Mood | null>(snap?.mood ?? null);
  let moodSections = $state<Section[] | null>(snap?.moodSections ?? null);
  let moodLoading = $state(false);

  async function loadMoods() {
    moodError = '';
    try { moods = await api.radioMoods(); } catch (e) { moodError = errText(e); moods = []; }
  }
  async function openMood(m: Mood) {
    mood = m; moodSections = null; moodError = ''; moodLoading = true;
    const key = `radio-mood:${m.params}`;
    const c = app.getPage<Section[]>(key, 6 * 3600_000);
    try { moodSections = c ?? await api.radioMood(m.params); if (!c) app.setPage(key, moodSections); }
    catch (e) { moodError = errText(e); moodSections = []; }
    finally { moodLoading = false; }
  }

  // ------------------------------------------------------------ Live radio
  let stations = $state<Station[] | null>(snap?.stations ?? null);
  let featured = $state(snap?.featured ?? 'persian');
  let liveError = $state('');
  let liveLoading = $state(false);
  let query = $state(snap?.query ?? '');
  let by = $state<'name' | 'country' | 'language' | 'tag'>(snap?.by ?? 'name');
  let searched = $state(snap?.searched ?? '');
  let liveToken = 0;

  async function loadFeatured(id: string, force = false) {
    const t = ++liveToken;
    featured = id; searched = ''; liveError = ''; liveLoading = true;
    if (!force) stations = null;
    try { const l = await api.radioFeatured(id, force); if (t === liveToken) stations = l; }
    catch (e) { if (t === liveToken) { liveError = errText(e); stations = stations ?? []; } }
    finally { if (t === liveToken) liveLoading = false; }
  }
  async function doSearch() {
    const q = query.trim();
    if (!q) { loadFeatured(featured); return; }
    const t = ++liveToken;
    liveError = ''; liveLoading = true; stations = null; searched = q;
    try {
      const l = await api.radioSearch(by === 'name' ? q : null, by === 'country' ? q : null, by === 'language' ? q : null, by === 'tag' ? q : null);
      if (t === liveToken) stations = l;
    } catch (e) { if (t === liveToken) { liveError = errText(e); stations = []; } }
    finally { if (t === liveToken) liveLoading = false; }
  }
  function clearSearch() { query = ''; loadFeatured(featured); }

  // favourites (local JSON, no network)
  let favs = $state<Station[]>([]);
  let favsLoaded = $state(false);
  const favSet = $derived(new Set(favs.map((s) => s.uuid)));
  async function loadFavs() {
    try {
      favs = await api.radioFavorites();
      const m = { ...player.liked };
      for (const s of favs) m[`radio:${s.uuid}`] = true;
      player.liked = m;
    } catch { favs = []; }
    favsLoaded = true;
  }
  async function toggleFav(e: Event, s: Station) {
    e.stopPropagation();
    const on = !favSet.has(s.uuid);
    try {
      favs = await api.radioFavoriteSet($state.snapshot(s) as Station, on);
      player.liked = { ...player.liked, [`radio:${s.uuid}`]: on };
      app.toast(on ? `Saved "${s.name}" to Radio favorites` : `Removed "${s.name}" from Radio favorites`, 'success');
    } catch (err) { app.toast(errText(err), 'error'); }
  }

  function playStation(list: Station[], i: number, key: string) {
    const s = list[i];
    if (!s) return;
    if (player.current?.videoId === `radio:${s.uuid}`) { player.toggle(); return; }
    player.playList(list.map(stationItem), i, `radio-live:${key}`);
  }
  function surpriseLive(list: Station[] | null, key: string) {
    if (list?.length) playStation(list, Math.floor(Math.random() * list.length), key);
  }

  // "now playing" title read from the stream's ICY metadata
  let nowTitle = $state('');
  const curStation = $derived(isRadio(player.current) ? player.current : undefined);
  $effect(() => {
    const id = curStation?.videoId;
    nowTitle = '';
    if (!id) return;
    const u = id.slice(6);
    const tick = () => api.radioNow(u).then((t) => { if (player.current?.videoId === id) nowTitle = t ?? ''; }).catch(() => {});
    const first = setTimeout(tick, 2500);
    const h = setInterval(tick, 9000);
    return () => { clearTimeout(first); clearInterval(h); };
  });

  function subOf(s: Station): string {
    const tag = s.tags.split(',')[0]?.trim();
    const q = s.codec ? `${s.codec}${s.bitrate ? ` ${s.bitrate}k` : ''}` : '';
    return [s.countrycode || s.country, tag, q].filter(Boolean).join(' · ');
  }

  // ------------------------------------------------------------ lifecycle
  const started: Record<string, boolean> = { foryou: !!snap?.recent, moods: !!snap?.moods, live: !!snap?.stations };
  function ensure() {
    if (started[tab]) return;
    started[tab] = true;
    if (tab === 'foryou') loadForYou();
    else if (tab === 'moods') loadMoods();
    else if (tab === 'live') loadFeatured(featured);
  }
  onMount(() => { loadFavs(); ensure(); });
  onDestroy(() => app.setPage(snapKey, $state.snapshot({ recent, loved, artists, mixes, moods, mood, moodSections, stations, featured, searched, query, by })));
  let seenTick = app.refreshTick;
  $effect(() => { if (app.refreshTick !== seenTick) { seenTick = app.refreshTick; if (tab === 'foryou') loadForYou(); } });
</script>

{#snippet stationCard(s: Station, list: Station[], i: number, key: string)}
  {@const on = player.current?.videoId === `radio:${s.uuid}`}
  {@const fav = favSet.has(s.uuid)}
  <div class="scard" class:on role="button" tabindex="0" onclick={() => playStation(list, i, key)}
    onkeydown={(e) => { if (e.key === 'Enter') playStation(list, i, key); }}>
    <div class="cover">
      <Art src={s.favicon ? `radio-art:${s.favicon}` : null} size="100%" radius={14} />
      <span class="live"><i></i>LIVE</span>
      <button class="heart" class:on={fav} aria-label={fav ? 'Remove from favorites' : 'Add to favorites'} title={fav ? 'Remove from favorites' : 'Add to favorites'} onclick={(e) => toggleFav(e, s)}>
        <Heart size={16} fill={fav ? 'currentColor' : 'none'} />
      </button>
      <button class="fab" class:show={on} aria-label={on && player.playing ? 'Pause' : `Play ${s.name}`} title={on && player.playing ? 'Pause' : 'Play'}
        onclick={(e) => { e.stopPropagation(); playStation(list, i, key); }}>
        {#if on && player.loading}<LoaderCircle size={20} class="spin" />{:else if on && player.playing}<Pause size={19} fill="currentColor" />{:else}<Play size={20} fill="currentColor" />{/if}
      </button>
    </div>
    <div class="t ellipsis" title={s.name}>{s.name}</div>
    <div class="s ellipsis muted">{subOf(s)}</div>
    {#if on && nowTitle}<div class="np ellipsis"><Music2 size={12} /> {nowTitle}</div>{/if}
  </div>
{/snippet}

<div class="page">
  <header class="head">
    <div class="title"><span class="badge"><RadioTower size={20} /></span><div><h1>Radio</h1><p class="muted small">Endless YouTube Music stations and live radio from around the world.</p></div></div>
    <div class="acts">
      {#if tab === 'foryou'}
        <button class="btn primary" onclick={surprise} disabled={!recent?.length && !loved.length}><Shuffle size={15} /> Surprise me</button>
        <button class="icon-btn" aria-label="Refresh" title="Refresh" onclick={loadForYou}><RefreshCw size={17} /></button>
      {:else if tab === 'live'}
        <button class="btn primary" onclick={() => surpriseLive(stations, searched ? 'search' : featured)} disabled={!stations?.length}><Shuffle size={15} /> Surprise me</button>
        <button class="icon-btn" aria-label="Refresh stations" title="Refresh stations" onclick={() => (searched ? doSearch() : loadFeatured(featured, true))}><RefreshCw size={17} /></button>
      {/if}
    </div>
  </header>

  <nav class="tabs" aria-label="Radio sections">
    {#each TABS as t (t.id)}<button class="chip" class:on={tab === t.id} onclick={() => pickTab(t.id)}>{t.label}{#if t.id === 'favs' && favs.length}<span class="cnt">{favs.length}</span>{/if}</button>{/each}
  </nav>

  <!-- ===================== For You ===================== -->
  {#if tab === 'foryou'}
    {#if recent === null}
      <Skeletons kind="cards" count={7} />
    {:else if forYouError}
      <div class="empty"><h3>Could not build stations</h3><p>{forYouError}</p></div>
    {:else}
      {#if mixes.length}
        <h2 class="section-title first">My Mix</h2>
        <div class="grid">{#each mixes as it (it.playlistId || it.browseId || it.title)}<Card item={it} />{/each}</div>
      {/if}
      {#if artists.length}
        <h2 class="section-title" class:first={!mixes.length}>Artist radio</h2>
        <div class="artists">
          {#each artists as a (a.ref.id)}
            <button class="artist" onclick={() => startArtist(a.ref)} disabled={!!busyKey} title={`Start ${a.ref.name} radio`}>
              <span class="aart">{#if busyKey === `a:${a.ref.id}`}<span class="aspin"><LoaderCircle size={22} class="spin" /></span>{/if}<Art src={a.thumb} size={72} round /></span>
              <span class="aname ellipsis">{a.ref.name}</span><span class="muted small">Radio</span>
            </button>
          {/each}
        </div>
      {/if}
      {#if recent.length}<h2 class="section-title" class:first={!mixes.length && !artists.length}>From your recent plays</h2><div class="grid">{#each recent as it (it.videoId)}<Card item={it} />{/each}</div>{/if}
      {#if loved.length}<h2 class="section-title">From your favourites</h2><div class="grid">{#each loved as it (it.videoId)}<Card item={it} />{/each}</div>{/if}
      {#if !recent.length && !loved.length && !mixes.length}
        <div class="empty"><div class="glyph"><RadioTower size={24} /></div><h3>No stations yet</h3><p>Play or star a few songs and your stations appear here. Live radio and moods work right away.</p>
          <div class="row2"><button class="btn" onclick={() => pickTab('live')}>Live radio</button><button class="btn" onclick={() => pickTab('moods')}>Moods &amp; Genres</button></div></div>
      {/if}
    {/if}

  <!-- ===================== Moods & Genres ===================== -->
  {:else if tab === 'moods'}
    {#if mood}
      <button class="back" onclick={() => { mood = null; moodSections = null; moodError = ''; }}><ArrowLeft size={16} /> All moods &amp; genres</button>
      <h2 class="section-title first">{mood.title}</h2>
      {#if moodLoading}<Skeletons kind="cards" count={7} />
      {:else if moodError}<div class="empty"><h3>Could not open this mood</h3><p>{moodError}</p><button class="btn" onclick={() => mood && openMood(mood)}>Try again</button></div>
      {:else if !moodSections?.length}<div class="empty"><h3>Nothing here right now</h3></div>
      {:else}
        {#each moodSections as sec, si (si)}
          {#if sec.title}<h3 class="sub-title">{sec.title}</h3>{/if}
          <div class="grid">{#each sec.items as it, ii (ii)}<Card item={it} />{/each}</div>
        {/each}
      {/if}
    {:else if moods === null}
      <Skeletons kind="cards" count={10} />
    {:else if moodError || !moods.length}
      <div class="empty"><h3>Could not load moods</h3><p>{moodError || 'YouTube Music returned nothing.'}</p><button class="btn" onclick={loadMoods}>Try again</button></div>
    {:else}
      {#each moods as g, gi (g.title + gi)}
        <h2 class="section-title" class:first={gi === 0}>{g.title}</h2>
        <div class="moods">
          {#each g.moods as m (m.params)}
            <button class="mood" style:--mc={m.color ?? 'var(--accent)'} onclick={() => openMood(m)}>{m.title}</button>
          {/each}
        </div>
      {/each}
    {/if}

  <!-- ===================== Live Radio ===================== -->
  {:else if tab === 'live'}
    <form class="search" onsubmit={(e) => { e.preventDefault(); doSearch(); }}>
      <div class="sbox"><Search size={16} />
        <input class="sin" placeholder={`Search stations by ${by}`} bind:value={query} aria-label="Search stations" />
        {#if query}<button type="button" class="icon-btn sm" aria-label="Clear" onclick={clearSearch}><X size={15} /></button>{/if}
      </div>
      <select class="input" bind:value={by} aria-label="Search by">
        <option value="name">Name</option><option value="country">Country</option><option value="language">Language</option><option value="tag">Tag / genre</option>
      </select>
      <button class="btn" type="submit">Search</button>
    </form>
    <div class="pills" role="group" aria-label="Featured lists">
      {#each FEATURED as f (f.id)}<button class="pill" class:on={!searched && featured === f.id} onclick={() => { query = ''; loadFeatured(f.id); }}>{f.label}</button>{/each}
    </div>
    {#if curStation}
      <div class="nowbar"><span class="live big"><i></i>LIVE</span><span class="ellipsis"><b>{curStation.title}</b>{#if nowTitle} <span class="muted">· {nowTitle}</span>{/if}</span></div>
    {/if}
    {#if searched}<p class="muted small">Results for "{searched}"</p>{/if}
    {#if stations === null || (liveLoading && !stations.length)}
      <Skeletons kind="cards" count={10} />
    {:else if liveError && !stations.length}
      <div class="empty"><h3>Could not reach the station directory</h3><p>{liveError}</p><button class="btn" onclick={() => (searched ? doSearch() : loadFeatured(featured, true))}>Try again</button></div>
    {:else if !stations.length}
      <div class="empty"><div class="glyph"><RadioTower size={24} /></div><h3>No stations found</h3><p>Try another word, or pick one of the lists above.</p></div>
    {:else}
      {#if liveError}<p class="muted small">Showing saved stations: {liveError}</p>{/if}
      <div class="sgrid">{#each stations as s, i (s.uuid)}{@render stationCard(s, stations, i, searched ? 'search' : featured)}{/each}</div>
    {/if}
    <p class="credit muted small">Station directory: Radio Browser (community data, radio-browser.info). HLS-only stations are hidden.</p>

  <!-- ===================== Favorites ===================== -->
  {:else}
    {#if !favsLoaded}
      <Skeletons kind="cards" count={6} />
    {:else if !favs.length}
      <div class="empty"><div class="glyph"><Heart size={24} /></div><h3>No favorite stations yet</h3><p>Tap the heart on a live station (or in the player) to keep it here.</p><button class="btn" onclick={() => pickTab('live')}>Find live radio</button></div>
    {:else}
      <div class="sgrid">{#each favs as s, i (s.uuid)}{@render stationCard(s, favs, i, 'favs')}{/each}</div>
    {/if}
  {/if}
</div>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 14px; flex-wrap: wrap; }
  .title { display: flex; align-items: center; gap: 14px; }
  .title h1 { margin: 0; font-size: 30px; letter-spacing: -0.01em; }
  .title p { margin: 2px 0 0; }
  .small { font-size: 13px; }
  .badge { width: 44px; height: 44px; border-radius: 12px; display: grid; place-items: center; background: var(--accent-soft); color: var(--accent); }
  .acts { display: flex; gap: 8px; align-items: center; }
  .tabs { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 6px; }
  .cnt { font-size: 11px; font-weight: 700; padding: 0 6px; border-radius: 999px; background: rgba(255, 255, 255, 0.14); }
  .section-title.first { margin-top: 18px; }
  .sub-title { font-size: 15px; font-weight: 600; margin: 22px 0 8px; color: var(--muted); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(168px, 1fr)); gap: 6px; }
  .row2 { display: flex; gap: 8px; margin-top: 6px; }
  .back { display: inline-flex; align-items: center; gap: 6px; margin-top: 14px; color: var(--muted); font-weight: 600; font-size: 13px; }
  .back:hover { color: var(--text); }

  .artists { display: flex; gap: 14px; overflow-x: auto; padding: 4px 2px 10px; }
  .artist { flex: none; width: 96px; display: grid; justify-items: center; gap: 4px; padding: 8px 4px; border-radius: 14px; text-align: center; }
  .artist:hover:not(:disabled) { background: rgba(255, 255, 255, 0.045); }
  .aart { position: relative; display: block; }
  .aspin { position: absolute; inset: 0; z-index: 1; display: grid; place-items: center; border-radius: 50%; background: rgba(0, 0, 0, 0.5); color: #fff; }
  .aname { font-size: 13px; font-weight: 600; max-width: 100%; }

  .moods { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 10px; }
  .mood { text-align: left; padding: 16px 14px; border-radius: 10px; font-weight: 600; font-size: 14px; background: var(--surface); border: 1px solid var(--border);
    border-left: 5px solid var(--mc); transition: background 0.15s var(--ease), transform 0.15s var(--ease); }
  .mood:hover { background: var(--surface-2); transform: translateY(-1px); }

  .search { display: flex; gap: 8px; align-items: center; margin: 14px 0 12px; flex-wrap: wrap; }
  .sbox { flex: 1; min-width: 220px; display: flex; align-items: center; gap: 8px; padding: 0 10px; height: 38px; border-radius: var(--radius-sm); background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); }
  .sbox:focus-within { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
  .sin { flex: 1; background: transparent; border: 0; outline: none; color: var(--text); min-width: 0; }
  .pills { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 14px; }
  .pill { padding: 6px 14px; border-radius: 999px; font-size: 12.5px; font-weight: 600; background: var(--surface); border: 1px solid var(--border); color: var(--muted); }
  .pill:hover { color: var(--text); background: var(--surface-2); }
  .pill.on { background: var(--accent-soft); color: var(--accent); border-color: transparent; }
  .nowbar { display: flex; align-items: center; gap: 12px; padding: 10px 14px; margin-bottom: 14px; border-radius: 12px; background: var(--accent-soft); border: 1px solid var(--border); min-width: 0; }

  .sgrid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 8px; }
  .scard { padding: 10px; border-radius: 14px; cursor: pointer; min-width: 0; content-visibility: auto; contain-intrinsic-size: auto 270px; transition: background 0.2s var(--ease); }
  .scard:hover, .scard.on { background: rgba(255, 255, 255, 0.045); }
  .cover { position: relative; aspect-ratio: 1; margin-bottom: 10px; }
  .cover :global(.art) { aspect-ratio: 1; height: auto !important; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35); }
  .live { position: absolute; left: 8px; top: 8px; display: inline-flex; align-items: center; gap: 5px; padding: 2px 7px; border-radius: 5px; font-size: 10px; font-weight: 800; letter-spacing: 0.08em; color: #fff; background: rgba(214, 40, 57, 0.92); }
  .live i { width: 6px; height: 6px; border-radius: 50%; background: #fff; animation: pulse 1.6s ease-in-out infinite; }
  .live.big { position: static; flex: none; }
  .heart { position: absolute; right: 8px; top: 8px; width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; color: #fff; background: rgba(0, 0, 0, 0.55); opacity: 0; transition: opacity 0.15s var(--ease); }
  .scard:hover .heart, .heart.on, .heart:focus-visible { opacity: 1; }
  .heart.on { color: var(--accent); }
  .fab { position: absolute; right: 8px; bottom: 8px; width: 42px; height: 42px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45); opacity: 0; transform: translateY(6px); transition: opacity 0.2s var(--ease), transform 0.2s var(--ease); }
  .scard:hover .fab, .scard:focus-within .fab, .fab:focus-visible, .fab.show { opacity: 1; transform: none; }
  .fab :global(.spin), .aspin :global(.spin) { animation: rspin 0.9s linear infinite; }
  .t { font-weight: 600; font-size: 14px; }
  .scard.on .t { color: var(--accent); }
  .s { font-size: 12.5px; margin-top: 2px; }
  .np { display: flex; align-items: center; gap: 4px; font-size: 12px; margin-top: 4px; color: var(--accent); }
  .credit { margin-top: 26px; }
  @keyframes pulse { 50% { opacity: 0.35; } }
  @keyframes rspin { to { transform: rotate(360deg); } }
</style>
