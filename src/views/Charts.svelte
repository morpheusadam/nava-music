<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { TrendingUp, Play, Pause, Shuffle, RefreshCw, ListPlus, Heart, ArrowUp, ArrowDown, Minus, Globe, Ellipsis } from '@lucide/svelte';
  import { api, errText, fmtTime, type ChartEntry, type ChartList, type ChartRef, type ChartsPage, type Item } from '../lib/api';
  import { app, player, hoverResolve } from '../lib/state.svelte';
  import Art from '../components/Art.svelte';
  import Skeletons from '../components/Skeletons.svelte';

  type Tab = 'picks' | 'songs' | 'videos' | 'trending' | 'artists' | 'genres';
  const TABS: { id: Tab; label: string }[] = [
    { id: 'picks', label: 'Best of' },
    { id: 'songs', label: 'Top Songs' }, { id: 'videos', label: 'Top Videos' }, { id: 'trending', label: 'Trending' },
    { id: 'artists', label: 'Top Artists' }, { id: 'genres', label: 'Genres' },
  ];
  const ROW = 58; // 56px row + 2px gap (fixed height so the list can be windowed)
  const ORDER: Record<string, number> = { songs: 0, daily: 1, weekly: 2, trending: 3, videos: 4, live: 5, genre: 6 };

  function store(k: string, v?: string): string | null {
    try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch { /* storage blocked */ }
    return null;
  }

  // Curated lists built from the best community playlists (backend charts.rs PICKS; same ids).
  const PICKS: ChartRef[] = ([
    ['persian', 'Best Persian'], ['kurdish', 'Best Kurdish (Sorani)'], ['spanish', 'Best Spanish'], ['classical', 'Classical masterpieces'],
    ['golden', 'American golden era'], ['my-english', 'My English classics (2003-13)'], ['my-persian', 'My Persian classics (1380s)'], ['my-kurdish', 'My Kurdish classics'],
  ] as const).map(([id, title]) => ({ id: `pick:${id}`, title, kind: 'pick', tab: 'picks', thumbnail: null }));

  // v2: Global (mostly Indian hits) is no longer the default; open on "Best of" and the US chart once.
  if (!store('nava.charts.v2')) {
    if ((store('nava.charts.country') || 'ZZ') === 'ZZ') store('nava.charts.country', 'US');
    store('nava.charts.tab', 'picks');
    store('nava.charts.v2', '1');
  }
  let country = $state(store('nava.charts.country') || 'US');
  let tab = $state<Tab>((store('nava.charts.tab') as Tab) || 'picks');
  // Back / forward show the last chart at once (no empty page while it refetches).
  type Snap = { country: string; page: ChartsPage; lists: Record<string, ChartList>; chosen: Record<string, string> };
  const snapKey = 'snap:' + JSON.stringify(app.view);
  const snap0 = app.getPage<Snap>(snapKey);
  const snap = snap0 && snap0.country === country ? snap0 : undefined;
  let page = $state<ChartsPage | null>(snap?.page ?? null);
  let pageError = $state('');
  let lists = $state<Record<string, ChartList>>(snap?.lists ?? {});
  let chosen = $state<Record<string, string>>(snap?.chosen ?? {}); // tab -> chart id
  let listLoading = $state(false);
  let listError = $state('');
  let refreshing = $state(false);
  let saving = $state(false);
  let loadToken = 0;

  async function loadPage(force = false) {
    const t = ++loadToken;
    pageError = '';
    if (force) refreshing = true;
    try {
      const p = await api.chartsPage(country, force);
      if (t !== loadToken) return;
      page = p;
      if (force) lists = {};
      // Keep the saved tab only when it has something to show.
      if (!tabHas(tab)) tab = (TABS.find((x) => tabHas(x.id))?.id ?? 'songs');
      await loadList(force);
    } catch (e) {
      if (t === loadToken) pageError = errText(e);
    } finally {
      if (t === loadToken) refreshing = false;
    }
  }

  function chartsOf(t: Tab): ChartRef[] {
    if (t === 'picks') return PICKS;
    if (!page) return [];
    if (t === 'artists') return [];
    const src = t === 'genres' ? page.genres : page.charts.filter((c) => c.tab === t);
    return [...src].sort((a, b) => (ORDER[a.kind] ?? 9) - (ORDER[b.kind] ?? 9));
  }
  function tabHas(t: Tab): boolean { return t === 'artists' ? !!page?.artists.length : chartsOf(t).length > 0; }

  const tabCharts = $derived(chartsOf(tab));
  const activeId = $derived(tab === 'artists' ? '' : (chosen[tab] && tabCharts.some((c) => c.id === chosen[tab]) ? chosen[tab] : tabCharts[0]?.id ?? ''));
  const list = $derived(activeId ? lists[activeId] : undefined);
  const entries = $derived<ChartEntry[]>(tab === 'artists' ? page?.artists ?? [] : list?.entries ?? []);
  const hero = $derived(entries[0]);

  async function loadList(force = false) {
    const id = activeId;
    if (!id) return;
    if (lists[id] && !force) return;
    listLoading = true; listError = '';
    try {
      const l = id.startsWith('pick:') ? await api.chartPick(id.slice(5), force) : await api.chartList(id, force);
      lists = { ...lists, [id]: l };
    } catch (e) {
      if (id === activeId) listError = errText(e);
    } finally { if (id === activeId) listLoading = false; }
  }

  function pickTab(t: Tab) {
    if (t === tab) return;
    tab = t; store('nava.charts.tab', t);
    listError = '';
    loadList();
  }
  function pickChart(id: string) { chosen = { ...chosen, [tab]: id }; listError = ''; loadList(); }
  function pickCountry(e: Event) {
    country = (e.currentTarget as HTMLSelectElement).value;
    store('nava.charts.country', country);
    page = null; lists = {};
    loadPage();
  }
  async function refresh() { await loadPage(true); }

  function pillLabel(c: ChartRef): string {
    const n = page?.countryName;
    let t = c.title;
    if (n) t = t.replace(new RegExp(`\\s*[-–]?\\s*${n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*$`), '');
    return t.trim() || c.title;
  }

  const countries = $derived.by(() => {
    const cs = [...(page?.countries ?? [])];
    cs.sort((a, b) => (a.code === 'ZZ' ? -1 : b.code === 'ZZ' ? 1 : a.name.localeCompare(b.name)));
    return cs;
  });

  function ago(sec?: number): string {
    if (!sec) return '';
    const m = Math.max(0, Math.round((Date.now() / 1000 - sec) / 60));
    if (m < 2) return 'just now';
    if (m < 60) return `${m} min ago`;
    const h = Math.round(m / 60);
    return h < 24 ? `${h} h ago` : `${Math.round(h / 24)} d ago`;
  }
  const stamp = $derived(tab === 'artists' ? page?.fetchedAt : list?.fetchedAt ?? page?.fetchedAt);
  const stale = $derived(tab === 'artists' ? page?.stale : list?.stale || page?.stale);

  // ---- playback (never navigates away)
  const tracks = $derived(tab === 'artists' ? [] : entries.map((e) => e.item).filter((i) => i.videoId));
  const sourceKey = $derived(`chart:${country}:${activeId}`);
  const listPlaying = $derived(player.source === sourceKey && !!player.current);

  function playAll() {
    if (listPlaying) { player.toggle(); return; }
    if (tracks.length) player.playList(tracks, 0, sourceKey);
  }
  function shuffleAll() {
    if (!tracks.length) return;
    player.shuffle = true;
    player.playList(tracks, Math.floor(Math.random() * tracks.length), sourceKey);
  }
  function playRow(i: number) {
    const it = entries[i]?.item;
    if (!it) return;
    if (tab === 'artists') { playArtist(it); return; }
    if (player.current?.videoId === it.videoId) { player.toggle(); return; }
    player.playList(tracks, Math.max(0, tracks.indexOf(it)), sourceKey);
  }
  async function playArtist(it: Item) {
    try {
      if (it.playlistId) {
        const q = await api.upNext('', it.playlistId);
        if (q.length) { player.playList(q, 0, `chart-artist:${it.browseId}`); return; }
      }
      await player.playCollection(it);
    } catch (e) { app.toast(errText(e), 'error'); }
  }

  async function addToLibrary() {
    if (saving || !tracks.length) return;
    saving = true;
    try {
      const name = `${list?.title || 'Chart'}`;
      const p = await api.playlistCreate(name, null, $state.snapshot(tracks) as Item[]);
      app.playlistsTick++;
      app.toast(`Saved "${name}" to your playlists (${p.count} songs)`, 'success');
    } catch (e) { app.toast(errText(e), 'error'); }
    finally { saving = false; }
  }

  // ---- simple windowing of long lists
  let scroller: HTMLElement | null = null;
  let listEl = $state<HTMLElement>();
  let range = $state({ a: 0, b: 40 });
  const total = $derived(entries.length);
  let raf = 0;
  function recalc() {
    raf = 0;
    if (!scroller || !listEl) return;
    const off = scroller.getBoundingClientRect().top - listEl.getBoundingClientRect().top;
    const a = Math.max(0, Math.floor(off / ROW) - 6);
    const b = Math.min(total, Math.ceil((off + scroller.clientHeight) / ROW) + 6);
    if (a !== range.a || b !== range.b) range = { a, b };
  }
  const onScroll = () => { if (!raf) raf = requestAnimationFrame(recalc); };
  onMount(() => {
    if (snap) loadList(); else loadPage();
    scroller = document.getElementById('main-scroll');
    scroller?.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll);
    return () => { if (page) app.setPage(snapKey, $state.snapshot({ country, page, lists, chosen })); scroller?.removeEventListener('scroll', onScroll); window.removeEventListener('resize', onScroll); if (raf) cancelAnimationFrame(raf); };
  });
  $effect(() => { void total; void listEl; void tab; tick().then(recalc); });
  const slice = $derived(entries.slice(range.a, Math.max(range.a, Math.min(range.b, total))));
