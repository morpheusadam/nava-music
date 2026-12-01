<script lang="ts">
  import { onMount } from 'svelte';
  import type { VizStyle } from '../lib/api';
  import { app } from '../lib/state.svelte';
  import { VizState, sample, sampleDemo, playing, draw, barsFor, dynamics, isHeavy } from '../lib/viz';

  // preview: picker thumbnail (demo groove when nothing plays, lower fps, no extras).
  let { style, sensitivity = 1, autoGain = true, running = true, scale = 1, preview = false, fps }:
    { style: VizStyle; sensitivity?: number; autoGain?: boolean; running?: boolean; scale?: number; preview?: boolean; fps?: number } = $props();

  let canvas = $state<HTMLCanvasElement>();
  const st = new VizState();
  let w = 0, h = 0, raf = 0, last = 0;
  // Settings > Performance: FPS cap (30 default, 60 option); Low resource mode stops the animation.
  const cap = $derived(fps ?? app.settings?.performance?.vizFps ?? 30);
  const low = $derived(!preview && !!app.settings?.performance?.lowResource);
  const live = $derived(running && !low);
  let accent = '', accentAt = 0;
  const reduced = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;

  function fit() {
    if (!canvas) return;
    const r = canvas.getBoundingClientRect();
    // Heavy styles and previews render at 1x; the browser scales the canvas up.
    const dpr = preview || isHeavy(style) ? 1 : Math.min(2, window.devicePixelRatio || 1);
    w = r.width; h = r.height;
    canvas.width = Math.max(1, Math.round(w * dpr));
    canvas.height = Math.max(1, Math.round(h * dpr));
    canvas.getContext('2d')?.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  function frame(t: number) {
    raf = 0;
    if (!live || document.hidden || !canvas) return;
    raf = requestAnimationFrame(frame);
    const minGap = reduced ? 1000 / 12 : 1000 / (Math.min(60, cap) + 2);
    if (t - last < minGap) return;
    last = t;
    const g = canvas.getContext('2d');
    if (!g || !w || !h) return;
    const n = Math.round(barsFor(style, w) * scale);
    const [a, d] = dynamics(style);
    if (preview && !playing()) sampleDemo(st, n, t);
    else sample(st, n, sensitivity, autoGain, reduced ? 1 : a, reduced ? 0.5 : d);
    if (t - accentAt > 2000) { accent = getComputedStyle(document.documentElement).getPropertyValue('--accent') || '#FF3D6E'; accentAt = t; }
    draw(g, style, st, w, h, { accent, text: '#fff', bg: '#0e0f12' }, t, preview);
  }
  function kick() { if (!raf && live && !document.hidden) raf = requestAnimationFrame(frame); }

  $effect(() => { void style; void live; fit(); kick(); });

  onMount(() => {
    fit();
    const ro = new ResizeObserver(() => fit());
    if (canvas) ro.observe(canvas);
    const vis = () => kick();
    document.addEventListener('visibilitychange', vis);
    kick();
    return () => { ro.disconnect(); document.removeEventListener('visibilitychange', vis); if (raf) cancelAnimationFrame(raf); raf = 0; };
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas { display: block; width: 100%; height: 100%; }
</style>
