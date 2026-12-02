// Phone mode: the same app in a compact phone-shaped window (380x760). Only the window and the layout change;
// the <audio> element, the Web Audio graph and the player store stay mounted (see PhonePlayer.svelte in App.svelte).
import { currentMonitor, getCurrentWindow, LogicalSize, PhysicalPosition, PhysicalSize } from '@tauri-apps/api/window';
import { app } from './state.svelte';

const KEY = 'nava.phone';
const PHONE_W = 380, PHONE_H = 760;
const PHONE_MIN = { w: 320, h: 560 };
const FULL_MIN = { w: 960, h: 620 };   // keep in sync with tauri.conf.json
const FULL_DEFAULT = { w: 1280, h: 820 };

interface Saved {
  on: boolean;
  pin: boolean;
  /** Full-size window before entering phone mode (physical px). */
  prev?: { x: number; y: number; w: number; h: number; max: boolean };
  /** Last phone window position (physical px). */
  pos?: { x: number; y: number };
}

function load(): Saved {
  try { const r = localStorage.getItem(KEY); if (r) return { on: false, pin: false, ...JSON.parse(r) }; } catch { /* storage blocked */ }
  return { on: false, pin: false };
}
function save(patch: Partial<Saved>) {
  try { localStorage.setItem(KEY, JSON.stringify({ ...load(), ...patch })); } catch { /* storage blocked */ }
}
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

let unMoved: (() => void) | undefined;
let moveT: ReturnType<typeof setTimeout> | undefined;

/** Keeps the window fully on the monitor it is on. */
async function placeOnScreen(x: number, y: number) {
  const win = getCurrentWindow();
  try {
    const size = await win.outerSize();
    const mon = await currentMonitor();
    if (mon) {
      const wa = mon.workArea ?? { position: mon.position, size: mon.size };
      x = Math.max(wa.position.x, Math.min(x, wa.position.x + wa.size.width - size.width));
      y = Math.max(wa.position.y, Math.min(y, wa.position.y + wa.size.height - size.height));
    }
  } catch { /* keep the requested position */ }
  await win.setPosition(new PhysicalPosition(Math.round(x), Math.round(y)));
}

async function watchMoves() {
  unMoved?.();
  const win = getCurrentWindow();
  unMoved = await win.onMoved((e) => {
    clearTimeout(moveT);
    moveT = setTimeout(() => { if (app.phone) save({ pos: { x: e.payload.x, y: e.payload.y } }); }, 400);
  });
}

export async function enterPhone(startup = false) {
  const win = getCurrentWindow();
  const st = load();
  app.vizFull = false; app.vizOnly = false; app.nowPlayingOpen = false; app.fxOpen = false; app.menu = null; app.pickFor = null;
  app.phone = true;
  app.phonePin = st.pin;
  try {
    let at: { x: number; y: number } | undefined = st.pos;
    if (!startup) {
      if (await win.isFullscreen()) { await win.setFullscreen(false); await sleep(120); }
      const max = await win.isMaximized();
      if (max) { await win.unmaximize(); await sleep(150); }
      const p = await win.outerPosition(), s = await win.innerSize();
      save({ prev: { x: p.x, y: p.y, w: s.width, h: s.height, max } });
      at = { x: p.x, y: p.y };
    }
    save({ on: true });
    await win.setMinSize(new LogicalSize(PHONE_MIN.w, PHONE_MIN.h));
    await win.setSize(new LogicalSize(PHONE_W, PHONE_H));
    await win.setAlwaysOnTop(app.phonePin);
    if (at) await placeOnScreen(at.x, at.y);
    await watchMoves();
  } catch (e) {
    console.warn('phone mode', e);
  }
}

export async function exitPhone() {
  const win = getCurrentWindow();
  const st = load();
  app.phone = false; app.phoneQueue = false;
  unMoved?.(); unMoved = undefined; clearTimeout(moveT);
  save({ on: false });
  try {
    await win.setAlwaysOnTop(false);
    await win.setMinSize(new LogicalSize(FULL_MIN.w, FULL_MIN.h));
    if (st.prev) {
      await win.setSize(new PhysicalSize(Math.max(st.prev.w, FULL_MIN.w), Math.max(st.prev.h, FULL_MIN.h)));
      await placeOnScreen(st.prev.x, st.prev.y);
      if (st.prev.max) await win.maximize();
    } else {
      await win.setSize(new LogicalSize(FULL_DEFAULT.w, FULL_DEFAULT.h));
      await win.center();
    }
  } catch (e) {
    console.warn('desktop mode', e);
  }
}

export async function togglePhonePin() {
  app.phonePin = !app.phonePin;
  save({ pin: app.phonePin });
  try { await getCurrentWindow().setAlwaysOnTop(app.phonePin); } catch { /* ignore */ }
}

/** App start: reopen in phone mode when it was left that way. */
export function initPhone() {
  if (load().on) void enterPhone(true);
}
