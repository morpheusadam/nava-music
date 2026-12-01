// Audio visualizer engine: one AnalyserNode tapped from the player's <audio> element(s),
// log-scale bands with auto-gain, and pluggable canvas renderers (src/lib/viz/styles).
import type { VizStyle } from './api';

import { RENDERERS, renderer } from './viz/index';
import type { RGB } from './viz/types';
import { attachSource } from './audiofx';

export const VIZ_STYLES: { id: VizStyle; name: string; cat: string }[] = RENDERERS.map((r) => ({ id: r.id, name: r.name, cat: r.cat }));
export const nextStyle = (s: VizStyle, dir = 1): VizStyle => {
  const i = VIZ_STYLES.findIndex((v) => v.id === s);
  return VIZ_STYLES[(i + dir + VIZ_STYLES.length) % VIZ_STYLES.length].id;
};
export const styleName = (s: VizStyle) => renderer(s).name;
export const isHeavy = (s: VizStyle) => !!renderer(s).heavy;

let ctx: AudioContext | null = null;
let analyser: AnalyserNode | null = null;
const tapped = new WeakSet<HTMLMediaElement>();
let freq: Uint8Array<ArrayBuffer> = new Uint8Array(0);
let wave: Uint8Array<ArrayBuffer> = new Uint8Array(0);

/** Route an <audio> element through the analyser. Must run after a user gesture (first play). */
export function tap(el: HTMLMediaElement) {
  try {
    // Creating the AudioContext without a user gesture would leave it suspended (= silent audio). Wait for one.
    if (!ctx && (navigator as Navigator & { userActivation?: { isActive: boolean } }).userActivation?.isActive === false) {
      const once = () => { window.removeEventListener('pointerdown', once, true); window.removeEventListener('keydown', once, true); tap(el); };
      window.addEventListener('pointerdown', once, true); window.addEventListener('keydown', once, true);
      return;
    }
    if (!ctx) {
      ctx = new AudioContext({ latencyHint: 'playback' });
      analyser = ctx.createAnalyser();
      analyser.fftSize = 4096;
      analyser.smoothingTimeConstant = 0.55;
      analyser.minDecibels = -88;
      analyser.maxDecibels = -18;
      analyser.connect(ctx.destination);
      freq = new Uint8Array(analyser.frequencyBinCount);
      wave = new Uint8Array(analyser.fftSize);
      const resume = () => { if (ctx && ctx.state !== 'running') ctx.resume().catch(() => {}); };
      for (const ev of ['pointerdown', 'keydown']) window.addEventListener(ev, resume, { capture: true });
    }
    if (!tapped.has(el)) {
      tapped.add(el);
      attachSource(ctx, analyser!, ctx.createMediaElementSource(el)); // audiofx wires source -> [effects] -> analyser
    }
    if (ctx.state !== 'running') ctx.resume().catch(() => {});
  } catch (e) {
    console.warn('visualizer tap failed', e);
  }
}
export const ready = () => !!analyser;
/** The shared AudioContext and the analyser that always sits last in the chain (null until the first tap). */
export const audioGraph = () => (ctx && analyser ? { ctx, analyser } : null);

/** State kept per visualizer instance (bands smoothing, peaks, auto-gain). */
export class VizState {
  bands = new Float32Array(0);
  peaks = new Float32Array(0);
  peakHold = new Float32Array(0);
  gain = 1;
  level = 0; // overall loudness 0..1 (bass-weighted) for shake/glow
  silentFor = 0;
  particles: { x: number; y: number; vx: number; vy: number; r: number; life: number; hue: number }[] = [];
  /** Scratch memory for renderers (see viz/types mem()). */
  mem: Record<string, unknown> = {};
  resize(n: number) {
    if (this.bands.length === n) return;
    this.bands = new Float32Array(n); this.peaks = new Float32Array(n); this.peakHold = new Float32Array(n);
  }
}

