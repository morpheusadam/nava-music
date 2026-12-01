<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Search as SearchIcon, X, SearchX } from '@lucide/svelte';
  import { api, errText, type Section } from '../lib/api';
  import { app } from '../lib/state.svelte';
  import Shelf from '../components/Shelf.svelte';
  import Skeletons from '../components/Skeletons.svelte';
  import SponsorEmpty from '../components/sponsor/SponsorEmpty.svelte';

  let { q = '' }: { q?: string } = $props();
  const filters = [
    { id: '', label: 'All' }, { id: 'songs', label: 'Songs' }, { id: 'albums', label: 'Albums' },
    { id: 'artists', label: 'Artists' }, { id: 'playlists', label: 'Playlists' }, { id: 'videos', label: 'Videos' },
  ];
  // Back / forward restore what this page showed (typed query, filter, results) instead of an empty page.
  type Snap = { query: string; filter: string; results: Section[] | null };
  const snapKey = 'snap:' + JSON.stringify(app.view);
  const snap = app.getPage<Snap>(snapKey);
  let query = $state(snap?.query ?? q);
  let filter = $state(snap?.filter ?? '');
  let results = $state<Section[] | null>(snap?.results ?? null);
  let loading = $state(false);
  let error = $state('');
  let suggestions = $state<string[]>([]);
  let showSug = $state(false);
  let input = $state<HTMLInputElement>();
  let sugTimer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  onMount(() => { input?.focus(); if (query && !snap?.results) run(); });
  onDestroy(() => { if (results || query) app.setPage(snapKey, $state.snapshot({ query, filter, results })); });
  $effect(() => { if (app.searchFocusTick) { input?.focus(); input?.select(); } });

  async function run(text = query) {
    const t = text.trim();
    if (!t) return;
    query = t; showSug = false;
    const my = ++seq;
    loading = true; error = '';
    try {
      const r = await api.search(t, filter);
      if (my === seq) results = r;
    } catch (e) { if (my === seq) error = errText(e); }
    finally { if (my === seq) loading = false; }
  }

  function onInput() {
    clearTimeout(sugTimer);
    const t = query.trim();
    if (t.length < 2) { suggestions = []; return; }
    sugTimer = setTimeout(async () => {
      try { suggestions = await api.suggestions(t); showSug = true; } catch { suggestions = []; }
    }, 250);
  }

  function setFilter(f: string) { filter = f; if (query.trim()) run(); }
</script>

<div class="page">
  <form class="bar" onsubmit={(e) => { e.preventDefault(); run(); }}>
    <SearchIcon size={19} />
    <input bind:this={input} bind:value={query} oninput={onInput} onfocus={() => (showSug = suggestions.length > 0)}
      onblur={() => setTimeout(() => (showSug = false), 150)} placeholder="Songs, albums, artists, playlists..." aria-label="Search" spellcheck="false" />
    {#if query}<button type="button" class="icon-btn sm" aria-label="Clear" onclick={() => { query = ''; suggestions = []; input?.focus(); }}><X size={16} /></button>{/if}
    {#if showSug && suggestions.length}
      <ul class="sug">
        {#each suggestions as s}<li><button type="button" onmousedown={() => run(s)}><SearchIcon size={14} />{s}</button></li>{/each}
      </ul>
    {/if}
  </form>
  <div class="chips">
    {#each filters as f}<button class="chip" class:on={filter === f.id} onclick={() => setFilter(f.id)}>{f.label}</button>{/each}
  </div>

  {#if loading}
    <Skeletons kind="list" count={10} />
  {:else if error}
    <div class="empty"><div class="glyph"><SearchX size={24} /></div><h3>Search failed</h3><p>{error}</p><button class="btn" onclick={() => run()}>Retry</button></div>
  {:else if results && !results.length}
    <div class="empty"><div class="glyph"><SearchX size={24} /></div><h3>No results</h3><p>Try a different spelling or filter.</p></div>
    <SponsorEmpty />
  {:else if results}
    {#each results as s, i (i)}<Shelf section={s} />{/each}
  {:else}
    <div class="empty"><div class="glyph"><SearchIcon size={24} /></div><h3>Find something to play</h3><p>Press Ctrl+F anywhere to jump here.</p></div>
  {/if}
</div>

<style>
  .bar { position: relative; display: flex; align-items: center; gap: 12px; padding: 0 14px; height: 52px; border-radius: 999px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); max-width: 720px; }
  .bar:focus-within { border-color: var(--accent); color: var(--text); }
  input { flex: 1; background: none; border: 0; outline: 0; color: var(--text); font: inherit; font-size: 16px; }
  .sug { position: absolute; top: 58px; left: 0; right: 0; z-index: 10; list-style: none; margin: 0; padding: 6px; border-radius: 14px; background: var(--elevated); border: 1px solid var(--border-strong); box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5); }
  .sug button { width: 100%; display: flex; gap: 12px; align-items: center; padding: 9px 12px; border-radius: 8px; color: var(--text); text-align: left; }
  .sug button:hover { background: rgba(255, 255, 255, 0.06); }
  .chips { display: flex; gap: 8px; margin: 16px 0 6px; flex-wrap: wrap; }
  .chip { padding: 7px 15px; border-radius: 999px; font-size: 13px; font-weight: 600; background: var(--surface-2); color: var(--muted); border: 1px solid var(--border); }
  .chip:hover { color: var(--text); }
  .chip.on { background: var(--text); color: var(--bg); }
</style>
