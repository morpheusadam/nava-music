/**
 * Sponsor slots (remote config, shows NOTHING unless sponsors.json says `enabled: true`).
 *
 * API for callers (Home Discover shelf, Pet sign, ...):
 *   import { sponsors } from '../lib/sponsors.svelte';
 *   const slot = $derived(sponsors.pick('feed'));          // SponsorSlot | null, reactive
 *   $effect(() => { if (slot) sponsors.seen(slot); });     // count ONE local impression when actually shown
 *   sponsors.open(slot);                                   // opens url (+ ?ref=nava) in the default browser
 *   sponsors.hide(slot);                                   // the x button: hides this slot for 7 days
 *   sponsors.supportUrl();                                 // '' when unset
 * Placements: 'sidebar' | 'feed' | 'empty' | 'pet'. pick() returns null (render nothing, zero layout) when
 * disabled remotely, switched off in Settings (showSponsors), outside start/end, over max_per_day,
 * outside `countries` (best effort from the system locale), or hidden by the user.
 * Everything is local: impressions and hides live in localStorage, nothing is ever sent anywhere.
 */
import { listen } from '@tauri-apps/api/event';
import { api } from './api';
import { app } from './state.svelte';

export type Placement = 'sidebar' | 'feed' | 'empty' | 'pet';
export interface SponsorSlot {
  id: string; placement: string; title: string; subtitle: string; image: string; url: string; accent: string;
  start: string; end: string; weight: number; countries: string[]; max_per_day: number;
}
export interface DonateEntry { label: string; url: string; icon: string; address: string }
export interface SponsorConfig { version: number; enabled: boolean; support_url: string; slots: SponsorSlot[]; donate?: DonateEntry[] }
/** Fallback support link: the card is never empty. */
export const TELEGRAM = 'https://t.me/Bineretweb';

const HIDE_MS = 7 * 24 * 3600 * 1000;
const K_HIDDEN = 'nava.sponsor.hidden';
const K_IMPS = 'nava.sponsor.imps';

function read<T>(k: string, d: T): T { try { const v = localStorage.getItem(k); return v ? (JSON.parse(v) as T) : d; } catch { return d; } }
function write(k: string, v: unknown) { try { localStorage.setItem(k, JSON.stringify(v)); } catch { /* ignore */ } }
function today(): string { const d = new Date(); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; }
function region(): string { try { return (navigator.language.split('-')[1] ?? '').toUpperCase(); } catch { return ''; } }
/** Only #rgb / #rrggbb accents are used (keeps remote text out of CSS). */
export function safeAccent(a: string): string { return /^#[0-9a-f]{3}([0-9a-f]{3})?$/i.test(a ?? '') ? a : ''; }

class Sponsors {
  cfg = $state<SponsorConfig | null>(null);
  /** Bumped when a slot is hidden so pick() re-evaluates. */
  private ver = $state(0);
  private chosen = new Map<string, string>();
  private started = false;

  async init() {
    if (this.started) return;
    this.started = true;
    await this.load();
    try { await listen('sponsors-updated', () => { this.chosen.clear(); void this.load(); }); } catch { /* ignore */ }
  }

  private async load() {
    try { this.cfg = await api.sponsorsConfig(); } catch { /* fail silently */ }
  }

  get on(): boolean { return !!this.cfg?.enabled && app.settings?.showSponsors !== false; }

  supportUrl(): string { return this.cfg?.support_url ?? ''; }

  /** Remote donate buttons / crypto entries (empty until sponsors.json has some). */
  donate(): DonateEntry[] { return this.cfg?.donate ?? []; }

  private eligible(s: SponsorSlot): boolean {
    const t = today();
    if (s.start && t < s.start) return false;
    if (s.end && t > s.end) return false;
    if (s.countries?.length && !s.countries.some((c) => c.toUpperCase() === region())) return false;
    const hid = read<Record<string, number>>(K_HIDDEN, {})[s.id];
    if (hid && hid > Date.now()) return false;
    if (s.max_per_day > 0 && (read<Record<string, Record<string, number>>>(K_IMPS, {})[t]?.[s.id] ?? 0) >= s.max_per_day) return false;
    return true;
  }

  pick(placement: Placement): SponsorSlot | null {
    void this.ver;
    if (!this.on || !this.cfg) return null;
    const pool = this.cfg.slots.filter((s) => s.placement === placement && this.eligible(s));
    if (!pool.length) return null;
    const keep = pool.find((s) => s.id === this.chosen.get(placement));
    if (keep) return keep;
    let r = Math.random() * pool.reduce((a, s) => a + (s.weight > 0 ? s.weight : 1), 0);
    let pick = pool[0];
    for (const s of pool) { r -= s.weight > 0 ? s.weight : 1; if (r <= 0) { pick = s; break; } }
    this.chosen.set(placement, pick.id);
    return pick;
  }

  /** One local impression (call once when the slot is actually on screen). */
  seen(s: SponsorSlot) {
    const t = today();
    const all = read<Record<string, Record<string, number>>>(K_IMPS, {});
    const day = all[t] ?? {};
    day[s.id] = (day[s.id] ?? 0) + 1;
    write(K_IMPS, { [t]: day });
  }

  hide(s: SponsorSlot) {
    const h = read<Record<string, number>>(K_HIDDEN, {});
    h[s.id] = Date.now() + HIDE_MS;
    write(K_HIDDEN, h);
    this.chosen.delete(s.placement);
    this.ver++;
  }

  open(s: SponsorSlot) {
    try {
      const u = new URL(s.url);
      u.searchParams.set('ref', 'nava');
      void api.openUrl(u.toString());
    } catch { /* bad url: ignore */ }
  }

  openSupport() {
    const u = this.supportUrl();
    if (u) void api.openUrl(u);
  }
}

export const sponsors = new Sponsors();
