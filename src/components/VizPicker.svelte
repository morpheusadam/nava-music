<script lang="ts">
  import { Star, X, Shuffle } from '@lucide/svelte';
  import { app } from '../lib/state.svelte';
  import { VIZ_STYLES } from '../lib/viz';
  import { CATS } from '../lib/viz/types';
  import VizCanvas from './VizCanvas.svelte';

  // inline: rendered inside Settings instead of as a dialog.
  let { inline = false }: { inline?: boolean } = $props();
  const v = $derived(app.settings!.visualizer);
  const favs = $derived(new Set(v.favorites ?? []));
  const groups = $derived([
    ...(favs.size ? [{ cat: 'Favorites', items: VIZ_STYLES.filter((s) => favs.has(s.id)) }] : []),
    ...CATS.map((c) => ({ cat: c as string, items: VIZ_STYLES.filter((s) => s.cat === c) })).filter((g) => g.items.length),
  ]);

  function pick(id: string) { app.setViz({ style: id }); }
  function fav(id: string, e: Event) {
    e.stopPropagation();
    const f = new Set(v.favorites ?? []);
    if (f.has(id)) f.delete(id); else f.add(id);
    app.setViz({ favorites: [...f] });
  }
  // Mini previews only animate while on screen.
  let visible = $state<Record<string, boolean>>({});
  function watch(node: HTMLElement, id: string) {
    const io = new IntersectionObserver(([e]) => (visible[id] = e.isIntersecting));
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }
</script>

{#snippet body()}
  <div class="top">
    <label class="chk"><input type="checkbox" checked={v.randomPerSong} onchange={(e) => app.setViz({ randomPerSong: (e.target as HTMLInputElement).checked })} />
      <Shuffle size={14} /> Random every song {favs.size >= 2 ? '(from favorites)' : ''}</label>
    <span class="subtle">{VIZ_STYLES.length} styles · star your favorites · Shift+V cycles {favs.size >= 2 ? 'favorites' : 'all'}</span>
  </div>
  {#each groups as g (g.cat)}
    <h4>{g.cat}</h4>
    <div class="grid">
      {#each g.items as s (g.cat + s.id)}
        <div class="card" class:on={v.style === s.id} role="button" tabindex="0" use:watch={g.cat + s.id}
          onclick={() => pick(s.id)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); pick(s.id); } }}>
          <div class="pv"><VizCanvas style={s.id} preview fps={20} running={!!visible[g.cat + s.id]} /></div>
          <div class="row">
            <span class="nm">{s.name}</span>
            <button class="star" class:fav={favs.has(s.id)} aria-label={favs.has(s.id) ? 'Remove from favorites' : 'Add to favorites'} onclick={(e) => fav(s.id, e)}>
              <Star size={14} fill={favs.has(s.id) ? 'currentColor' : 'none'} />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/each}
{/snippet}

{#if inline}
  <div class="inline">{@render body()}</div>
{:else}
  <div class="scrim" role="presentation" onclick={() => (app.vizPicker = false)}>
    <div class="dlg" role="dialog" aria-modal="true" aria-label="Visualizer styles" tabindex="-1"
      onclick={(e) => e.stopPropagation()} onkeydown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); app.vizPicker = false; } }}>
      <header><h3>Visualizer styles</h3><button class="icon-btn sm" aria-label="Close" onclick={() => (app.vizPicker = false)}><X size={16} /></button></header>
      <div class="scroll">{@render body()}</div>
    </div>
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: 0; z-index: 80; background: rgba(0, 0, 0, 0.55); display: grid; place-items: center; }
  .dlg { width: min(940px, 92vw); max-height: 84vh; display: flex; flex-direction: column; background: var(--surface, #12121c); border: 1px solid var(--border); border-radius: 14px; box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5); }
  header { display: flex; justify-content: space-between; align-items: center; padding: 14px 18px 8px; }
  header h3 { margin: 0; font-size: 16px; }
  .scroll { overflow: auto; padding: 0 18px 18px; }
  .top { display: flex; flex-wrap: wrap; gap: 6px 16px; align-items: center; justify-content: space-between; margin: 4px 0 6px; }
  .chk { display: inline-flex; gap: 6px; align-items: center; font-size: 13px; }
  h4 { margin: 14px 0 8px; font-size: 12px; text-transform: uppercase; letter-spacing: 0.08em; color: var(--muted); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px; }
  .card { border: 1px solid var(--border); border-radius: 10px; overflow: hidden; cursor: pointer; background: #0e0f12; transition: border-color 0.15s, transform 0.15s; }
  .card:hover { border-color: rgba(255, 255, 255, 0.25); transform: translateY(-1px); }
  .card.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .pv { height: 64px; }
  .row { display: flex; align-items: center; justify-content: space-between; padding: 5px 6px 5px 9px; background: rgba(255, 255, 255, 0.03); }
  .nm { font-size: 12px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .star { color: var(--muted); padding: 2px; border-radius: 6px; display: grid; }
  .star:hover { color: var(--text); }
  .star.fav { color: #ffc93d; }
</style>
