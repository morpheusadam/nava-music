// Extra Sound (boost / EQ / loudness) and live FX, built only from native Web Audio nodes.
//
// Chain (only the parts that are needed are connected):
//   source -> normalize -> [night] -> bass/clarity/10-band EQ -> stereo width -> FX... -> boost -> compressor -> limiter -> fade -> analyser
// With Extra Sound and FX both off (and no stereo change) nothing is in the path: source -> analyser (exactly the
// plain visualizer routing). Inactive effects are never created: an effect's nodes are built when it is switched on
// and stopped + disconnected when it is switched off.
//
// This module has no dependency on the app stores (they import viz.ts which imports this file): App.svelte hands in
// a small `Host` through bindFx().
import type { FxMap, FxParams, SoundPreset, SoundSettings } from './api';

// ---------------------------------------------------------------------------------------------- definitions

export const EQ_FREQS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const EQ_LABELS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];
export const EQ_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  Bass: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  Vocal: [-2, -2, -1, 1, 3, 4, 4, 2, 0, -1],
  Rock: [4, 3, 2, 0, -1, -1, 1, 3, 4, 4],
  Electronic: [5, 4, 1, 0, -2, 2, 1, 1, 4, 5],
  'Persian classical': [-2, -1, 1, 2, 3, 3, 2, 1, 0, -1],
  'Night (soft)': [2, 2, 1, 0, -1, -1, -2, -3, -3, -4],
};

export interface ParamDef { key: string; label: string; min: number; max: number; step: number; def: number; unit?: string; opts?: string[] }
export interface FxDef { id: string; name: string; hint: string; params: ParamDef[]; group: 'space' | 'tone' | 'mod' | 'rate' | 'stereo' }

const MIX = (def = 0.35): ParamDef => ({ key: 'mix', label: 'Mix', min: 0, max: 1, step: 0.01, def });

export const FX_DEFS: FxDef[] = [
  { id: 'reverb', name: 'Reverb', hint: 'Room, hall, church or stadium', group: 'space', params: [{ key: 'kind', label: 'Space', min: 0, max: 3, step: 1, def: 1, opts: ['Room', 'Hall', 'Church', 'Stadium'] }, MIX(0.3)] },
  { id: 'pan8d', name: '8D audio', hint: 'Sound circles around your head (headphones)', group: 'space', params: [{ key: 'speed', label: 'Speed', min: 0.02, max: 0.6, step: 0.01, def: 0.12, unit: 'Hz' }] },
  { id: 'crossfeed', name: '3D / headphone crossfeed', hint: 'Softer, more natural stereo on headphones', group: 'stereo', params: [{ key: 'amount', label: 'Amount', min: 0, max: 1, step: 0.01, def: 0.5 }] },
  { id: 'echo', name: 'Echo / delay', hint: 'Repeating echoes', group: 'space', params: [{ key: 'time', label: 'Time', min: 0.05, max: 1, step: 0.01, def: 0.35, unit: 's' }, { key: 'feedback', label: 'Feedback', min: 0, max: 0.85, step: 0.01, def: 0.4 }, MIX(0.3)] },
  { id: 'bassfx', name: 'Bass + sub-bass (car)', hint: 'Deep, thumping low end', group: 'tone', params: [{ key: 'amount', label: 'Bass', min: 0, max: 15, step: 0.5, def: 8, unit: 'dB' }, { key: 'sub', label: 'Sub-bass', min: 0, max: 12, step: 0.5, def: 6, unit: 'dB' }] },
  { id: 'slowed', name: 'Slowed (lower pitch)', hint: 'Slower and lower, like slowed + reverb', group: 'rate', params: [{ key: 'rate', label: 'Speed', min: 0.5, max: 0.95, step: 0.01, def: 0.8, unit: 'x' }] },
  { id: 'nightcore', name: 'Nightcore (higher pitch)', hint: 'Faster and higher', group: 'rate', params: [{ key: 'rate', label: 'Speed', min: 1.05, max: 1.6, step: 0.01, def: 1.25, unit: 'x' }] },
  { id: 'pitch', name: 'Pitch', hint: 'Shifts pitch (speed follows - the browser cannot shift pitch alone)', group: 'rate', params: [{ key: 'semi', label: 'Semitones', min: -12, max: 12, step: 0.5, def: 0 }] },
  { id: 'speed', name: 'Speed (keep pitch)', hint: 'Faster or slower, pitch stays the same', group: 'rate', params: [{ key: 'rate', label: 'Speed', min: 0.5, max: 2, step: 0.05, def: 1.25, unit: 'x' }] },
  { id: 'karaoke', name: 'Vocal remover / karaoke', hint: 'Cancels centred vocals (works best on studio mixes)', group: 'stereo', params: [{ key: 'amount', label: 'Amount', min: 0, max: 1, step: 0.01, def: 1 }] },
  { id: 'lofi', name: 'Lo-fi / vinyl', hint: 'Dull tone, crackle, wobble', group: 'tone', params: [{ key: 'tone', label: 'Tone', min: 1500, max: 9000, step: 100, def: 4500, unit: 'Hz' }, { key: 'crackle', label: 'Crackle', min: 0, max: 1, step: 0.01, def: 0.3 }, { key: 'wow', label: 'Wow / flutter', min: 0, max: 1, step: 0.01, def: 0.3 }] },
  { id: 'telephone', name: 'Telephone / radio', hint: 'Narrow band-pass', group: 'tone', params: [{ key: 'style', label: 'Style', min: 0, max: 1, step: 1, def: 0, opts: ['Telephone', 'Radio'] }] },
  { id: 'underwater', name: 'Underwater', hint: 'Muffled and wobbly', group: 'tone', params: [{ key: 'muffle', label: 'Muffle', min: 0, max: 1, step: 0.01, def: 0.6 }] },
  { id: 'chorus', name: 'Chorus', hint: 'Thicker, shimmering sound', group: 'mod', params: [{ key: 'rate', label: 'Rate', min: 0.1, max: 4, step: 0.05, def: 0.8, unit: 'Hz' }, { key: 'depth', label: 'Depth', min: 0, max: 1, step: 0.01, def: 0.5 }, MIX(0.5)] },
  { id: 'flanger', name: 'Flanger', hint: 'Jet-plane sweep', group: 'mod', params: [{ key: 'rate', label: 'Rate', min: 0.05, max: 3, step: 0.05, def: 0.25, unit: 'Hz' }, { key: 'depth', label: 'Depth', min: 0, max: 1, step: 0.01, def: 0.7 }, { key: 'feedback', label: 'Feedback', min: 0, max: 0.85, step: 0.01, def: 0.5 }] },
  { id: 'phaser', name: 'Phaser', hint: 'Swirling sweep', group: 'mod', params: [{ key: 'rate', label: 'Rate', min: 0.05, max: 4, step: 0.05, def: 0.5, unit: 'Hz' }, { key: 'depth', label: 'Depth', min: 0, max: 1, step: 0.01, def: 0.7 }] },
  { id: 'tremolo', name: 'Tremolo', hint: 'Pulsing volume', group: 'mod', params: [{ key: 'rate', label: 'Rate', min: 0.5, max: 12, step: 0.1, def: 5, unit: 'Hz' }, { key: 'depth', label: 'Depth', min: 0, max: 1, step: 0.01, def: 0.5 }] },
  { id: 'distortion', name: 'Distortion (light)', hint: 'Warm grit', group: 'tone', params: [{ key: 'drive', label: 'Drive', min: 0, max: 1, step: 0.01, def: 0.3 }, MIX(0.5)] },
  { id: 'widen', name: 'Stereo widener', hint: 'Wider stereo image', group: 'stereo', params: [{ key: 'amount', label: 'Width', min: 1, max: 2.5, step: 0.05, def: 1.6, unit: 'x' }] },
  { id: 'mono', name: 'Mono', hint: 'Left and right mixed together', group: 'stereo', params: [] },
];
const DEF_BY_ID: Record<string, FxDef> = Object.fromEntries(FX_DEFS.map((d) => [d.id, d]));
export const fxDef = (id: string) => DEF_BY_ID[id];
/** Effects that only change playbackRate (no audio nodes). */
const RATE_IDS = ['slowed', 'nightcore', 'pitch', 'speed'];
/** Effects handled by the stereo-width stage (no node of their own). */
const WIDTH_IDS = ['widen', 'mono'];
/** Signal order of node based effects (spatial ones last). */
const FX_ORDER = ['bassfx', 'distortion', 'lofi', 'telephone', 'underwater', 'karaoke', 'crossfeed', 'chorus', 'flanger', 'phaser', 'tremolo', 'pan8d', 'echo', 'reverb'];

