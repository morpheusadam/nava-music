<script lang="ts">
  import { ChevronRight } from '@lucide/svelte';
  import { app, type View } from '../lib/state.svelte';

  let { label }: { label: string } = $props();
  const NAMES: Record<string, string> = {
    home: 'Home', explore: 'Explore', search: 'Search', library: 'Library', downloads: 'Downloads', settings: 'Settings',
    album: 'Album', playlist: 'Playlist', artist: 'Artist', localplaylist: 'Playlist', favorites: 'Favorites', liked: 'Liked songs',
    history: 'Last listened', local: 'Local files', downloaded: 'Downloaded', removed: 'Removed',
  };
  const prev = $derived(app.history.at(-1) as View | undefined);
</script>

<nav class="crumbs" aria-label="Breadcrumb">
  {#if prev}<button onclick={() => app.back()}>{NAMES[prev.name] ?? 'Back'}{prev.name === 'search' && prev.q ? `: ${prev.q}` : ''}</button><ChevronRight size={13} />{/if}
  <span>{label}</span>
</nav>

<style>
  .crumbs { display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--subtle); margin: 0 0 10px; min-width: 0; }
  .crumbs button { color: var(--muted); font: inherit; padding: 2px 0; }
  .crumbs button:hover { color: var(--text); text-decoration: underline; }
  .crumbs span { color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>