// Pluggable visualizer renderers: one file per style in ./styles, collected by index.ts.
import type { VizState } from '../viz';

export type RGB = [number, number, number];
export type VizCat = 'Classic' | 'Terminal' | 'Metal' | 'Chill' | 'Retro' | 'Psychedelic' | 'Persian';
export const CATS: VizCat[] = ['Classic', 'Terminal', 'Metal', 'Chill', 'Retro', 'Psychedelic', 'Persian'];

export interface Frame {
  g: CanvasRenderingContext2D;
  /** Size in CSS px (the context is already scaled). */
  w: number;
  h: number;
  /** rAF time in ms. */
  t: number;
  st: VizState;
  acc: RGB;
  /** Time-domain samples (0..255, 128 = silence). */
  wave: () => Uint8Array;
  /** Mini preview in the picker: skip expensive extras. */
  small: boolean;
}

export interface Renderer {
  id: string;
  name: string;
  cat: VizCat;
  /** Pixels per band (band count = width / per). */
  per?: number;
  max?: number;
  /** Attack / decay per frame. */
  dyn?: [number, number];
  /** Drawn at a lower internal resolution. */
  heavy?: boolean;
  /** Keeps the previous frame (the renderer paints its own translucent fade). */
  trail?: boolean;
  draw(f: Frame): void;
}

export const rgba = (c: RGB, a: number) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;
export const TAU = Math.PI * 2;
/** Average of bands [a, b) as fractions of the band count. */
export function avg(st: VizState, a: number, b: number) {
  const n = st.bands.length, i0 = Math.floor(a * n), i1 = Math.max(i0 + 1, Math.floor(b * n));
  let s = 0;
  for (let i = i0; i < i1; i++) s += st.bands[i] || 0;
  return s / (i1 - i0);
}
/** Per-renderer scratch memory stored on the state object. */
export function mem<T>(st: VizState, key: string, init: () => T): T {
  const m = st.mem as Record<string, unknown>;
  if (!(key in m)) m[key] = init();
  return m[key] as T;
}