const on = (o: Record<string, number | boolean>): FxParams => ({ on: true, ...o });
export const FX_PRESETS: Record<string, FxMap> = {
  '8D Headphones': { pan8d: on({ speed: 0.12 }), reverb: on({ kind: 0, mix: 0.15 }) },
  'Concert Hall': { reverb: on({ kind: 1, mix: 0.35 }), widen: on({ amount: 1.3 }) },
  'Car Bass': { bassfx: on({ amount: 10, sub: 8 }) },
  'Slowed + Reverb': { slowed: on({ rate: 0.8 }), reverb: on({ kind: 1, mix: 0.4 }) },
  Nightcore: { nightcore: on({ rate: 1.25 }) },
  'Lo-fi Night': { lofi: on({ tone: 4200, crackle: 0.35, wow: 0.35 }), reverb: on({ kind: 0, mix: 0.12 }) },
  Karaoke: { karaoke: on({ amount: 1 }) },
};
/** Output mode presets only touch the spatial effects and keep the rest. */
export const OUTPUT_PRESETS: Record<string, FxMap> = {
  Headphones: { crossfeed: on({ amount: 0.4 }), widen: { on: false } },
  Speakers: { crossfeed: { on: false }, widen: on({ amount: 1.2 }) },
};

export function fxDefaults(id: string): FxParams {
  const o: FxParams = { on: false };
  for (const p of fxDef(id)?.params ?? []) o[p.key] = p.def;
  return o;
}
/** Effect settings with defaults filled in. */
export function fxOf(s: SoundSettings | undefined, id: string): FxParams {
  return { ...fxDefaults(id), ...(s?.fx?.[id] ?? {}) };
}

export function defaultSound(): SoundSettings {
  return {
    extra: false, boost: 1, normalize: true, bass: 0, clarity: 0, eq: new Array(10).fill(0), eqPreset: 'Flat', width: 1, night: false,
    fxOn: false, fx: {}, fxPreset: '', presets: [], perTrack: false,
  };
}

const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
const num = (v: unknown, d: number) => (typeof v === 'number' && isFinite(v) ? v : d);

function sanitize(s: Partial<SoundSettings> | undefined | null): SoundSettings {
  const d = defaultSound();
  let x: SoundSettings;
  try { x = { ...d, ...(s ? JSON.parse(JSON.stringify(s)) : {}) }; } catch { x = d; }
  x.boost = clamp(num(x.boost, 1), 1, 3);
  x.bass = clamp(num(x.bass, 0), 0, 12);
  x.clarity = clamp(num(x.clarity, 0), 0, 10);
  x.width = clamp(num(x.width, 1), 0, 2);
  x.eq = Array.from({ length: 10 }, (_, i) => clamp(num(x.eq?.[i], 0), -12, 12));
  if (!x.fx || typeof x.fx !== 'object' || Array.isArray(x.fx)) x.fx = {};
  if (!Array.isArray(x.presets)) x.presets = [];
  x.eqPreset = typeof x.eqPreset === 'string' ? x.eqPreset : 'Flat';
  x.fxPreset = typeof x.fxPreset === 'string' ? x.fxPreset : '';
  return x;
}

