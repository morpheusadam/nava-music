<script lang="ts">
  import { Maximize, ChevronDown, LayoutGrid, Minimize2 } from '@lucide/svelte';
  import { app, player, VIZ_SIZES } from '../lib/state.svelte';
  import { styleName, VIZ_STYLES } from '../lib/viz';
  import VizCanvas from './VizCanvas.svelte';

  const MIN = 108;
  const v = $derived(app.settings!.visualizer);
  let el = $state<HTMLDivElement>();
  let avail = $state(600); // height of the content area the strip lives in
  let dragPx = $state<number | null>(null);
  let wheelPx = $state<number | null>(null);

  // Visible while playing; small strips fade out 2 s after pausing, big ones stay.
  let idle = $state(true);
  $effect(() => {
    if (player.playing) { idle = false; return; }
    const t = setTimeout(() => (idle = true), 2000);
    return () => clearTimeout(t);
  });

  const toPx = (s: number) => (s <= 1 ? s * avail : s);
  const stored = $derived(toPx(app.vizSize()));
  const px = $derived(app.vizOnly ? avail : Math.round(Math.max(MIN, Math.min(avail, dragPx ?? wheelPx ?? stored))));
  const big = $derived(px > 200);
  const shown = $derived(!!player.current && (app.vizOnly || !idle || big));
  $effect(() => { app.vizPx = shown ? px : 0; });

  const sizeName = $derived(app.vizOnly ? 'Visualizer only' : (VIZ_SIZES.find((s) => Math.abs(toPx(s.v) - px) < 3)?.name ?? `${px}px`));

  $effect(() => {
    const parent = el?.parentElement;
    if (!parent) return;
    const ro = new ResizeObserver(() => (avail = parent.clientHeight));
    ro.observe(parent);
    avail = parent.clientHeight;
    return () => ro.disconnect();
  });

  // Random style on every new track (favorites first when there are at least two).
  let lastId = player.current?.videoId;
  $effect(() => {
    const id = player.current?.videoId;
    if (!id || id === lastId) return;
    lastId = id;
    if (!v.randomPerSong) return;
    const fav = (v.favorites ?? []).filter((f) => VIZ_STYLES.some((s) => s.id === f));
    const pool = (fav.length >= 2 ? fav : VIZ_STYLES.map((s) => s.id)).filter((s) => s !== v.style);
    if (pool.length) app.setViz({ style: pool[Math.floor(Math.random() * pool.length)] });
  });

  /** Snap to Small / Medium / Half / Full when close; store halves as fractions. */
  function commit(p: number) {
    for (const s of VIZ_SIZES) if (Math.abs(toPx(s.v) - p) < 22) { app.setVizSize(s.v); return; }
    app.setVizSize(p > avail * 0.97 ? 1 : Math.round(Math.max(MIN, p)));
  }

  function onDown(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const h = e.currentTarget as HTMLElement;
    h.setPointerCapture(e.pointerId);
    const y0 = e.clientY, p0 = px;
    const move = (m: PointerEvent) => (dragPx = Math.max(MIN, Math.min(avail, p0 + (y0 - m.clientY))));
    const up = () => {
      h.removeEventListener('pointermove', move);
      h.removeEventListener('pointerup', up);
      h.removeEventListener('pointercancel', up);
      if (dragPx !== null) commit(dragPx);
      dragPx = null;
    };
    h.addEventListener('pointermove', move);
    h.addEventListener('pointerup', up);
    h.addEventListener('pointercancel', up);
  }

  let wheelT: ReturnType<typeof setTimeout> | undefined;
  function onWheel(e: WheelEvent) {
    if (!e.ctrlKey || app.vizOnly) return;
    e.preventDefault();
    wheelPx = Math.max(MIN, Math.min(avail, (wheelPx ?? px) - Math.sign(e.deltaY) * 24));
    clearTimeout(wheelT);
    wheelT = setTimeout(() => { if (wheelPx !== null) commit(wheelPx); wheelPx = null; }, 450);
  }

  function onCanvasClick() { if (!app.vizOnly) app.cycleVizStyle(); }
