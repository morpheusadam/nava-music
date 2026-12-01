// Original kawaii pixel pets drawn for Nava (CC0, see third_party/pets/CREDITS.md).
// Each pet is a front-facing 16x16 chibi authored as its LEFT half (8 columns) and mirrored,
// placed on a 20x16 canvas so tails fit on the right. Frames are rendered once to data URLs.

export type Eyes = 'open' | 'happy' | 'closed';
export type Feet = 'both' | 'a' | 'b';
export interface Pose { eyes: Eyes; feet: Feet; tear?: boolean }

interface PetDef {
  id: string; name: string;
  ears: string[]; // rows 0-4, 8 chars
  body?: string[]; // rows 5-15 override (11 rows, 8 chars)
  pal: Record<string, string>;
  sym?: [number, number, string][]; // left-half pixels, mirrored
  tail?: { x: number; y: number; rows: string[] };
}

// Shared head + body: o outline, b body, w eye surround, e eye, m muzzle, k blush, n nose, l belly, f feet.
const BODY = [
  '..obbbbb', // 5
  '.obbbbbb', // 6
  '.obwebbb', // 7
  '.obwebmm', // 8
  '.obkmmmn', // 9
  '..obmmmm', // 10
  '...obbll', // 11
  '..obbbll', // 12
  '..obbbll', // 13
  '..obbbbb', // 14
  '...fff..', // 15
];
const EARS = {
  pointed: ['........', '..o.....', '..oo....', '..oao...', '..oaaooo'],
  tall: ['..o.....', '..oo....', '..oao...', '..oaao..', '..oaaooo'],
  round: ['........', '........', '..ooo...', '.oaaao..', '.oaaoooo'],
  tiny: ['........', '........', '........', '..oo....', '.oaaoooo'],
  long: ['..ooo...', '..oao...', '..oao...', '..oao...', '..oaoooo'],
  none: ['........', '........', '........', '........', '...ooooo'],
  horns: ['........', '........', '..h.....', '..hh....', '...hoooo'],
};
const O = '#2b2233', E = '#1c1722', K = '#f49ab0';

export const PETS: PetDef[] = [
  { id: 'shiba', name: 'Shiba', ears: EARS.pointed,
    pal: { o: O, b: '#e8923c', w: '#e8923c', e: E, m: '#fbe8cf', k: K, n: '#3b2b2b', l: '#fbe8cf', f: '#5a3a22', a: '#f8d2a8' },
    tail: { x: 16, y: 8, rows: ['.oo.', 'obmo', 'obbo', '.oo.'] } },
  { id: 'kitsune', name: 'Kitsune', ears: EARS.tall,
    pal: { o: O, b: '#f6f1ea', w: '#e4485a', e: E, m: '#ffffff', k: K, n: '#e4485a', l: '#ffffff', f: '#c9bfb4', a: '#e4485a', x: '#e4485a' },
    tail: { x: 16, y: 6, rows: ['..o.', '.oxo', '.obo', 'obbo', 'obbo', 'obbo', '.obo', '..oo'] } },
  { id: 'tanuki', name: 'Tanuki', ears: EARS.round,
    pal: { o: O, b: '#9a7a5c', w: '#3d2f28', e: '#f3e7d3', m: '#efdcc0', k: K, n: '#2b1f1a', l: '#efdcc0', f: '#3d2f28', a: '#3d2f28', x: '#3d2f28' },
    tail: { x: 16, y: 9, rows: ['.oo.', 'obbo', 'oxxo', 'obbo', '.oo.'] } },
  { id: 'redpanda', name: 'Red panda', ears: EARS.round,
    pal: { o: O, b: '#c8562a', w: '#fff3e6', e: E, m: '#fff3e6', k: K, n: '#2b1f1a', l: '#4a2a1c', f: '#3a2116', a: '#fff3e6', x: '#7a321a' },
    tail: { x: 16, y: 8, rows: ['.oo.', 'oxbo', 'obxo', 'oxbo', 'obxo', '.oo.'] } },
  { id: 'bunny', name: 'Bunny', ears: EARS.long,
    pal: { o: O, b: '#fbf0f3', w: '#fbf0f3', e: '#c0304e', m: '#ffffff', k: K, n: '#f07a98', l: '#ffffff', f: '#e7cfd6', a: '#f7b6c8' },
    tail: { x: 16, y: 12, rows: ['.o.', 'omo', '.o.'] } },
  { id: 'penguin', name: 'Penguin', ears: EARS.none,
    pal: { o: '#151520', b: '#2c3448', w: '#ffffff', e: E, m: '#ffffff', k: K, n: '#f5a623', l: '#ffffff', f: '#f5a623' } },
  { id: 'hamster', name: 'Hamster', ears: EARS.tiny,
    pal: { o: O, b: '#ebb36c', w: '#ebb36c', e: E, m: '#fff6ea', k: '#f6889f', n: '#d9657e', l: '#fff6ea', f: '#f2b6a0', a: '#f6a5b6' } },
  { id: 'mochi', name: 'Mochi slime', ears: EARS.none,
    body: ['........', '....oooo', '..oollbb', '.obllbbb', '.obbbbbb', 'obbbebbb', 'obbbebbb', 'obbkbbbn', 'obbbbbbb', '.obbbbbb', '..oooooo'],
    pal: { o: '#3a5a48', b: '#a8ecc4', w: '#a8ecc4', e: E, m: '#a8ecc4', k: K, n: '#3a5a48', l: '#e8fff1' } },
  { id: 'dragon', name: 'Chibi dragon', ears: EARS.horns,
    pal: { o: O, b: '#3fbfa2', w: '#3fbfa2', e: E, m: '#8ee0c8', k: K, n: '#1f6b5a', l: '#f5d76e', f: '#1f6b5a', h: '#f8e7a0', g: '#8a6fd6' },
    sym: [[2, 11, 'o'], [1, 12, 'o'], [2, 12, 'g'], [1, 13, 'o'], [2, 13, 'g']],
    tail: { x: 16, y: 10, rows: ['..oo', '.obo', 'obo.', 'oo..'] } },
];
export const DEFAULT_PET = 'shiba';