// ---------------------------------------------------------------------------------------------- state

export interface Host {
  /** Current settings.sound from the app store. */
  get(): SoundSettings | undefined;
  /** Write settings.sound into the store (in memory, instant). */
  set(s: SoundSettings): void;
  /** Persist settings.sound (debounced by this module). */
  save(s: SoundSettings): Promise<void>;
  videoId(): string | undefined;
  audio(): HTMLAudioElement | null;
}

let host: Host | null = null;
let ctx: AudioContext | null = null;
let analyser: AnalyserNode | null = null;
let src: AudioNode | null = null;
let cur: SoundSettings = defaultSound();

export const getSound = () => cur;

/** True when the Web Audio graph has to be in the path (needs the AudioContext). */
export function graphNeeded(s: SoundSettings = cur): boolean {
  return s.extra || activeFx(s).length > 0 || effWidth(s) !== 1;
}

function activeFx(s: SoundSettings): string[] {
  if (!s.fxOn) return [];
  return FX_ORDER.filter((id) => s.fx?.[id]?.on);
}
function effWidth(s: SoundSettings): number {
  if (s.fxOn && s.fx?.mono?.on) return 0;
  if (s.fxOn && s.fx?.widen?.on) return clamp(num(fxOf(s, 'widen').amount, 1.6), 1, 2.5);
  if (s.extra) return s.width;
  return 1;
}

// ---------------------------------------------------------------------------------------------- node helpers

/** Collects the nodes of one effect so that it can be stopped and disconnected as a unit. */
class B {
  nodes: AudioNode[] = [];
  srcs: (OscillatorNode | AudioBufferSourceNode)[] = [];
  timers: ReturnType<typeof setInterval>[] = [];
  constructor(readonly c: AudioContext) {}
  add<T extends AudioNode>(n: T): T { this.nodes.push(n); return n; }
  g(v = 1) { const n = this.add(this.c.createGain()); n.gain.value = v; return n; }
  /** Gain that always upmixes mono to stereo (so channel splitters see two channels). */
  st() { const n = this.g(); n.channelCount = 2; n.channelCountMode = 'explicit'; n.channelInterpretation = 'speakers'; return n; }
  f(type: BiquadFilterType, freq: number, q = 0.707, gain = 0) {
    const n = this.add(this.c.createBiquadFilter()); n.type = type; n.frequency.value = freq; n.Q.value = q; n.gain.value = gain; return n;
  }
  d(max = 1, t = 0) { const n = this.add(this.c.createDelay(max)); n.delayTime.value = t; return n; }
  lfo(rate: number) { const o = this.c.createOscillator(); o.type = 'sine'; o.frequency.value = rate; o.start(); this.srcs.push(o); this.nodes.push(o); return o; }
  stop() {
    for (const o of this.srcs) { try { o.stop(); } catch { /* already stopped */ } }
    for (const t of this.timers) clearInterval(t);
    for (const n of this.nodes) { try { n.disconnect(); } catch { /* not connected */ } }
    this.nodes = []; this.srcs = []; this.timers = [];
  }
}

interface FxInst { i: AudioNode; o: AudioNode; set(p: Record<string, number>): void; b: B }

const sm = (p: AudioParam, v: number, tc = 0.03) => { if (ctx) p.setTargetAtTime(v, ctx.currentTime, tc); else p.value = v; };

const irCache = new Map<string, AudioBuffer>();
/** Small generated impulse response: decaying noise that gets darker with time. */
function impulse(c: BaseAudioContext, kind: number): AudioBuffer {
  const k = clamp(Math.round(kind), 0, 3);
  const key = `${k}-${c.sampleRate}`;
  const hit = irCache.get(key);
  if (hit) return hit;
  const rt60 = [0.5, 1.8, 3.8, 5.5][k], pre = [0.003, 0.02, 0.03, 0.05][k];
  const len = Math.floor(c.sampleRate * (rt60 * 1.15 + pre));
  const buf = c.createBuffer(2, len, c.sampleRate);
  for (let ch = 0; ch < 2; ch++) {
    const d = buf.getChannelData(ch);
    let y = 0;
    for (let i = 0; i < len; i++) {
      const t = i / c.sampleRate - pre;
      if (t < 0) continue;
      const damp = 0.15 + 0.78 * Math.min(1, t / rt60);
      y = y * damp + (Math.random() * 2 - 1) * (1 - damp);
      d[i] = y * Math.exp((-6.9 * t) / rt60) * 1.6;
    }
  }
  irCache.set(key, buf);
  return buf;
}

let crackleBuf: AudioBuffer | null = null;
function crackleBuffer(c: BaseAudioContext): AudioBuffer {
  if (crackleBuf && crackleBuf.sampleRate === c.sampleRate) return crackleBuf;
  const len = c.sampleRate * 3;
  const buf = c.createBuffer(1, len, c.sampleRate);
  const d = buf.getChannelData(0);
  let pop = 0;
  for (let i = 0; i < len; i++) {
    let v = (Math.random() * 2 - 1) * 0.012; // faint hiss
    if (Math.random() < 0.00012) pop = (Math.random() < 0.5 ? -1 : 1) * (0.3 + Math.random() * 0.7);
    v += pop; pop *= 0.82;
    d[i] = v;
  }
  crackleBuf = buf;
  return buf;
}

function distCurve(drive: number): Float32Array<ArrayBuffer> {
  const n = 1024, k = drive * 40, curve = new Float32Array(n);
  for (let i = 0; i < n; i++) { const x = (i * 2) / (n - 1) - 1; curve[i] = k < 0.01 ? x : ((3 + k) * x * 20 * (Math.PI / 180)) / (Math.PI + k * Math.abs(x)); }
  return curve;
}