/** Fill state.bands with n log-spaced bands (40 Hz .. 16 kHz), 0..1. */
export function sample(st: VizState, n: number, sens: number, autoGain: boolean, attack: number, decay: number) {
  st.resize(n);
  if (!analyser || !ctx) { st.bands.fill(0); st.level = 0; return; }
  analyser.getByteFrequencyData(freq);
  const nyq = ctx.sampleRate / 2, bins = freq.length;
  const lo = Math.log(40), hi = Math.log(16000);
  let max = 0, bass = 0;
  for (let i = 0; i < n; i++) {
    const f0 = Math.exp(lo + ((hi - lo) * i) / n), f1 = Math.exp(lo + ((hi - lo) * (i + 1)) / n);
    let b0 = Math.floor((f0 / nyq) * bins), b1 = Math.max(b0 + 1, Math.ceil((f1 / nyq) * bins));
    b0 = Math.min(b0, bins - 1); b1 = Math.min(b1, bins);
    let s = 0, m = 0;
    for (let b = b0; b < b1; b++) { s += freq[b]; if (freq[b] > m) m = freq[b]; }
    // Mix of mean and max keeps wide high bands lively; mild tilt lifts the treble.
    let v = ((s / (b1 - b0)) * 0.5 + m * 0.5) / 255;
    const span = ((f1 - f0) / nyq) * bins;
    if (span < 1.5) {
      // Narrow low bands share one FFT bin: interpolate at the band centre so the bass is not a flat block.
      const c = (Math.sqrt(f0 * f1) / nyq) * bins, k = Math.min(bins - 2, Math.floor(c)), fr = c - k;
      v = (freq[k] * (1 - fr) + freq[k + 1] * fr) / 255;
    }
    v *= 0.85 + 0.45 * (i / n);
    if (v > max) max = v;
    if (i < n * 0.18) bass += v;
    const target = Math.min(1, Math.pow(v * sens * st.gain, 1.15));
    const cur = st.bands[i];
    st.bands[i] = target > cur ? cur + (target - cur) * attack : cur + (target - cur) * decay;
    // Peak caps: hold briefly, then fall.
    if (st.bands[i] >= st.peaks[i]) { st.peaks[i] = st.bands[i]; st.peakHold[i] = 18; }
    else if (st.peakHold[i] > 0) st.peakHold[i]--;
    else st.peaks[i] = Math.max(st.bands[i], st.peaks[i] - 0.012);
  }
  if (autoGain) {
    if (max > 0.02) { const want = 0.92 / max; st.gain += (Math.min(4, Math.max(0.6, want)) - st.gain) * 0.04; }
  } else st.gain = 1;
  st.level = Math.min(1, (bass / Math.max(1, Math.round(n * 0.18))) * sens * st.gain);
  st.silentFor = max < 0.01 ? st.silentFor + 1 : 0;
}

/** Synthetic bands for previews while nothing plays (a slow groove, so every style shows its character). */
export function sampleDemo(st: VizState, n: number, t: number) {
  st.resize(n);
  const beat = Math.pow(Math.max(0, Math.sin(t / 260)), 6);
  for (let i = 0; i < n; i++) {
    const f = i / n;
    const v = Math.max(0, 0.55 * (1 - f) * (0.5 + beat) + 0.25 * Math.sin(t / 400 + i * 0.5) * (0.6 + f * 0.4) + 0.12 * Math.sin(t / 170 + i * 1.7));
    st.bands[i] += (Math.min(1, v) - st.bands[i]) * 0.3;
    if (st.bands[i] >= st.peaks[i]) { st.peaks[i] = st.bands[i]; st.peakHold[i] = 18; } else if (st.peakHold[i] > 0) st.peakHold[i]--; else st.peaks[i] = Math.max(st.bands[i], st.peaks[i] - 0.012);
  }
  st.level = Math.min(1, 0.3 + beat * 0.7);
  st.gain = 1;
}
export const playing = () => !!analyser && !!ctx && ctx.state === 'running';

const demoWave = new Uint8Array(1024);
export function waveform(): Uint8Array {
  if (!analyser) {
    const t = performance.now();
    for (let i = 0; i < demoWave.length; i++) demoWave[i] = 128 + Math.round(60 * Math.sin(i / 18 + t / 120) * Math.sin(i / 160 + t / 900));
    return demoWave;
  }
  analyser.getByteTimeDomainData(wave);
  return wave;
}