</script>

<div class="page">
  <header class="head">
    <div class="title"><span class="badge"><TrendingUp size={20} /></span><div><h1>Top Charts</h1><p class="muted small">{tab === 'picks' ? 'Hand-picked best-of lists, built from the most popular playlists on YouTube Music.' : 'What the world is playing on YouTube Music right now.'}</p></div></div>
    <div class="acts">
      {#if tab !== 'picks'}<label class="pick"><Globe size={15} />
        <select class="input" value={country} onchange={pickCountry} aria-label="Country">
          {#if !countries.length}<option value={country}>{country === 'ZZ' ? 'Global' : country}</option>{/if}
          {#each countries as c (c.code)}<option value={c.code}>{c.name}</option>{/each}
        </select>
      </label>{/if}
      <button class="icon-btn" aria-label="Refresh charts" title="Refresh charts" onclick={refresh} disabled={refreshing}><span class="rot" class:on={refreshing}><RefreshCw size={17} /></span></button>
    </div>
  </header>

  {#if pageError && !page}
    <div class="empty"><h3>Could not load the charts</h3><p>{pageError}</p><button class="btn" onclick={() => loadPage()}>Try again</button></div>
  {:else if !page}
    <Skeletons kind="header" />
    <Skeletons kind="list" count={10} />
  {:else}
    <nav class="tabs" aria-label="Chart type">
      {#each TABS as t (t.id)}
        {#if tabHas(t.id) || t.id === tab}
          <button class="chip" class:on={tab === t.id} onclick={() => pickTab(t.id)}>{t.label}</button>
        {/if}
      {/each}
    </nav>

    {#if tabCharts.length > 1}
      <div class="pills" role="group" aria-label="Charts">
        {#each tabCharts as c (c.id)}
          <button class="pill" class:on={c.id === activeId} onclick={() => pickChart(c.id)}>{pillLabel(c)}</button>
        {/each}
      </div>
    {/if}

    {#if !tabHas(tab)}
      <div class="empty"><div class="glyph"><TrendingUp size={24} /></div><h3>No chart here</h3><p>YouTube Music has no {TABS.find((x) => x.id === tab)?.label.toLowerCase()} for {page.countryName || 'this country'} right now.</p></div>
    {:else if listLoading && !entries.length}
      <Skeletons kind="header" />
      <Skeletons kind="list" count={10} />
    {:else if listError && !entries.length}
      <div class="empty"><h3>Could not load this chart</h3><p>{listError}</p><button class="btn" onclick={() => loadList(true)}>Try again</button></div>
    {:else if hero}
      <section class="hero">
        <div class="cover"><Art src={hero.item.thumbnail} size="100%" radius={14} round={tab === 'artists'} /></div>
        <div class="hinfo">
          <div class="no1"><span class="rank1">#1</span>
            {#if hero.movement === 'new'}<span class="mv new">NEW</span>{:else if hero.movement === 'up'}<span class="mv up"><ArrowUp size={13} /> up</span>{:else if hero.movement === 'down'}<span class="mv down"><ArrowDown size={13} /> down</span>{/if}
          </div>
          <h2 class="ellipsis2">{hero.item.title}</h2>
          <p class="muted ellipsis">{tab === 'artists' ? hero.item.subtitle : hero.item.artists.map((a) => a.name).join(', ') || hero.item.subtitle}</p>
          <div class="hbtns">
            {#if tab === 'artists'}
              <button class="btn primary" onclick={() => playRow(0)}><Play size={16} fill="currentColor" /> Play artist radio</button>
            {:else}
              <button class="btn primary" onclick={playAll} disabled={!tracks.length}>
                {#if listPlaying && player.playing}<Pause size={16} fill="currentColor" /> Pause{:else}<Play size={16} fill="currentColor" /> Play all{/if}
              </button>
              <button class="btn" onclick={shuffleAll} disabled={!tracks.length}><Shuffle size={15} /> Shuffle</button>
              <button class="btn" onclick={addToLibrary} disabled={saving || !tracks.length} title="Save this chart as a playlist"><ListPlus size={15} /> Add to library</button>
            {/if}
          </div>
          {#if stamp}<p class="muted small stamp">Updated {ago(stamp)}{stale ? ' (offline copy, refresh failed)' : ''}</p>{/if}
        </div>
      </section>

      <div class="list" bind:this={listEl} role="list">
        {#if range.a > 0}<div style:height={`${range.a * ROW}px`} aria-hidden="true"></div>{/if}
        {#each slice as e, k (range.a + k)}
          {@const i = range.a + k}
          {@const it = e.item}
          {@const cur = tab === 'artists' ? false : !!it.videoId && player.current?.videoId === it.videoId}
          <div class="row" class:cur role="listitem" ondblclick={() => playRow(i)}
            onpointerenter={() => hoverResolve(it.videoId ? it : null)} onpointerleave={() => hoverResolve(null)}
            oncontextmenu={(ev) => { if (it.videoId) app.openMenu(ev, it); }}>
            <div class="rk"><span class="no">{e.rank}</span>
              {#if e.movement === 'up'}<span class="mv up" title="Moved up"><ArrowUp size={13} /></span>
              {:else if e.movement === 'down'}<span class="mv down" title="Moved down"><ArrowDown size={13} /></span>
              {:else if e.movement === 'new'}<span class="mv new" title="New entry">NEW</span>
              {:else if e.movement === 'same'}<span class="mv same" title="Unchanged"><Minus size={13} /></span>{/if}
            </div>
            <div class="lead">
              <Art src={it.thumbnail} size={44} radius={tab === 'artists' ? 22 : 6} />
              <button class="play" aria-label={cur && player.playing ? 'Pause' : 'Play'} title={cur && player.playing ? 'Pause' : 'Play'} onclick={() => playRow(i)}>
                {#if cur && player.playing}<Pause size={18} fill="currentColor" />{:else}<Play size={18} fill="currentColor" />{/if}
              </button>
            </div>
            <div class="meta">
              {#if tab === 'artists' && it.browseId}
                <button class="name ellipsis link" class:accent={cur} onclick={() => app.open(it)}>{it.title}</button>
              {:else}
                <div class="name ellipsis" class:accent={cur}>{it.title}</div>
              {/if}
              <div class="sub ellipsis muted">
                {#if tab === 'artists'}{it.subtitle}{:else}
                  {#each it.artists as a, ai}{#if ai > 0}<span>, </span>{/if}{#if a.id}<span class="link" role="link" tabindex="-1" onclick={() => app.go({ name: 'artist', id: a.id! })} onkeydown={() => {}}>{a.name}</span>{:else}<span>{a.name}</span>{/if}{:else}{it.subtitle}{/each}
                {/if}
              </div>
            </div>
            <div class="right">
              {#if it.videoId}
                {@const lk = !!player.liked[it.videoId]}
                <button class="icon-btn sm heart" class:on={lk} aria-label={lk ? 'Unlike' : 'Like'} onclick={() => player.toggleLike(it)}><Heart size={16} fill={lk ? 'currentColor' : 'none'} /></button>
                <button class="icon-btn sm more" aria-label="More actions" aria-haspopup="menu" onclick={(ev) => app.openMenu(ev, it)}><Ellipsis size={17} /></button>
              {/if}
              <span class="dur muted">{it.duration ? fmtTime(it.duration) : ''}</span>
            </div>
          </div>
        {/each}
        {#if range.b < total}<div style:height={`${(total - range.b) * ROW}px`} aria-hidden="true"></div>{/if}
      </div>
      {#if listLoading}<p class="muted small center">Updating...</p>{/if}
    {/if}
  {/if}
</div>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 18px; flex-wrap: wrap; }
  .title { display: flex; align-items: center; gap: 14px; }
  .title h1 { margin: 0; font-size: 30px; letter-spacing: -0.01em; }
  .title p { margin: 2px 0 0; }
  .small { font-size: 13px; }
  .badge { width: 44px; height: 44px; border-radius: 12px; display: grid; place-items: center; background: var(--accent-soft); color: var(--accent); }
  .acts { display: flex; gap: 8px; align-items: center; }
  .pick { display: inline-flex; align-items: center; gap: 8px; color: var(--muted); }
  .pick select { min-width: 190px; color: var(--text); }
  .tabs, .pills { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 14px; }
  .pill { padding: 6px 14px; border-radius: 999px; font-size: 12.5px; font-weight: 600; background: var(--surface); border: 1px solid var(--border); color: var(--muted); }
  .pill:hover { color: var(--text); background: var(--surface-2); }
  .pill.on { background: var(--accent-soft); color: var(--accent); border-color: transparent; }
  .hero { display: flex; gap: 26px; align-items: flex-end; padding: 18px; border-radius: 18px; margin-bottom: 18px;
    background: linear-gradient(120deg, var(--accent-soft), transparent 70%), var(--surface); border: 1px solid var(--border); }
  .cover { width: 190px; height: 190px; flex: none; box-shadow: 0 14px 36px rgba(0, 0, 0, 0.45); border-radius: 14px; }
  .cover :global(.art) { height: 100% !important; }
  .hinfo { min-width: 0; display: grid; gap: 6px; }
  .hinfo h2 { margin: 0; font-size: 30px; letter-spacing: -0.015em; line-height: 1.12; }
  .hinfo p { margin: 0; }
  .ellipsis2 { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .no1 { display: flex; align-items: center; gap: 10px; }
  .rank1 { font-weight: 800; font-size: 13px; letter-spacing: 0.08em; color: var(--accent); }
  .hbtns { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 8px; }
  .stamp { margin-top: 6px; }
  .mv { display: inline-flex; align-items: center; gap: 2px; font-size: 10.5px; font-weight: 700; }
  .mv.up { color: #3ddc84; }
  .mv.down { color: #ff6b6b; }
  .mv.same { color: var(--subtle); }
  .mv.new { color: var(--on-accent); background: var(--accent); padding: 1px 6px; border-radius: 4px; letter-spacing: 0.04em; }
  .list { display: grid; gap: 2px; align-content: start; }
  .row { display: grid; grid-template-columns: 62px auto minmax(0, 1fr) auto; align-items: center; gap: 14px; height: 56px; padding: 0 10px; border-radius: 10px; transition: background 0.15s var(--ease); }
  .row:hover { background: rgba(255, 255, 255, 0.045); }
  .row.cur { background: var(--accent-soft); }
  .rk { display: flex; align-items: center; justify-content: flex-end; gap: 6px; }
  .no { font-variant-numeric: tabular-nums; font-weight: 700; font-size: 15px; color: var(--muted); min-width: 24px; text-align: right; }
  .lead { position: relative; display: flex; }
  .play { position: absolute; inset: 0; border-radius: 6px; display: grid; place-items: center; color: #fff; background: rgba(0, 0, 0, 0.55); opacity: 0; transition: opacity 0.15s var(--ease); }
  .row:hover .play, .row.cur .play, .play:focus-visible { opacity: 1; }
  .meta { min-width: 0; }
  .name { font-weight: 600; font-size: 14px; text-align: left; display: block; max-width: 100%; }
  .name.accent { color: var(--accent); }
  .sub { font-size: 13px; margin-top: 2px; }
  .right { display: flex; align-items: center; gap: 6px; }
  .heart, .more { opacity: 0; }
  .row:hover .heart, .row:hover .more, .heart.on, .heart:focus-visible, .more:focus-visible { opacity: 1; }
  .heart.on { color: var(--accent); }
  .dur { font-variant-numeric: tabular-nums; font-size: 13px; min-width: 40px; text-align: right; }
  .center { text-align: center; margin-top: 10px; }
  .rot { display: grid; }
  .rot.on { animation: chart-spin 0.9s linear infinite; }
  @keyframes chart-spin { to { transform: rotate(360deg); } }
  @media (max-width: 760px) {
    .hero { flex-direction: column; align-items: flex-start; }
    .row { grid-template-columns: 44px auto minmax(0, 1fr) auto; }
  }
</style>
