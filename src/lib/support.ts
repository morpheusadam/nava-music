// One gentle "Support Nava" reminder: a single toast after 30 days of use or 100 tracks played.
// Shown at most once, ever; "Don't show again" (or just seeing it) stops it for good. Local only.
import { app } from './state.svelte';

const K = 'nava.support';
const DAY = 24 * 3600 * 1000;
interface S { first: number; plays: number; done: boolean }

function load(): S {
  try { const v = JSON.parse(localStorage.getItem(K) ?? 'null'); if (v && typeof v.first === 'number') return v; } catch { /* ignore */ }
  return { first: Date.now(), plays: 0, done: false };
}
function save(s: S) { try { localStorage.setItem(K, JSON.stringify(s)); } catch { /* ignore */ } }

/** Pure rule (exported for clarity/tests). */
export function shouldRemind(s: S, now: number): boolean {
  return !s.done && (s.plays >= 100 || now - s.first >= 30 * DAY);
}

/** Called once per started track. */
export function supportTick() {
  const s = load();
  if (s.done) return;
  s.plays++;
  if (!shouldRemind(s, Date.now())) { save(s); return; }
  s.done = true; // once, whatever the user clicks
  save(s);
  setTimeout(() => app.toast('Enjoying Nava? It is free and ad-free. A small donation keeps it alive.', 'info', [
    { label: 'Support ♥', run: () => app.openSupport() },
    { label: "Don't show again", run: () => {} },
  ], 12000), 4000);
}