// ---------------------------------------------------------------------------------------------- effect factories

type Make = (b: B) => { i: AudioNode; o: AudioNode; set(p: Record<string, number>): void };
const MAKERS: Record<string, Make> = {
  reverb: (b) => {
    const i = b.g(), o = b.g(), dry = b.g(), wet = b.g(), conv = b.add(b.c.createConvolver());
    i.connect(dry); dry.connect(o); i.connect(conv); conv.connect(wet); wet.connect(o);
    let kind = -1;
    return { i, o, set: (p) => {
      const k = Math.round(p.kind);
      if (k !== kind) { kind = k; conv.buffer = impulse(b.c, k); }
      sm(dry.gain, Math.cos((p.mix * Math.PI) / 2)); sm(wet.gain, Math.sin((p.mix * Math.PI) / 2));
    } };
  },
  pan8d: (b) => {
    const i = b.g(), pan = b.add(b.c.createPanner());
    pan.panningModel = 'HRTF'; pan.distanceModel = 'inverse'; pan.refDistance = 1; pan.rolloffFactor = 0;
    i.connect(pan);
    let speed = 0.12, ang = 0, last = performance.now();
    const place = () => {
      const now = performance.now(); ang += ((now - last) / 1000) * speed * Math.PI * 2; last = now;
      pan.positionX.value = Math.sin(ang) * 1.5; pan.positionY.value = 0; pan.positionZ.value = -Math.cos(ang) * 1.5;
    };
    place();
    b.timers.push(setInterval(place, 30));
    return { i, o: pan, set: (p) => { speed = p.speed; } };
  },
  crossfeed: (b) => {
    const i = b.st(), o = b.g(), sp = b.add(b.c.createChannelSplitter(2)), mg = b.add(b.c.createChannelMerger(2));
    i.connect(sp);
    const dL = b.g(), dR = b.g(), xL = b.g(), xR = b.g();
    const lpL = b.f('lowpass', 700), lpR = b.f('lowpass', 700), dlL = b.d(0.01, 0.0003), dlR = b.d(0.01, 0.0003);
    sp.connect(dL, 0); dL.connect(mg, 0, 0);
    sp.connect(dR, 1); dR.connect(mg, 0, 1);
    sp.connect(lpL, 0); lpL.connect(dlL); dlL.connect(xL); xL.connect(mg, 0, 1); // left into right ear
    sp.connect(lpR, 1); lpR.connect(dlR); dlR.connect(xR); xR.connect(mg, 0, 0);
    mg.connect(o);
    return { i, o, set: (p) => { sm(xL.gain, p.amount * 0.7); sm(xR.gain, p.amount * 0.7); sm(dL.gain, 1 - p.amount * 0.25); sm(dR.gain, 1 - p.amount * 0.25); } };
  },
  echo: (b) => {
    const i = b.g(), o = b.g(), dl = b.d(1.5, 0.35), fb = b.g(0.4), wet = b.g(0.3);
    i.connect(o); i.connect(dl); dl.connect(fb); fb.connect(dl); dl.connect(wet); wet.connect(o);
    return { i, o, set: (p) => { sm(dl.delayTime, p.time, 0.05); sm(fb.gain, p.feedback); sm(wet.gain, p.mix); } };
  },
  bassfx: (b) => {
    const i = b.g(), sh = b.f('lowshelf', 90), pk = b.f('peaking', 45, 1.1);
    i.connect(sh); sh.connect(pk);
    return { i, o: pk, set: (p) => { sm(sh.gain, p.amount); sm(pk.gain, p.sub); } };
  },
  karaoke: (b) => {
    const i = b.st(), o = b.g(), sp = b.add(b.c.createChannelSplitter(2));
    i.connect(sp);
    const side = b.g(), neg = b.g(-1), hp = b.f('highpass', 120), wet = b.g(1), dry = b.g(0), lp = b.f('lowpass', 120), bass = b.g(0);
    sp.connect(side, 0); sp.connect(neg, 1); neg.connect(side); // L - R (centre cancels)
    side.connect(hp); hp.connect(wet); wet.connect(o);
    i.connect(dry); dry.connect(o);
    i.connect(lp); lp.connect(bass); bass.connect(o);
    return { i, o, set: (p) => { sm(wet.gain, p.amount * 0.9); sm(dry.gain, 1 - p.amount); sm(bass.gain, p.amount * 0.8); } };
  },
  lofi: (b) => {
    const i = b.g(), o = b.g(), lp = b.f('lowpass', 4500, 0.8), hp = b.f('highpass', 110), dl = b.d(0.05, 0.01), sat = b.add(b.c.createWaveShaper());
    sat.curve = distCurve(0.12);
    i.connect(hp); hp.connect(lp); lp.connect(sat); sat.connect(dl); dl.connect(o);
    const slow = b.lfo(0.55), slowG = b.g(0), fast = b.lfo(4.3), fastG = b.g(0);
    slow.connect(slowG); slowG.connect(dl.delayTime); fast.connect(fastG); fastG.connect(dl.delayTime);
    const cr = b.c.createBufferSource(); cr.buffer = crackleBuffer(b.c); cr.loop = true; cr.start(); b.srcs.push(cr); b.nodes.push(cr);
    const crG = b.g(0); cr.connect(crG); crG.connect(o);
    return { i, o, set: (p) => { sm(lp.frequency, p.tone); sm(slowG.gain, p.wow * 0.0025); sm(fastG.gain, p.wow * 0.0004); sm(crG.gain, p.crackle * 1.4); } };
  },
  telephone: (b) => {
    const i = b.g(), hp = b.f('highpass', 350, 0.8), lp = b.f('lowpass', 3000, 0.8), pk = b.f('peaking', 1400, 1, 4), o = b.g(1.1);
    i.connect(hp); hp.connect(lp); lp.connect(pk); pk.connect(o);
    return { i, o, set: (p) => { const r = p.style >= 0.5; sm(hp.frequency, r ? 180 : 350); sm(lp.frequency, r ? 6500 : 3000); sm(pk.gain, r ? 2 : 4); } };
  },
  underwater: (b) => {
    const i = b.g(), lp = b.f('lowpass', 600, 1.2), o = b.g(1.4);
    i.connect(lp); lp.connect(o);
    const l = b.lfo(0.35), lg = b.g(150); l.connect(lg); lg.connect(lp.frequency);
    return { i, o, set: (p) => { const f = 1500 - p.muffle * 1250; sm(lp.frequency, f); sm(lg.gain, f * 0.25); } };
  },
  chorus: (b) => {
    const i = b.g(), o = b.g(), dry = b.g(), wet = b.g(), d1 = b.d(0.06, 0.025), d2 = b.d(0.06, 0.035);
    i.connect(dry); dry.connect(o); i.connect(d1); i.connect(d2); d1.connect(wet); d2.connect(wet); wet.connect(o);
    const l1 = b.lfo(0.8), l2 = b.lfo(0.9), g1 = b.g(0.002), g2 = b.g(0.002);
    l1.connect(g1); g1.connect(d1.delayTime); l2.connect(g2); g2.connect(d2.delayTime);
    return { i, o, set: (p) => {
      sm(l1.frequency, p.rate); sm(l2.frequency, p.rate * 1.13); sm(g1.gain, p.depth * 0.005); sm(g2.gain, p.depth * 0.005);
      sm(dry.gain, 1 - p.mix * 0.5); sm(wet.gain, p.mix * 0.7);
    } };
  },
  flanger: (b) => {
    const i = b.g(), o = b.g(), dl = b.d(0.02, 0.003), fb = b.g(0.5), wet = b.g(0.7);
    i.connect(o); i.connect(dl); dl.connect(fb); fb.connect(dl); dl.connect(wet); wet.connect(o);
    const l = b.lfo(0.25), lg = b.g(0.002); l.connect(lg); lg.connect(dl.delayTime);
    return { i, o, set: (p) => { sm(l.frequency, p.rate); sm(lg.gain, p.depth * 0.0026); sm(fb.gain, p.feedback); } };
  },
  phaser: (b) => {
    const i = b.g(), o = b.g(), dry = b.g(0.6), wet = b.g(0.6);
    const aps = [0, 1, 2, 3].map(() => b.f('allpass', 700, 0.8));
    i.connect(dry); dry.connect(o); i.connect(aps[0]);
    for (let k = 0; k < 3; k++) aps[k].connect(aps[k + 1]);
    aps[3].connect(wet); wet.connect(o);
    const l = b.lfo(0.5), lg = b.g(400);
    l.connect(lg); for (const a of aps) lg.connect(a.frequency);
    return { i, o, set: (p) => { sm(l.frequency, p.rate); sm(lg.gain, p.depth * 600); } };
  },
  tremolo: (b) => {
    const i = b.g(), g = b.g(0.75), l = b.lfo(5), lg = b.g(0.25);
    i.connect(g); l.connect(lg); lg.connect(g.gain);
    return { i, o: g, set: (p) => { sm(l.frequency, p.rate); sm(lg.gain, p.depth / 2); sm(g.gain, 1 - p.depth / 2); } };
  },
  distortion: (b) => {
    const i = b.g(), o = b.g(), sh = b.add(b.c.createWaveShaper()), dry = b.g(), wet = b.g(), pre = b.g(1.4);
    sh.oversample = '4x';
    i.connect(dry); dry.connect(o); i.connect(pre); pre.connect(sh); sh.connect(wet); wet.connect(o);
    let last = -1;
    return { i, o, set: (p) => { if (Math.abs(p.drive - last) > 0.005) { last = p.drive; sh.curve = distCurve(p.drive); } sm(dry.gain, 1 - p.mix); sm(wet.gain, p.mix * 0.8); } };
  },
};

