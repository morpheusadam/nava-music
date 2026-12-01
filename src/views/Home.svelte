<script lang="ts" module>
  // Last good feed per page / chip / account: going back shows it instantly (no refetch on a weak link).
  const feeds: Record<string, { at: number; sections: import('../lib/api').Section[]; chips: import('../lib/api').Chip[]; account: string | null; cont: string | null }> = {};
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { WifiOff, RefreshCw, Sparkles, Play, Pause, Bookmark, Share2, TrendingUp, Shapes, RadioTower, ArrowRight, LoaderCircle } from '@lucide/svelte';
  import { api, errText, img, type Section, type Chip, type Item, type PlaylistInfo } from '../lib/api';
  import { app, player, listResolve, collectionKey } from '../lib/state.svelte';
  import Shelf from '../components/Shelf.svelte';
  import Skeletons from '../components/Skeletons.svelte';
  import SponsorCard from '../components/sponsor/SponsorCard.svelte';

  let { feed = 'home' }: { feed?: 'home' | 'explore' | 'charts' } = $props();
  let chip = $state<string | null>(null);
  const key = $derived(`${feed}:${app.auth.signedIn ? 'me' : 'anon'}:${chip ?? ''}`);
  let sections = $state<Section[] | null>(null);
  let chips = $state<Chip[]>([]);
  let account = $state<string | null>(null);
  let error = $state('');
  let loading = $state(false);
  /** Infinite scroll: next-page token of the Home feed, page loading flag, pages fetched. */
  let cont = $state<string | null>(null);
  let more = $state(false);
  let pages = 0;

  const hour = new Date().getHours();
  const greet = hour < 5 ? 'Late night vibes' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening';

  /** Shows the cached feed at once; refetches when forced or older than 30 min. Old content stays visible while loading. */
  async function load(force = false) {
    const k = key;
    const c = feeds[k];
    if (c) { sections = c.sections; chips = c.chips.length ? c.chips : chips; account = c.account; cont = c.cont; }
    else if (force || k !== shownKey) { cont = null; }
    shownKey = k;
    if (!force && c && c.sections.length && Date.now() - c.at < 30 * 60_000) return;
    error = ''; loading = true;
    try {
      let s: Section[], ch: Chip[] = [], acc: string | null = null, next: string | null = null;
      if (feed === 'explore') s = await api.explore();
      else if (feed === 'charts') s = await api.browseFeed('FEmusic_charts');
      else { const f = await api.homeFeed(chip); s = f.sections; ch = f.chips; acc = f.account ?? null; next = f.continuation ?? null; }
      if (k !== key) return;
      sections = s; account = acc; cont = next; pages = 0;
      const qp = s.find((x) => /quick picks/i.test(x.title)) ?? s[0];
      if (qp) listResolve(qp.items);
      if (ch.length) chips = ch;
      if (s.length) feeds[k] = { at: Date.now(), sections: s, chips: ch.length ? ch : chips, account: acc, cont: next };
    } catch (e) {
      if (!sections) error = errText(e);
      else app.toast(`Could not refresh: ${errText(e)}`, 'error');
      api.log('warn', `home load failed: ${errText(e)}`);
    } finally { loading = false; }
  }
  let shownKey = '';
  onMount(() => { load(); if (feed === 'home') loadMixes(); });

  /** Next page of the YouTube feed, appended in YouTube's order. */
  async function loadMore() {
    if (!cont || more || loading || pages >= 15) return;
    const k = key, t = cont;
    more = true;
    try {
      const p = await api.homeMore(t);
      if (k !== key || !sections) return;
      pages++;
      sections = [...sections, ...p.sections];
      cont = p.continuation && p.continuation !== t ? p.continuation : null;
      const c = feeds[k];
      if (c) { c.sections = sections; c.cont = cont; }
    } catch (e) {
      cont = null;
      api.log('warn', `home more failed: ${errText(e)}`);
    } finally { more = false; }
    // Short pages: keep filling while the sentinel is still on screen.
    if (cont && sentinelOn) queueMicrotask(loadMore);
  }
  let sentinelOn = false;
  function sentinel(el: HTMLElement) {
    const io = new IntersectionObserver((es) => { sentinelOn = es.some((e) => e.isIntersecting); if (sentinelOn) loadMore(); },
      { root: document.getElementById('main-scroll'), rootMargin: '900px 0px' });
    io.observe(el);
    return { destroy: () => io.disconnect() };
  }

  // ---- Feature banner, Discover More, Made for you (all from real data) ----
  const all = $derived((sections ?? []).flatMap((x) => x.items));
  const isColl = (i: Item) => !!collectionKey(i) && i.kind !== 'artist';
  /** Feature: the first album / playlist / mix in the feed, else the first song. */
  const hero = $derived(all.find((i) => isColl(i) && i.thumbnail) ?? all.find((i) => i.videoId && i.thumbnail) ?? null);
  const heroSection = $derived(hero ? (sections ?? []).find((x) => x.items.includes(hero))?.title ?? '' : '');
  const pics = $derived(all.filter((i) => i.thumbnail && i !== hero).map((i) => i.thumbnail!));
  const heroKey = $derived(hero ? collectionKey(hero) : null);
  const heroActive = $derived(!!hero && (heroKey ? player.source === heroKey && !!player.current : player.current?.videoId === hero.videoId));
  const heroBusy = $derived(!!heroKey && player.sourceLoading === heroKey);

  /** Bigger cover for the banner (YouTube image URLs carry their size). */
  function big(u?: string | null): string {
    if (!u) return '';
    if (/=w\d+-h\d+/.test(u)) return u.replace(/=w\d+-h\d+[^&?#]*/, '=w720-h720-l90-rj');
    if (/=s\d+/.test(u)) return u.replace(/=s\d+[^&?#]*/, '=s720');
    return u;
  }
  function playHero() {
    if (!hero) return;
    if (heroActive) { player.toggle(); return; }
    if (heroKey) player.playCollection(hero); else player.playRadio(hero);
  }
  let saving = $state(false);
  async function saveHero() {
    if (!hero || saving) return;
    if (hero.videoId && !heroKey) { player.toggleFavorite(hero); return; }
    saving = true;
    try {
      const pid = hero.playlistId || hero.browseId || '';
      const tracks = hero.kind === 'album' || hero.kind === 'single' || hero.kind === 'ep' ? (await api.album(hero.browseId!)).tracks
        : /^(RD|VLRD)/.test(pid) ? await api.upNext('', pid.replace(/^VL/, '')) : (await api.playlist(pid)).tracks;
      const p = await api.playlistCreate(hero.title, null, tracks.filter((t) => t.videoId));
      app.playlistsTick++;
      app.toast(`Saved "${hero.title}" to your playlists (${p.count} songs)`, 'success');
    } catch (e) { app.toast(errText(e), 'error'); }
    finally { saving = false; }
  }
  function linkOf(i: Item): string {
    if (i.videoId && !collectionKey(i)) return `https://music.youtube.com/watch?v=${i.videoId}`;
    if (i.playlistId) return `https://music.youtube.com/playlist?list=${i.playlistId.replace(/^VL/, '')}`;
    if (i.browseId) return `https://music.youtube.com/browse/${i.browseId}`;
    return i.videoId ? `https://music.youtube.com/watch?v=${i.videoId}` : '';
  }
  async function shareHero() {
    if (!hero) return;
    const url = linkOf(hero);
    try { await navigator.clipboard.writeText(url); app.toast('Link copied', 'success'); } catch { app.toast(url, 'info'); }
  }

  const discover = $derived([
    { view: 'charts' as const, title: 'Top charts', text: 'What the world plays right now', icon: TrendingUp, pic: pics[0] },
    { view: 'explore' as const, title: 'Genres & moods', text: 'New releases, moods and every genre', icon: Shapes, pic: pics[3] },
    { view: 'radio' as const, title: 'Radio for you', text: 'Endless stations from songs you love', icon: RadioTower, pic: pics[6] },
  ]);

  let mixes = $state<PlaylistInfo[]>([]);
  let mixBusy = $state('');
  async function loadMixes() {
    try { mixes = (await api.playlists()).filter((p) => p.smart && p.count > 0); } catch { mixes = []; }
  }
  async function playMix(e: Event, p: PlaylistInfo) {
    e.stopPropagation();
    if (player.source === `local:${p.id}` && player.current) { player.toggle(); return; }
    mixBusy = p.id;
    try { const c = await api.playlistGet(p.id); await player.playList(c.tracks, 0, `local:${p.id}`); }
    catch (err) { app.toast(errText(err), 'error'); }
    finally { mixBusy = ''; }
  }

  // F5 / Ctrl+R and sign-in / sign-out (App bumps refreshTick and clears page caches).
  let seenTick = app.refreshTick;
  $effect(() => { if (app.refreshTick !== seenTick) { seenTick = app.refreshTick; chip = null; load(true); if (feed === 'home') loadMixes(); } });

  function pick(c: Chip) {
    chip = chip !== null && chip === (c.params ?? null) ? null : c.params ?? null;
    load();
  }

  // Pull-down feel: scrolling up hard while already at the top refreshes.
  let pull = $state(0);
  let pullT: ReturnType<typeof setTimeout> | undefined;
  function onWheel(e: WheelEvent) {
    const m = document.getElementById('main-scroll');
    if (!m || m.scrollTop > 0 || e.deltaY >= 0 || loading) { pull = 0; return; }
    pull = Math.min(100, pull - e.deltaY / 4);
    clearTimeout(pullT);
    pullT = setTimeout(() => (pull = 0), 350);
    if (pull >= 100) { pull = 0; load(true); }
  }
</script>

<div class="page" onwheel={onWheel}>
  <div class="pull" style:height="{pull * 0.4}px" style:opacity={pull / 100} aria-hidden="true"><RefreshCw size={16} style="transform: rotate({pull * 3.6}deg)" /></div>
  <div class="head">
    <div>
      <h1 class="page-title">{feed === 'explore' ? 'Genres & moods' : feed === 'charts' ? 'Top charts' : greet}</h1>
      {#if feed === 'home' && account}<p class="pers"><Sparkles size={13} /> Personalized for {account}</p>{/if}
    </div>
    <button class="icon-btn" class:spinning={loading} aria-label="Refresh" title="Refresh (F5)" onclick={() => load(true)} disabled={loading}><RefreshCw size={18} /></button>
  </div>
  {#if error && !sections}
    <div class="empty">
      <div class="glyph"><WifiOff size={24} /></div>
      <h3>Could not load {feed === 'explore' ? 'Genres & moods' : feed === 'charts' ? 'Top charts' : 'Home'}</h3><p>{error}</p>
      <button class="btn" onclick={() => load(true)}><RefreshCw size={15} /> Retry</button>
    </div>
  {:else if !sections}
    {#if feed === 'home'}<div class="chips" aria-hidden="true">{#each Array(8) as _, i (i)}<div class="skeleton" style="height:32px;width:{70 + (i % 3) * 18}px;border-radius:999px;flex:none"></div>{/each}</div>{/if}
    <div class="skeleton" style="height:22px;width:220px;border-radius:6px;margin:10px 0 16px"></div>
    <Skeletons kind="cards" count={7} />
  {:else if !sections.length}
    <div class="empty"><h3>Nothing here yet</h3><p>YouTube Music returned an empty feed through this proxy.</p><button class="btn" onclick={() => load(true)}><RefreshCw size={15} /> Retry</button></div>
  {:else}
    {#if feed === 'home' && chips.length}
      <div class="chips" role="toolbar" aria-label="Moods and genres">
        {#each chips as c (c.title)}
          <button class="chip" class:on={chip !== null && chip === (c.params ?? null)} onclick={() => pick(c)}>{c.title}</button>
        {/each}
      </div>
    {/if}

    <div class="feed" class:stale={loading}>
      {#each sections as s, i (i)}
        <div class="vshelf"><Shelf section={s} /></div>
        {#if i === 1 && feed === 'home' && !chip}<SponsorCard />{/if}
      {/each}
    </div>
    {#if feed === 'home' && cont}
      <div class="sentinel" use:sentinel aria-hidden="true"></div>
    {/if}
    {#if more}
      <div class="more" aria-label="Loading more">
        <div class="skeleton" style="height:22px;width:200px;border-radius:6px;margin:22px 0 14px"></div>
        <Skeletons kind="cards" count={7} />
      </div>
    {/if}
    {#if feed === 'home' && !chip && !cont}
      <div class="ours">
    {#if hero}
      <section class="hero" aria-label="Featured">
        <div class="hero-art" aria-hidden="true"><img src={img(big(hero.thumbnail))} alt="" draggable="false" /></div>
        <div class="hero-body">
          <span class="tag">{heroSection || 'Featured'}</span>
          <h2 class="hero-title" dir="auto">{hero.title}</h2>
          <p class="hero-sub" dir="auto">{hero.subtitle}</p>
          <div class="hero-actions">
            <button class="play-pill" onclick={playHero} aria-label={heroActive && player.playing ? 'Pause' : 'Play'}>
              {#if heroBusy}<LoaderCircle size={17} class="spin" />{:else if heroActive && player.playing}<Pause size={17} fill="currentColor" />{:else}<Play size={17} fill="currentColor" />{/if}
              {heroActive && player.playing ? 'PAUSE' : 'PLAY'}
            </button>
            <button class="round" onclick={saveHero} disabled={saving} aria-label={hero.videoId && !heroKey ? 'Add to Favourites' : 'Save to your playlists'} title={hero.videoId && !heroKey ? 'Add to Favourites' : 'Save to your playlists'}>
              <Bookmark size={18} fill={hero.videoId && player.fav[hero.videoId] ? 'currentColor' : 'none'} />
            </button>
            <button class="round" onclick={shareHero} aria-label="Copy link" title="Copy link"><Share2 size={18} /></button>
          </div>
        </div>
      </section>

      <h2 class="section-title">Discover more</h2>
      <div class="discover">
        {#each discover as d (d.view)}
          {@const Icon = d.icon}
          <button class="dcard" onclick={() => app.go({ name: d.view })}>
            {#if d.pic}<img src={img(d.pic)} alt="" loading="lazy" decoding="async" draggable="false" />{/if}
            <span class="dshade"></span>
            <span class="dicon"><Icon size={18} /></span>
            <span class="dtext"><b>{d.title}</b><small>{d.text}</small></span>
            <span class="darrow"><ArrowRight size={18} /></span>
          </button>
        {/each}
      </div>
    {/if}

    {#if mixes.length}
      <h2 class="section-title">Made for you</h2>
      <div class="wide">
        {#each mixes as p (p.id)}
          {@const on = player.source === `local:${p.id}` && !!player.current}
          <div class="wcard" role="button" tabindex="0" onclick={() => app.go({ name: 'localplaylist', id: p.id })} onkeydown={(e) => { if (e.key === 'Enter') app.go({ name: 'localplaylist', id: p.id }); }}>
            <div class="stack" aria-hidden="true">
              {#each (p.covers?.length ? p.covers : p.thumbnail ? [p.thumbnail] : []).slice(0, 3) as c, i (c)}
                <img src={img(c)} alt="" loading="lazy" decoding="async" draggable="false" style="--i:{i}" />
              {/each}
            </div>
            <div class="wtext"><b class="ellipsis">{p.name}</b><small>{p.count} songs · updates itself</small></div>
            <button class="wplay" aria-label={on && player.playing ? 'Pause' : `Play ${p.name}`} onclick={(e) => playMix(e, p)}>
              {#if mixBusy === p.id}<LoaderCircle size={17} class="spin" />{:else if on && player.playing}<Pause size={17} fill="currentColor" />{:else}<Play size={17} fill="currentColor" />{/if}
            </button>
          </div>
        {/each}
      </div>
    {/if}

      </div>
    {/if}
  {/if}
</div>

<style>
  .head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
  .pers { display: flex; align-items: center; gap: 6px; margin: -6px 0 8px; font-size: 12.5px; color: var(--muted); }
  .pers :global(svg) { color: #ffb547; }
  .head .icon-btn { margin-top: 14px; }
  .spinning :global(svg) { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .pull { display: grid; place-items: center; overflow: hidden; color: var(--muted); transition: height 0.2s var(--ease); }
  .chips { display: flex; gap: 8px; overflow-x: auto; padding: 18px 0 4px; scrollbar-width: none; }
  .chips::-webkit-scrollbar { display: none; }
  :global(.spin) { animation: spin 0.9s linear infinite; }

  .hero { position: relative; display: flex; align-items: center; min-height: 300px; margin-bottom: 8px; border-radius: 18px; overflow: hidden; background: var(--surface); isolation: isolate; }
  .hero-art { position: absolute; inset: 0 0 0 auto; width: min(58%, 520px); z-index: -1; }
  .hero-art img { width: 100%; height: 100%; object-fit: cover; }
  .hero-art::after { content: ''; position: absolute; inset: 0; background: linear-gradient(90deg, var(--surface) 0%, rgba(30, 31, 36, 0.85) 25%, rgba(30, 31, 36, 0.15) 70%, transparent), linear-gradient(0deg, rgba(30, 31, 36, 0.6), transparent 40%); }
  .hero-body { padding: 36px 40px; max-width: 62%; min-width: 0; }
  .tag { display: inline-block; padding: 5px 12px; border-radius: 999px; font-size: 11.5px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; background: var(--accent-soft); color: var(--accent); }
  .hero-title { font-family: var(--font-display); font-weight: 800; font-size: clamp(32px, 4.4vw, 56px); line-height: 1.02; letter-spacing: -0.02em; margin: 16px 0 10px; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .hero-sub { color: var(--muted); font-size: 14px; line-height: 1.55; margin: 0 0 24px; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .hero-actions { display: flex; align-items: center; gap: 12px; }
  .play-pill { display: inline-flex; align-items: center; gap: 9px; height: 44px; padding: 0 26px; border-radius: 999px; background: var(--accent); color: var(--on-accent); font-weight: 800; font-size: 13.5px; letter-spacing: 0.08em; box-shadow: 0 10px 30px var(--accent-soft); transition: transform 0.15s var(--ease), filter 0.15s; }
  .play-pill:hover { filter: brightness(1.08); transform: translateY(-1px); }
  .round { width: 44px; height: 44px; border-radius: 50%; display: grid; place-items: center; border: 1px solid var(--border-strong); color: var(--text); background: rgba(255, 255, 255, 0.04); transition: background 0.15s, border-color 0.15s; }
  .round:hover { background: rgba(255, 255, 255, 0.1); border-color: var(--accent); }

  .discover { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; }
  .dcard { position: relative; height: 128px; border-radius: 14px; overflow: hidden; background: var(--surface); display: flex; align-items: flex-end; gap: 12px; padding: 16px; text-align: start; isolation: isolate; border: 1px solid var(--border); transition: transform 0.2s var(--ease), border-color 0.2s; }
  .dcard:hover { transform: translateY(-2px); border-color: var(--accent); }
  .dcard img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; z-index: -2; filter: saturate(1.1); transition: transform 0.4s var(--ease); }
  .dcard:hover img { transform: scale(1.05); }
  .dshade { position: absolute; inset: 0; z-index: -1; background: linear-gradient(90deg, rgba(14, 15, 18, 0.92), rgba(14, 15, 18, 0.55) 60%, rgba(14, 15, 18, 0.25)); }
  .dicon { width: 38px; height: 38px; border-radius: 10px; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); flex: none; }
  .dtext { display: grid; gap: 3px; min-width: 0; }
  .dtext b { font-family: var(--font-display); font-size: 17px; font-weight: 700; }
  .dtext small { color: var(--muted); font-size: 12.5px; }
  .darrow { margin-inline-start: auto; color: var(--muted); }

  .wide { display: grid; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); gap: 14px; }
  .wcard { display: flex; align-items: center; gap: 16px; padding: 14px 16px 14px 14px; border-radius: 14px; background: var(--surface); border: 1px solid var(--border); cursor: pointer; transition: background 0.15s, border-color 0.15s; min-width: 0; }
  .wcard:hover { background: var(--surface-2); border-color: var(--border-strong); }
  .stack { position: relative; width: 96px; height: 64px; flex: none; }
  .stack img { position: absolute; top: calc(var(--i) * 4px); left: calc(var(--i) * 16px); width: 56px; height: 56px; border-radius: 8px; object-fit: cover; box-shadow: 0 6px 16px rgba(0, 0, 0, 0.45); z-index: calc(3 - var(--i)); background: var(--surface-2); }
  .wtext { display: grid; gap: 3px; min-width: 0; flex: 1; }
  .wtext b { font-family: var(--font-display); font-size: 15.5px; font-weight: 600; }
  .wtext small { color: var(--subtle); font-size: 12.5px; }
  .wplay { width: 40px; height: 40px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); flex: none; opacity: 0.9; transition: transform 0.15s var(--ease); }
  .wplay:hover { transform: scale(1.06); opacity: 1; }
  @media (max-width: 980px) { .discover { grid-template-columns: 1fr; } .hero-body { max-width: 100%; } }
  .feed { transition: opacity 0.25s var(--ease); position: relative; }
  /* Offscreen shelves skip layout and paint (cheap virtualization). */
  .vshelf { content-visibility: auto; contain-intrinsic-size: auto 300px; }
  .sentinel { height: 1px; }
  .ours { margin-top: 34px; padding-top: 6px; border-top: 1px solid var(--border); }
  .feed.stale { opacity: 0.6; }
  .feed.stale::before {
    content: ''; position: absolute; inset: 0 0 auto; height: 3px; border-radius: 2px; z-index: 2;
    background: linear-gradient(90deg, transparent, var(--accent), transparent); background-size: 50% 100%; background-repeat: no-repeat;
    animation: shimmer 1.1s linear infinite;
  }
  @keyframes shimmer { from { background-position: -50% 0; } to { background-position: 150% 0; } }
</style>