const W = 20, H = 16, OFF = 2;

function grid(p: PetDef): string[][] {
  const rows = [...p.ears, ...(p.body ?? BODY)];
  const g: string[][] = Array.from({ length: H }, () => Array(W).fill('.'));
  rows.forEach((r, y) => { for (let x = 0; x < 8; x++) { g[y][OFF + x] = r[x]; g[y][OFF + 15 - x] = r[x]; } });
  for (const [x, y, c] of p.sym ?? []) { g[y][OFF + x] = c; g[y][OFF + 15 - x] = c; }
  if (p.tail) p.tail.rows.forEach((r, dy) => [...r].forEach((c, dx) => { if (c !== '.') g[p.tail!.y + dy][p.tail!.x + dx] = c; }));
  return g;
}

function applyPose(src: string[][], pose: Pose): string[][] {
  const g = src.map((r) => [...r]);
  // Eyes are the vertical 2-pixel 'e' pairs.
  for (let y = 0; y < H - 1; y++) for (let x = 0; x < W; x++) {
    if (g[y][x] !== 'e' || src[y + 1][x] !== 'e') continue;
    if (pose.eyes === 'closed') { g[y][x] = 'w'; g[y + 1][x - 1] = 'e'; g[y + 1][x + 1] = 'e'; }
    else if (pose.eyes === 'happy') { g[y + 1][x] = 'w'; g[y + 1][x - 1] = 'e'; g[y + 1][x + 1] = 'e'; }
    if (pose.tear) g[y + 2][x] = 't';
  }
  if (pose.feet !== 'both') {
    // Lift one foot: the foot on the chosen half moves up a row.
    const half = pose.feet === 'a' ? [0, W / 2] : [W / 2, W];
    for (let x = half[0]; x < half[1]; x++) if (src[H - 1][x] === 'f') { g[H - 1][x] = '.'; g[H - 2][x] = 'f'; }
  }
  return g;
}

const cache = new Map<string, string>();
/** Data URL of one 20x16 frame (scaled 1:1; CSS scales it with image-rendering: pixelated). */
export function frame(id: string, pose: Pose): string {
  const key = `${id}|${pose.eyes}|${pose.feet}|${pose.tear ? 1 : 0}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const p = PETS.find((x) => x.id === id) ?? PETS[0];
  const g = applyPose(grid(p), pose);
  const c = document.createElement('canvas'); c.width = W; c.height = H;
  const ctx = c.getContext('2d')!;
  const pal: Record<string, string> = { f: p.pal.o, a: p.pal.b, h: p.pal.l, g: p.pal.b, x: p.pal.o, t: '#7fd3ff', ...p.pal };
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const ch = g[y][x];
    if (ch === '.' || !pal[ch]) continue;
    ctx.fillStyle = pal[ch]; ctx.fillRect(x, y, 1, 1);
  }
  const url = c.toDataURL();
  cache.set(key, url);
  return url;
}
export const SPRITE_W = W, SPRITE_H = H;