const fxInst = new Map<string, FxInst>();
function paramsOf(id: string): Record<string, number> {
  const p = fxOf(cur, id), o: Record<string, number> = {};
  for (const d of fxDef(id)?.params ?? []) o[d.key] = clamp(num(p[d.key], d.def), d.min, d.max);
  return o;
}

// ---------------------------------------------------------------------------------------------- fixed nodes

interface Fixed {
  norm: GainNode; nightComp: DynamicsCompressorNode; nightMake: GainNode;
  bass: BiquadFilterNode; clarity: BiquadFilterNode; eq: BiquadFilterNode[];
  boost: GainNode; comp: DynamicsCompressorNode; limiter: DynamicsCompressorNode; fade: GainNode;
}
let N: Fixed | null = null;
let W: { b: B; i: AudioNode; o: AudioNode; set(w: number): void } | null = null;

function ensureNodes() {
  if (!ctx || N) return;
  const c = ctx;
  const comp = (t: number, knee: number, ratio: number, att: number, rel: number) => {
    const n = c.createDynamicsCompressor(); n.threshold.value = t; n.knee.value = knee; n.ratio.value = ratio; n.attack.value = att; n.release.value = rel; return n;
  };
  const bq = (type: BiquadFilterType, f: number, q: number) => { const n = c.createBiquadFilter(); n.type = type; n.frequency.value = f; n.Q.value = q; return n; };
  const eq = EQ_FREQS.map((f, k) => bq(k === 0 ? 'lowshelf' : k === 9 ? 'highshelf' : 'peaking', f, 1.2));
  const bass = bq('lowshelf', 100, 0.8), clarity = bq('peaking', 3500, 0.9);
  bass.connect(clarity); clarity.connect(eq[0]);
  for (let k = 0; k < 9; k++) eq[k].connect(eq[k + 1]);
  const nightComp = comp(-42, 24, 8, 0.005, 0.3), nightMake = c.createGain();
  nightMake.gain.value = 1.3; nightComp.connect(nightMake);
  N = {
    norm: c.createGain(), nightComp, nightMake, bass, clarity, eq,
    boost: c.createGain(),
    comp: comp(-16, 12, 3, 0.008, 0.25), // gentle glue after the boost
    limiter: comp(-1, 0, 20, 0.001, 0.06), // fast, hard: catches what is left
    fade: c.createGain(),
  };
}