export interface Palette { accent: string; text: string; bg: string }

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export function hexRgb(c: string): [number, number, number] {
  const m = c.trim().match(/^#?([0-9a-f]{6})$/i);
  if (m) { const n = parseInt(m[1], 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; }
  const r = c.match(/(\d+)\D+(\d+)\D+(\d+)/);
  return r ? [Number(r[1]), Number(r[2]), Number(r[3])] : [255, 61, 110];
}
const rgba = (c: [number, number, number], a: number) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;

/** Band count for a width (per-style density). */
export function barsFor(style: VizStyle, w: number) {
  const r = renderer(style);
  return Math.max(12, Math.min(r.max ?? 180, Math.round(w / (r.per ?? 14))));
}

/** Draw one frame. w/h in CSS px (ctx already scaled by devicePixelRatio). */
export function draw(g: CanvasRenderingContext2D, style: VizStyle, st: VizState, w: number, h: number, pal: Palette, t: number, small = false) {
  const r = renderer(style);
  if (!r.trail || st.mem.__last !== style) g.clearRect(0, 0, w, h);
  st.mem.__last = style;
  const acc = hexRgb(pal.accent) as RGB;
  r.draw({ g, w, h, t, st, acc, wave: waveform, small });
}

export function drawBars(g: CanvasRenderingContext2D, st: VizState, w: number, h: number, acc: [number, number, number]) {
  const n = st.bands.length;
  // Classic bars (cava-like): rounded tops, smooth falloff, peak caps.
  const bw = w / n, gap = Math.max(1.5, bw * 0.28);
  const grad = g.createLinearGradient(0, h, 0, h * 0.1);
  grad.addColorStop(0, rgba(acc, 0.35)); grad.addColorStop(0.55, rgba(acc, 0.9)); grad.addColorStop(1, 'rgba(255,255,255,0.95)');
  g.fillStyle = grad;
  for (let i = 0; i < n; i++) {
    const bh = Math.max(2, st.bands[i] * h * 0.9), x = i * bw + gap / 2, ww = bw - gap;
    g.beginPath(); g.roundRect(x, h - bh, ww, bh, [Math.min(3, ww / 2), Math.min(3, ww / 2), 0, 0]); g.fill();
  }
  g.fillStyle = 'rgba(255,255,255,0.85)';
  for (let i = 0; i < n; i++) {
    const py = h - Math.max(2, st.peaks[i] * h * 0.9) - 4;
    g.fillRect(i * bw + gap / 2, py, bw - gap, 2);
  }
}

export function drawMirror(g: CanvasRenderingContext2D, st: VizState, w: number, h: number, acc: [number, number, number]) {
  const half = st.bands.length, bw = w / 2 / half, gap = Math.max(1, bw * 0.25), mid = w / 2;
  const grad = g.createLinearGradient(0, h, 0, 0);
  grad.addColorStop(0, rgba(acc, 0.95)); grad.addColorStop(1, 'rgba(255,255,255,0.9)');
  g.fillStyle = grad;
  for (let i = 0; i < half; i++) {
    const v = st.bands[i], bh = Math.max(2, v * h * 0.92);
    const y = h - bh;
    g.fillRect(mid + i * bw + gap / 2, y, bw - gap, bh);
    g.fillRect(mid - (i + 1) * bw + gap / 2, y, bw - gap, bh);
  }
}

export function drawWave(g: CanvasRenderingContext2D, w: number, h: number, acc: [number, number, number], st: VizState) {
  const d = waveform();
  const mid = h * 0.55, amp = h * 0.42 * Math.min(2.2, 0.9 + st.gain * 0.4);
  const step = Math.max(1, Math.floor(d.length / Math.min(d.length, w)));
  g.lineWidth = 2.2; g.lineJoin = 'round';
  g.shadowColor = rgba(acc, 0.9); g.shadowBlur = 12;
  g.strokeStyle = rgba(acc, 1);
  g.beginPath();
  for (let i = 0, x = 0; i < d.length; i += step, x += (w * step) / d.length) {
    const y = mid + ((d[i] - 128) / 128) * amp;
    if (i === 0) g.moveTo(x, y); else g.lineTo(x, y);
  }
  g.stroke();
  g.shadowBlur = 0;
  g.strokeStyle = 'rgba(255,255,255,0.08)'; g.lineWidth = 1;
  g.beginPath(); g.moveTo(0, mid); g.lineTo(w, mid); g.stroke();
}

const BLOCKS = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
export function drawTerminal(g: CanvasRenderingContext2D, st: VizState, w: number, h: number, t: number) {
  const n = st.bands.length, cw = w / n;
  const fs = Math.max(10, Math.min(22, cw * 1.25));
  const rows = Math.max(3, Math.floor(h / fs));
  g.font = `${fs}px 'Cascadia Mono', Consolas, 'Courier New', monospace`;
  g.textBaseline = 'bottom'; g.textAlign = 'center';
  g.shadowColor = 'rgba(45,226,198,0.85)'; g.shadowBlur = 8;
  for (let i = 0; i < n; i++) {
    const cells = st.bands[i] * rows;
    const full = Math.floor(cells), frac = Math.round((cells - full) * 8);
    const x = i * cw + cw / 2;
    const hot = st.bands[i] > 0.8;
    g.fillStyle = hot ? '#b9fff2' : '#2DE2C6';
    for (let r = 0; r < full && r < rows; r++) g.fillText('█', x, h - r * fs);
    if (full < rows && frac > 0) g.fillText(BLOCKS[frac], x, h - full * fs);
  }
  g.shadowBlur = 0;
  // Scanlines + faint flicker.
  g.fillStyle = `rgba(0,0,0,${0.22 + 0.04 * Math.sin(t / 90)})`;
  for (let y = 0; y < h; y += 3) g.fillRect(0, y, w, 1);
}

export function drawWinamp(g: CanvasRenderingContext2D, st: VizState, w: number, h: number) {
  const n = st.bands.length, bw = w / n, gap = Math.max(2, bw * 0.22);
  const seg = Math.max(3, Math.round(h / 22)), segGap = Math.max(1, Math.round(seg * 0.35));
  const segs = Math.floor(h / (seg + segGap));
  for (let i = 0; i < n; i++) {
    const lit = Math.round(st.bands[i] * segs);
    for (let s = 0; s < lit; s++) {
      const f = s / segs;
      g.fillStyle = f < 0.55 ? '#2fe36a' : f < 0.8 ? '#e9e23a' : '#ff3b2f';
      g.fillRect(i * bw + gap / 2, h - (s + 1) * (seg + segGap), bw - gap, seg);
    }
    const ps = Math.round(st.peaks[i] * segs);
    if (ps > 0) { g.fillStyle = 'rgba(220,220,220,0.9)'; g.fillRect(i * bw + gap / 2, h - (ps + 1) * (seg + segGap), bw - gap, Math.max(2, seg / 2)); }
  }
}

export function drawMetal(g: CanvasRenderingContext2D, st: VizState, w: number, h: number, t: number) {
  const n = st.bands.length;
  const shake = st.level > 0.55 ? (st.level - 0.55) * 9 : 0;
  g.save();
  if (shake) g.translate((Math.random() - 0.5) * shake, (Math.random() - 0.5) * shake * 0.6);
  const grad = g.createLinearGradient(0, h, 0, 0);
  grad.addColorStop(0, '#8a0b00'); grad.addColorStop(0.35, '#ff2a00'); grad.addColorStop(0.7, '#ff9a00'); grad.addColorStop(1, '#fff36b');
  g.fillStyle = grad;
  g.shadowColor = 'rgba(255,80,0,0.8)'; g.shadowBlur = 10 + st.level * 18;
  // Sharp mirrored spikes: a filled polygon from the center line up and down.
  const mid = h * 0.62, bw = w / n;
  g.beginPath(); g.moveTo(0, mid);
  for (let i = 0; i < n; i++) { const v = st.bands[i]; g.lineTo(i * bw + bw / 2, mid - v * mid * 0.98); g.lineTo((i + 1) * bw, mid - v * mid * 0.25); }
  g.lineTo(w, mid);
  for (let i = n - 1; i >= 0; i--) { const v = st.bands[i]; g.lineTo((i + 1) * bw, mid + v * (h - mid) * 0.2); g.lineTo(i * bw + bw / 2, mid + v * (h - mid) * 0.95); }
  g.closePath(); g.fill();
  g.restore();
  // Embers on heavy hits.
  if (st.level > 0.6) {
    for (let k = 0; k < 3; k++) st.particles.push({ x: Math.random() * w, y: mid, vx: (Math.random() - 0.5) * 2, vy: -1 - Math.random() * 3 * st.level, r: 1 + Math.random() * 2, life: 1, hue: 20 + Math.random() * 30 });
  }
  embers(g, st, t);
}

function embers(g: CanvasRenderingContext2D, st: VizState, _t: number) {
  const keep: VizState['particles'] = [];
  for (const p of st.particles) {
    p.x += p.vx; p.y += p.vy; p.vy += 0.03; p.life -= 0.02;
    if (p.life <= 0) continue;
    g.fillStyle = `hsla(${p.hue},100%,60%,${p.life})`;
    g.beginPath(); g.arc(p.x, p.y, p.r, 0, Math.PI * 2); g.fill();
    keep.push(p);
  }
  st.particles = keep.slice(-260);
}

export function drawDots(g: CanvasRenderingContext2D, st: VizState, w: number, h: number, acc: [number, number, number], t: number) {
  const n = st.bands.length, bw = w / n;
  for (let i = 0; i < n; i++) {
    const v = st.bands[i];
    const x = i * bw + bw / 2;
    const y = h - 10 - v * (h - 26) + Math.sin(t / 700 + i * 0.6) * 4;
    const r = 2.5 + v * Math.min(14, bw * 0.42);
    const gr = g.createRadialGradient(x, y, 0, x, y, r * 2.2);
    gr.addColorStop(0, rgba(acc, 0.55 + v * 0.45)); gr.addColorStop(1, rgba(acc, 0));
    g.fillStyle = gr;
    g.beginPath(); g.arc(x, y, r * 2.2, 0, Math.PI * 2); g.fill();
    g.fillStyle = `rgba(255,255,255,${0.35 + v * 0.6})`;
    g.beginPath(); g.arc(x, y, Math.max(1.2, r * 0.35), 0, Math.PI * 2); g.fill();
    if (v > 0.55 && Math.random() < 0.06) st.particles.push({ x, y, vx: (Math.random() - 0.5) * 0.6, vy: -0.4 - Math.random(), r: 1 + Math.random() * 2, life: 1, hue: 0 });
  }
  const keep: VizState['particles'] = [];
  for (const p of st.particles) {
    p.x += p.vx; p.y += p.vy; p.life -= 0.012;
    if (p.life <= 0) continue;
    g.fillStyle = rgba(acc, p.life * 0.7);
    g.beginPath(); g.arc(p.x, p.y, p.r, 0, Math.PI * 2); g.fill();
    keep.push(p);
  }
  st.particles = keep.slice(-200);
  void lerp;
}

/** Attack/decay per style (fraction per frame at 60 fps). */
export function dynamics(style: VizStyle): [number, number] {
  return renderer(style).dyn ?? [0.6, 0.12];
}

/** Cheap whole-spectrum features for the mood pet: loudness, bass, brightness (0..1). null = no audio tap yet. */
export function features(): { rms: number; bass: number; bright: number } | null {
  if (!analyser || !ctx || ctx.state !== 'running') return null;
  analyser.getByteFrequencyData(freq);
  const nyq = ctx.sampleRate / 2, bins = freq.length;
  const bassEnd = Math.max(2, Math.floor((150 / nyq) * bins)), top = Math.floor((12000 / nyq) * bins);
  let sum = 0, bass = 0, wsum = 0;
  for (let b = 1; b < top; b++) { const v = freq[b]; sum += v; wsum += v * b; if (b < bassEnd) bass += v; }
  const n = top - 1;
  return { rms: sum / n / 255, bass: bass / (bassEnd - 1) / 255, bright: sum > 0 ? Math.min(1, (wsum / sum) / top * 2.2) : 0 };
}