</script>

<div bind:this={el} class="strip" class:shown class:big class:only={app.vizOnly} class:dragging={dragPx !== null}
  style:height="{px}px" aria-hidden={!shown} onwheel={onWheel}>
  {#if !app.vizOnly}
    <div class="handle" role="separator" aria-orientation="horizontal" aria-label="Resize visualizer (drag, Ctrl+wheel or V)"
      title="Drag to resize · Ctrl+wheel · V cycles sizes" onpointerdown={onDown} ondblclick={() => app.cycleVizSize()}><span></span></div>
  {/if}
  <button class="hit" tabindex="-1" aria-label="Visualizer: {styleName(v.style)}"
    title={app.vizOnly ? 'Double-click or Esc to exit' : `${styleName(v.style)} - click for next style (Shift+V)`}
    onclick={onCanvasClick} ondblclick={() => { if (app.vizOnly) app.vizOnly = false; }}>
    {#key v.style}<VizCanvas style={v.style} sensitivity={v.sensitivity} autoGain={v.autoGain} running={!idle && shown} />{/key}
  </button>
  <div class="tools">
    <button class="chip" onclick={() => (app.vizPicker = true)} title="Choose a style"><LayoutGrid size={12} /> {styleName(v.style)}</button>
    <button class="chip" onclick={() => app.cycleVizSize()} title="Next size (V)">{sizeName}</button>
    {#if app.vizOnly}
      <button class="icon-btn sm" aria-label="Exit visualizer only" title="Exit (Esc)" onclick={() => (app.vizOnly = false)}><Minimize2 size={15} /></button>
    {:else}
      <button class="icon-btn sm" aria-label="Full-screen visualizer" title="Full screen (F)" onclick={() => (app.vizFull = true)}><Maximize size={15} /></button>
      <button class="icon-btn sm" aria-label="Hide visualizer" title="Hide visualizer" onclick={() => app.setViz({ enabled: false })}><ChevronDown size={16} /></button>
    {/if}
  </div>
</div>

<style>
  .strip {
    position: absolute; left: 0; right: 14px; bottom: 0; z-index: 15;
    background: linear-gradient(180deg, rgba(14, 15, 18, 0) 0%, rgba(14, 15, 18, 0.72) 55%, rgba(14, 15, 18, 0.9) 100%);
    opacity: 0; pointer-events: none; transition: opacity 0.6s var(--ease), height 0.18s var(--ease);
  }
  .strip.dragging { transition: opacity 0.6s var(--ease); }
  .strip.big { background: rgba(14, 15, 18, 0.94); border-top: 1px solid var(--border); }
  .strip.only { right: 0; background: #0e0f12; border-top: none; }
  .strip.shown { opacity: 1; }
  .strip.shown .hit, .strip.shown .tools, .strip.shown .handle { pointer-events: auto; }
  .hit { position: absolute; inset: 22px 0 0 0; width: 100%; cursor: pointer; padding: 0; }
  .big .hit { inset: 10px 0 0 0; }
  .only .hit { inset: 0; cursor: default; }
  .handle { position: absolute; top: 0; left: 0; right: 0; height: 9px; cursor: ns-resize; z-index: 2; display: grid; place-items: center; }
  .handle span { width: 44px; height: 4px; border-radius: 4px; background: rgba(255, 255, 255, 0.18); opacity: 0; transition: opacity 0.2s; }
  .strip:hover .handle span, .dragging .handle span { opacity: 1; }
  .handle:hover span, .dragging .handle span { background: var(--accent); }
  .tools { position: absolute; top: 10px; right: 8px; display: flex; gap: 4px; align-items: center; opacity: 0; transition: opacity 0.2s; z-index: 3; }
  .strip:hover .tools, .tools:focus-within { opacity: 1; }
  .chip { display: inline-flex; gap: 5px; align-items: center; font-size: 11px; font-weight: 600; color: var(--muted); padding: 3px 9px; border-radius: 999px; background: rgba(0, 0, 0, 0.45); border: 1px solid var(--border); }
  .chip:hover { color: var(--text); }
</style>