/** Stereo width stage: mid/side with a side gain (0 = mono, 1 = unchanged, 2 = wide). Built once, wired only when used. */
function ensureWidth() {
  if (!ctx || W) return;
  const b = new B(ctx);
  const i = b.st(), sp = b.add(ctx.createChannelSplitter(2)), mg = b.add(ctx.createChannelMerger(2));
  const mid = b.g(0.5), side = b.g(0.5), sideNeg = b.g(-0.5);
  i.connect(sp);
  sp.connect(mid, 0); sp.connect(mid, 1);
  sp.connect(side, 0); sp.connect(sideNeg, 1); sideNeg.connect(side);
  const sL = b.g(1), sR = b.g(-1);
  // out L = M + w*S, out R = M - w*S
  mid.connect(mg, 0, 0); mid.connect(mg, 0, 1);
  side.connect(sL); sL.connect(mg, 0, 0); side.connect(sR); sR.connect(mg, 0, 1);
  const o = b.g(); mg.connect(o);
  W = { b, i, o, set: (w) => { sm(sL.gain, w); sm(sR.gain, -w); } };
}

// ---------------------------------------------------------------------------------------------- routing

let builtSig = '';
let dipTimer: ReturnType<typeof setTimeout> | null = null;
let measuring = false;
let wired: AudioNode[] = [];

function signature(): string {
  if (!graphNeeded()) return 'bypass';
  const w = effWidth(cur);
  return [cur.extra ? 'E' : '-', cur.extra && cur.normalize ? 'n' : '-', cur.extra && cur.night ? 'N' : '-', w !== 1 ? 'W' : '-', activeFx(cur).join(',')].join('|');
}

function route() {
  if (!ctx || !analyser || !src) return;
  const sig = signature();
  if (!dipTimer && sig === builtSig) return;
  const live = builtSig !== 'bypass' && builtSig !== '' && sig !== 'bypass' && ctx.state === 'running' && N;
  if (live) {
    // Active -> active: a very short fade hides the click of re-wiring.
    sm(N!.fade.gain, 0, 0.004);
    if (dipTimer) clearTimeout(dipTimer);
    dipTimer = setTimeout(() => { dipTimer = null; rebuild(); if (N && ctx) sm(N.fade.gain, 1, 0.012); }, 20);
  } else {
    if (dipTimer) { clearTimeout(dipTimer); dipTimer = null; }
    rebuild();
  }
}

function rebuild() {
  if (!ctx || !analyser || !src) return;
  const sig = signature();
  try { src.disconnect(); } catch { /* nothing connected */ }
  for (const n of wired) { try { n.disconnect(); } catch { /* ignore */ } }
  wired = [];
  if (sig === 'bypass') {
    for (const id of [...fxInst.keys()]) dropFx(id);
    src.connect(analyser);
    builtSig = sig;
    if (N) sm(N.fade.gain, 1, 0.01);
    if (measuring && meas) src.connect(meas);
    return;
  }
  ensureNodes();
  const n = N!;
  const act = activeFx(cur);
  for (const id of [...fxInst.keys()]) if (!act.includes(id)) dropFx(id);
  for (const id of act) if (!fxInst.has(id)) makeFx(id);
  const segs: { i: AudioNode; o: AudioNode }[] = [];
  if (cur.extra) {
    if (cur.normalize) segs.push({ i: n.norm, o: n.norm });
    if (cur.night) segs.push({ i: n.nightComp, o: n.nightMake });
    segs.push({ i: n.bass, o: n.eq[9] });
  }
  if (effWidth(cur) !== 1) { ensureWidth(); segs.push(W!); }
  for (const id of act) { const f = fxInst.get(id)!; segs.push({ i: f.i, o: f.o }); }
  if (cur.extra) { segs.push({ i: n.boost, o: n.boost }); segs.push({ i: n.comp, o: n.comp }); }
  segs.push({ i: n.limiter, o: n.limiter }, { i: n.fade, o: n.fade });
  let prev: AudioNode = src;
  for (const s of segs) { prev.connect(s.i); prev = s.o; wired.push(s.o); }
  prev.connect(analyser);
  builtSig = sig;
  if (measuring && meas) src.connect(meas);
  sm(n.fade.gain, 1, 0.01);
  updateParams();
}

function makeFx(id: string) {
  if (!ctx || !MAKERS[id]) return;
  const b = new B(ctx);
  const m = MAKERS[id](b);
  fxInst.set(id, { ...m, b });
  m.set(paramsOf(id));
}
function dropFx(id: string) {
  const f = fxInst.get(id);
  if (!f) return;
  f.b.stop();
  fxInst.delete(id);
}

function updateParams() {
  if (!ctx) return;
  if (N) {
    const n = N;
    sm(n.boost.gain, cur.extra ? Math.pow(cur.boost, 1.25) : 1, 0.02);
    sm(n.bass.gain, cur.bass); sm(n.clarity.gain, cur.clarity);
    n.eq.forEach((f, k) => sm(f.gain, cur.eq[k]));
  }
  if (W) W.set(effWidth(cur));
  for (const [id, f] of fxInst) f.set(paramsOf(id));
}

// ---------------------------------------------------------------------------------------------- playback rate FX

let rateTouched = false;
function applyRate() {
  const el = host?.audio();
  if (!el) return;
  let r = 1, pitchy = false;
  if (cur.fxOn) {
    const f = (id: string) => (cur.fx?.[id]?.on ? fxOf(cur, id) : null);
    const sl = f('slowed'), nc = f('nightcore'), pi = f('pitch'), sp = f('speed');
    if (sl) { r *= clamp(num(sl.rate, 0.8), 0.5, 0.95); pitchy = true; }
    if (nc) { r *= clamp(num(nc.rate, 1.25), 1.05, 1.6); pitchy = true; }
    if (pi && num(pi.semi, 0) !== 0) { r *= Math.pow(2, clamp(num(pi.semi, 0), -12, 12) / 12); pitchy = true; }
    if (sp) r *= clamp(num(sp.rate, 1.25), 0.5, 2);
  }
  r = clamp(r, 0.25, 4);
  if (r === 1 && !rateTouched) return;
  rateTouched = r !== 1 || rateTouched;
  const keep = !pitchy;
  try {
    if (el.preservesPitch !== keep) el.preservesPitch = keep;
    if (el.defaultPlaybackRate !== r) el.defaultPlaybackRate = r; // survives a new src
    if (Math.abs(el.playbackRate - r) > 1e-6) el.playbackRate = r;
  } catch { /* ignore */ }
  if (r === 1) rateTouched = false;
}

// ---------------------------------------------------------------------------------------------- loudness normalization

const GAIN_KEY = 'nava.fx.gain';
const TARGET_DB = -16;
let gains: Record<string, number> | null = null;
function gainCache(): Record<string, number> {
  if (gains) return gains;
  try { gains = JSON.parse(localStorage.getItem(GAIN_KEY) || '{}') || {}; } catch { gains = {}; }
  return gains!;
}
function saveGain(vid: string, g: number) {
  const c = gainCache();
  delete c[vid]; c[vid] = +g.toFixed(3);
  const keys = Object.keys(c);
  if (keys.length > 1500) for (const k of keys.slice(0, keys.length - 1200)) delete c[k];
  try { localStorage.setItem(GAIN_KEY, JSON.stringify(c)); } catch { /* storage unavailable */ }
}

let meas: AnalyserNode | null = null;
let mBuf: Float32Array<ArrayBuffer> | null = null;
let mTimer: ReturnType<typeof setInterval> | null = null;
let mAcc = 0, mN = 0, mTicks = 0, mVid = '';

function setNorm(g: number, tc = 0.4) { if (N && ctx) sm(N.norm.gain, g, tc); }

function stopMeasure() {
  if (mTimer) { clearInterval(mTimer); mTimer = null; }
  if (measuring && src && meas) { try { src.disconnect(meas); } catch { /* ignore */ } }
  measuring = false;
}

/** (Re)start loudness handling for the current track: use the cached gain, else measure the first seconds. */
function startNormalize() {
  stopMeasure();
  if (!ctx || !src) return;
  ensureNodes();
  const vid = host?.videoId() ?? '';
  if (!cur.extra || !cur.normalize) { setNorm(1, 0.1); return; }
  const cached = vid ? gainCache()[vid] : undefined;
  if (cached) { setNorm(cached, 0.15); return; }
  setNorm(1, 0.15);
  if (!vid) return;
  meas ??= Object.assign(ctx.createAnalyser(), { fftSize: 2048 });
  mBuf ??= new Float32Array(meas.fftSize);
  mVid = vid; mAcc = 0; mN = 0; mTicks = 0;
  try { src.connect(meas); measuring = true; } catch { return; }
  mTimer = setInterval(measureTick, 250);
}

function measureTick() {
  const el = host?.audio();
  if (!meas || !mBuf || !el || (host?.videoId() ?? '') !== mVid) { stopMeasure(); return; }
  if (el.paused || el.muted || el.volume < 0.05 || ctx?.state !== 'running') return;
  mTicks++;
  meas.getFloatTimeDomainData(mBuf);
  let ms = 0;
  for (let i = 0; i < mBuf.length; i++) ms += mBuf[i] * mBuf[i];
  ms /= mBuf.length;
  const v = Math.max(el.volume, 0.05); // the element volume is applied before the graph
  ms /= v * v;
  if (10 * Math.log10(ms + 1e-12) > -55) { mAcc += ms; mN++; }
  if (mN >= 12) {
    const mean = 10 * Math.log10(mAcc / mN + 1e-12);
    const g = clamp(Math.pow(10, (TARGET_DB - mean) / 20), 0.5, 2.5);
    setNorm(g, 1.2);
    if (mN >= 60 || mTicks >= 120) { saveGain(mVid, g); stopMeasure(); }
  } else if (mTicks >= 120) stopMeasure();
}

// ---------------------------------------------------------------------------------------------- per-track memory

const TRACK_KEY = 'nava.fx.tracks';
type TrackMem = Pick<SoundSettings, 'eq' | 'eqPreset' | 'bass' | 'clarity' | 'width' | 'night' | 'fxOn' | 'fx' | 'fxPreset'>;
function readTracks(): Record<string, TrackMem> { try { return JSON.parse(localStorage.getItem(TRACK_KEY) || '{}') || {}; } catch { return {}; } }
function rememberTrack() {
  if (!cur.perTrack) return;
  const vid = host?.videoId();
  if (!vid) return;
  const all = readTracks();
  delete all[vid];
  all[vid] = { eq: cur.eq, eqPreset: cur.eqPreset, bass: cur.bass, clarity: cur.clarity, width: cur.width, night: cur.night, fxOn: cur.fxOn, fx: cur.fx, fxPreset: cur.fxPreset };
  const keys = Object.keys(all);
  if (keys.length > 600) for (const k of keys.slice(0, keys.length - 500)) delete all[k];
  try { localStorage.setItem(TRACK_KEY, JSON.stringify(all)); } catch { /* ignore */ }
}

// ---------------------------------------------------------------------------------------------- public API

let persistTimer: ReturnType<typeof setTimeout> | null = null;
function schedulePersist() {
  if (persistTimer) clearTimeout(persistTimer);
  persistTimer = setTimeout(async () => {
    persistTimer = null;
    const snap = cur;
    try { await host?.save(snap); } catch { /* the store shows its own error toast */ }
    if (cur === snap) host?.set(cur); // the store replaced its object with the saved copy: keep our newest values
  }, 400);
}

/** Make `s` the live sound settings: re-route if the structure changed, update parameters, rate, loudness. */
function applyLive(s: SoundSettings, wasNorm: boolean) {
  cur = s;
  route();
  updateParams();
  applyRate();
  const wantNorm = cur.extra && cur.normalize;
  if (wantNorm !== wasNorm) startNormalize();
}

/** Change settings.sound (instant in the audio graph and the UI, saved a moment later). */
export function patchSound(patch: Partial<SoundSettings>, opts: { remember?: boolean } = {}) {
  const wasNorm = cur.extra && cur.normalize;
  const next = sanitize({ ...cur, ...patch });
  host?.set(next);
  applyLive(next, wasNorm);
  if (opts.remember !== false) rememberTrack();
  schedulePersist();
}

/** Change one effect (any of its params, or `on`). */
export function setFx(id: string, patch: Partial<FxParams>) {
  const was = cur.fx?.[id] ?? {};
  patchSound({ fx: { ...cur.fx, [id]: { ...was, ...patch } as FxParams }, fxPreset: '', ...(patch.on === true ? { fxOn: true } : {}) });
}

export function setEqBand(i: number, v: number) {
  const eq = cur.eq.slice(); eq[i] = clamp(v, -12, 12);
  patchSound({ eq, eqPreset: 'Custom' });
}
export function setEqPreset(name: string) {
  const g = EQ_PRESETS[name];
  if (g) patchSound({ eq: g.slice(), eqPreset: name });
}

/** Apply a combo preset (built in or user) - replaces the effect settings and turns FX on. */
export function applyFxPreset(name: string) {
  const own = cur.presets.find((p) => p.name === name);
  const fx = own?.fx ?? FX_PRESETS[name];
  if (!fx) return;
  patchSound({ fx: JSON.parse(JSON.stringify(fx)), fxOn: true, fxPreset: name });
}
/** Speaker / headphone mode: only touches crossfeed and widener. */
export function applyOutputMode(name: string) {
  const o = OUTPUT_PRESETS[name];
  if (!o) return;
  patchSound({ fx: { ...cur.fx, ...JSON.parse(JSON.stringify(o)) }, fxOn: true, fxPreset: '' });
}
export function saveFxPreset(name: string) {
  const n = name.trim().slice(0, 40);
  if (!n) return;
  const fx: FxMap = JSON.parse(JSON.stringify(cur.fx));
  const presets: SoundPreset[] = [...cur.presets.filter((p) => p.name !== n), { name: n, fx }];
  patchSound({ presets, fxPreset: n });
}
export function deleteFxPreset(name: string) {
  patchSound({ presets: cur.presets.filter((p) => p.name !== name), fxPreset: cur.fxPreset === name ? '' : cur.fxPreset });
}
export function resetFx() { patchSound({ fx: {}, fxPreset: '' }); }

// --- volume / boost helpers (the element volume stays 0..1, the excess lives in the boost gain)

/** Slider level 0..3: element volume, or the boost once the volume is at 100%. */
export function levelOf(volume: number, s: SoundSettings | undefined = cur): number {
  return s?.extra && volume >= 0.999 ? clamp(s.boost, 1, 3) : volume;
}
export function setLevel(v: number, setVolume: (x: number) => void) {
  if (v <= 1.001 || !cur.extra) { setVolume(Math.min(1, v)); if (cur.extra && cur.boost !== 1) patchSound({ boost: 1 }); return; }
  setVolume(1);
  patchSound({ boost: Math.round(clamp(v, 1, 3) * 100) / 100 });
}
/** Ctrl+Up / Ctrl+Down: step the boost in 10 % steps (turns Extra Sound on when boosting). Returns the new level. */
export function stepBoost(dir: 1 | -1, volume: number, setVolume: (x: number) => void): number {
  const lvl = levelOf(volume);
  if (dir > 0 && lvl < 1) { setVolume(1); return 1; }
  const next = clamp(Math.round((Math.max(lvl, 1) + dir * 0.1) * 100) / 100, 1, 3);
  if (dir > 0 && !cur.extra) { setVolume(1); patchSound({ extra: true, boost: next }); return next; }
  if (cur.extra) patchSound({ boost: next });
  return next;
}

/** Extra Sound / FX bring the AudioContext into play (tap() must have run). */
export function bindFx(h: Host) {
  host = h;
  cur = sanitize(h.get());
  const el = h.audio();
  if (el) {
    el.addEventListener('loadstart', onTrackStart);
    el.addEventListener('playing', () => applyRate());
    el.addEventListener('loadedmetadata', () => applyRate());
  }
  applyRate();
}

function onTrackStart() {
  if (cur.perTrack) {
    const vid = host?.videoId();
    const m = vid ? readTracks()[vid] : undefined;
    if (m) {
      const next = sanitize({ ...cur, ...m });
      host?.set(next);
      applyLive(next, cur.extra && cur.normalize);
      schedulePersist();
    }
  }
  applyRate();
  startNormalize();
}

/** App.svelte calls this when settings.sound changed outside this module (load, reset, external save). */
export function syncSound(s: SoundSettings | undefined) {
  if (!s) return;
  let same = false;
  try { same = JSON.stringify(s) === JSON.stringify(cur); } catch { /* ignore */ }
  if (same) return;
  applyLive(sanitize(s), cur.extra && cur.normalize);
}

/** Called by viz.tap() once the AudioContext and the media element source exist. */
export function attachSource(c: AudioContext, an: AnalyserNode, source: AudioNode) {
  ctx = c; analyser = an; src = source;
  builtSig = '';
  rebuild();
  startNormalize();
}
