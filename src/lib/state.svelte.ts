import { api, artistsText, errText, isLocal, isRadio, isServer, type AuthStatus, type Bootstrap, type Item, type Settings, type VisualizerSettings } from './api';
import { supportTick } from './support';
import { VIZ_STYLES, nextStyle } from './viz';

export type View =
  | { name: 'home' }
  | { name: 'search'; q?: string }
  | { name: 'library' }
  | { name: 'downloads' }
  | { name: 'import' }
  | { name: 'settings'; section?: string }
  | { name: 'album'; id: string }
  | { name: 'playlist'; id: string }
  | { name: 'artist'; id: string }
  | { name: 'localplaylist'; id: string }
  | { name: 'server'; id?: string; tab?: string }
  | { name: 'favorites' } | { name: 'liked' } | { name: 'history' } | { name: 'local' } | { name: 'downloaded' } | { name: 'removed' } | { name: 'blocked' } | { name: 'explore' } | { name: 'charts' } | { name: 'radio' } | { name: 'mix' } | { name: 'assistant' };

export interface TrackMenu { x: number; y: number; item: Item; onRemove?: () => void; removeLabel?: string }

export interface ToastAction { label: string; run: () => void }
export interface Toast { id: number; text: string; kind: 'info' | 'error' | 'success'; actions?: ToastAction[] }

function navLoad(): { view: View; history: View[] } | null {
  try { const r = sessionStorage.getItem('nava.nav'); return r ? JSON.parse(r) : null; } catch { return null; }
}
function navSave(view: View, history: View[]) {
  try { sessionStorage.setItem('nava.nav', JSON.stringify({ view, history: history.slice(-50) })); } catch { /* storage blocked */ }
}

class AppStore {
  // The current page survives a WebView reload (crash / dev reload) instead of jumping back to Discover.
  view = $state<View>(navLoad()?.view ?? { name: 'home' });
  history = $state<View[]>(navLoad()?.history ?? []);
  fwd = $state<View[]>([]);
  /** Direction of the last navigation (page transition + scroll restore). */
  navDir = $state<'fwd' | 'back'>('fwd');
  /** Scroll position per page, restored when going back/forward. */
  scrolls: Record<string, number> = {};
  /** Loaded page data per page key, so going back never refetches. */
  pageData = new Map<string, { at: number; data: unknown }>();
  /** Bumped by F5 / Ctrl+R / the refresh button: the current page refetches. */
  refreshTick = $state(0);
  /** Visualizer-only mode: the animation fills the window. */
  vizOnly = $state(false);
  /** The FX popover above the player bar. */
  fxOpen = $state(false);
  boot = $state<Bootstrap | null>(null);
  settings = $state<Settings | null>(null);
  auth = $state<AuthStatus>({ signedIn: false, method: 'none', hasClient: false });
  toasts = $state<Toast[]>([]);
  queueOpen = $state(false);
  nowPlayingOpen = $state(false);
  nowPlayingFull = $state(false);
  /** Now Playing shows only the lyrics (Lyrics button / L). */
  lyricsOnly = $state(false);

  toggleLyrics() {
    if (this.nowPlayingOpen && this.lyricsOnly) { this.nowPlayingOpen = false; this.nowPlayingFull = false; this.lyricsOnly = false; }
    else { this.nowPlayingOpen = true; this.lyricsOnly = true; }
  }
  /** Full-screen visualizer (true window full screen). */
  vizFull = $state(false);
  /** Phone mode: compact phone-style player window (src/lib/phone.ts). */
  phone = $state(false);
  /** Phone mode: window kept above other windows. */
  phonePin = $state(false);
  /** Phone mode: the "Up next" sheet is open. */
  phoneQueue = $state(false);
  /** Track dragged from a list (dropped on a sidebar playlist). */
  dragItem: Item | null = null;
  cachedTick = $state(0);
  searchFocusTick = $state(0);
  focusAccount = false;
  /** Tracks waiting for the 'Add to playlist' picker (null = closed). */
  pickFor = $state<Item[] | null>(null);
  playlistsTick = $state(0);
  /** Songs in 'Removed by cleanup' (sidebar entry shows when > 0). */
  removedCount = $state(0);
  /** Sticky notice with one action (e.g. 'Cleanup removed N songs - Review'). */
  notice = $state<{ text: string; action: string; go?: View } | null>(null);
  /** Open track context menu (right-click or the "more" button). */
  menu = $state<TrackMenu | null>(null);
  openMenu(e: MouseEvent, item: Item, extra: Partial<TrackMenu> = {}) {
    e.preventDefault();
    e.stopPropagation();
    let x = e.clientX, y = e.clientY;
    const t = e.currentTarget as HTMLElement | null;
    if ((e.type === 'click' || e.type === 'keydown' || !isFinite(x)) && t?.getBoundingClientRect) { const r = t.getBoundingClientRect(); x = r.left; y = r.bottom + 4; }
    this.menu = { x, y, item: $state.snapshot(item) as Item, ...extra };
  }  private toastId = 0;

  getPage<T>(key: string, maxAgeMs = 30 * 60_000): T | undefined {
    const e = this.pageData.get(key);
    return e && Date.now() - e.at < maxAgeMs ? (e.data as T) : undefined;
  }
  setPage(key: string, data: unknown) {
    this.pageData.set(key, { at: Date.now(), data });
    if (this.pageData.size > 60) this.pageData.delete(this.pageData.keys().next().value!);
  }

  private saveScroll() {
    const m = document.getElementById('main-scroll');
    if (m) this.scrolls[JSON.stringify(this.view)] = m.scrollTop;
  }

  go(v: View) {
    this.nowPlayingOpen = false;
    // Personal-server artists / albums / playlists open in the Server view.
    if ((v.name === 'album' || v.name === 'artist' || v.name === 'playlist') && v.id.startsWith('srv:')) v = { name: 'server', id: v.id };
    if (JSON.stringify(v) === JSON.stringify(this.view)) return;
    this.saveScroll();
    this.history.push(this.view);
    if (this.history.length > 50) this.history.shift();
    this.fwd = [];
    this.navDir = 'fwd';
    this.view = v;
    navSave(this.view, this.history);
  }

  back() {
    if (this.nowPlayingOpen) { this.nowPlayingOpen = false; return; }
    const v = this.history.pop();
    if (!v) return;
    this.saveScroll();
    this.fwd.push(this.view);
    this.navDir = 'back';
    this.view = v;
    navSave(this.view, this.history);
  }

  forward() {
    const v = this.fwd.pop();
    if (!v) return;
    this.saveScroll();
    this.history.push(this.view);
    this.navDir = 'back'; // restores the remembered scroll of that page too
    this.view = v;
    navSave(this.view, this.history);
  }

  open(item: Item) {
    if (item.kind === 'artist' && item.browseId) this.go({ name: 'artist', id: item.browseId });
    else if ((item.kind === 'album' || item.kind === 'single' || item.kind === 'ep') && item.browseId) this.go({ name: 'album', id: item.browseId });
    else if (item.kind === 'playlist' && (item.playlistId || item.browseId)) this.go({ name: 'playlist', id: (item.playlistId || item.browseId)! });
  }

  toast(text: string, kind: Toast['kind'] = 'info', actions?: ToastAction[], ms?: number) {
    const id = ++this.toastId;
    this.toasts = [...this.toasts, { id, text, kind, actions }];
    setTimeout(() => this.dismissToast(id), ms ?? (kind === 'error' ? 6000 : 3500));
  }

  dismissToast(id: number) { this.toasts = this.toasts.filter((t) => t.id !== id); }

  /** Settings > About, scrolled to the Support Nava card (sidebar heart, support reminder). */
  openSupport() {
    this.go({ name: 'settings', section: 'about' });
    setTimeout(() => document.getElementById('nava-support')?.scrollIntoView({ behavior: 'smooth', block: 'center' }), 120);
  }

  /** Visualizer style picker dialog. */
  vizPicker = $state(false);
  /** Live strip height in px (the page pads its bottom by this). */
  vizPx = $state(140);

  setViz(p: Partial<VisualizerSettings>) {
    if (!this.settings) return;
    this.saveSettings({ visualizer: { ...$state.snapshot(this.settings.visualizer), ...p } as VisualizerSettings });
  }
  /** Stored strip size for the current style: px (> 1) or a fraction of the content area. */
  vizSize(): number {
    const v = this.settings?.visualizer;
    if (!v) return 140;
    return v.sizes?.[v.style] ?? v.height ?? 140;
  }
  setVizSize(size: number) {
    const v = this.settings?.visualizer;
    if (!v) return;
    this.vizOnly = false;
    this.setViz({ height: size, sizes: { ...(v.sizes ?? {}), [v.style]: size } });
  }
  /** V: Small > Medium > Half > Full > Visualizer only > Small. */
  cycleVizSize() {
    if (this.vizOnly) { this.vizOnly = false; this.setVizSize(VIZ_SIZES[0].v); return; }
    const cur = this.vizSize();
    const i = VIZ_SIZES.findIndex((s) => Math.abs(s.v - cur) < 0.01);
    if (i === VIZ_SIZES.length - 1) { this.vizOnly = true; return; }
    // A free (dragged) size jumps to the next snap above it.
    const next = i >= 0 ? i + 1 : cur <= 1 ? (cur < 0.5 ? 2 : 3) : cur < 140 ? 1 : 2;
    this.setVizSize(VIZ_SIZES[next].v);
  }
  /** Shift+V / chip: next style (inside favorites when there are at least two). */
  cycleVizStyle(dir = 1) {
    const v = this.settings?.visualizer;
    if (!v) return;
    const fav = (v.favorites ?? []).filter((f) => VIZ_STYLES.some((s) => s.id === f));
    if (fav.length >= 2) {
      const i = fav.indexOf(v.style);
      this.setViz({ style: fav[(i + dir + fav.length) % fav.length] });
    } else this.setViz({ style: nextStyle(v.style, dir) });
  }

  async saveSettings(patch: Partial<Settings>) {
    if (!this.settings) return;
    const next = { ...$state.snapshot(this.settings), ...patch } as Settings;
    try {
      this.settings = await api.saveSettings(next);
      applyAccent(this.settings.accent);
    } catch (e) {
      this.toast(errText(e), 'error');
    }
  }
}

export const VIZ_SIZES = [
  { v: 108, name: 'Small' },
  { v: 140, name: 'Medium' },
  { v: 0.5, name: 'Half' },
  { v: 1, name: 'Full' },
];

export const app = new AppStore();

export const ACCENTS: Record<string, { name: string; color: string; soft: string; on?: string }> = {
  mint: { name: 'Mint', color: '#2EE6A6', soft: 'rgba(46,230,166,.14)', on: '#04140D' },
  pomegranate: { name: 'Pomegranate (pink)', color: '#FF3D6E', soft: 'rgba(255,61,110,.16)', on: '#FFFFFF' },
  turquoise: { name: 'Turquoise', color: '#2DE2C6', soft: 'rgba(45,226,198,.16)', on: '#04140D' },
  saffron: { name: 'Saffron', color: '#FFB547', soft: 'rgba(255,181,71,.16)', on: '#1A1000' },
  violet: { name: 'Violet', color: '#8B5CF6', soft: 'rgba(139,92,246,.18)', on: '#FFFFFF' },
};

export function applyAccent(name: string) {
  const a = ACCENTS[name] ?? ACCENTS.mint;
  document.documentElement.style.setProperty('--accent', a.color);
  document.documentElement.style.setProperty('--accent-soft', a.soft);
  document.documentElement.style.setProperty('--on-accent', a.on ?? '#04140D');
}

type Repeat = 'off' | 'all' | 'one';

class PlayerStore {
  queue = $state<Item[]>([]);
  index = $state(-1);
  playing = $state(false);
  loading = $state(false);
  position = $state(0);
  duration = $state(0);
  buffered = $state(0);
  volume = $state(0.8);
  muted = $state(false);
  shuffle = $state(false);
  repeat = $state<Repeat>('off');
  liked = $state<Record<string, boolean>>({});
  fav = $state<Record<string, boolean>>({});
  keep = $state<Record<string, boolean>>({});
  /** Disliked songs: hidden, never queued, never downloaded. */
  blocked = $state<Record<string, boolean>>({});
  private ok = (i: Item) => !!i.videoId && !this.blocked[i.videoId];
  /** Tracks YouTube refuses here (region/rights): greyed out and skipped. */
  unavailable = $state<Record<string, string>>({});
  /** Collection (album/playlist/artist/mix key) the queue was started from. */
  source = $state<string | null>(null);
  /** Collection whose tracks are being fetched by a card's play button. */
  sourceLoading = $state<string | null>(null);
  private session: { item: Item; started: number; listened: number; lastPos: number } | null = null;
  current = $derived(this.index >= 0 ? this.queue[this.index] : undefined);
  audio: HTMLAudioElement | null = null;
  private radioFetching = false;
  /** Last ~60 played ids, so radio refills never repeat what was just heard. */
  private recentIds: string[] = [];
  private lastStateSent = 0;

  attach(el: HTMLAudioElement) {
    this.audio = el;
    el.volume = this.volume;
    el.addEventListener('timeupdate', () => {
      this.position = el.currentTime;
      const s = this.session;
      if (s && !el.paused) { const d = el.currentTime - s.lastPos; if (d > 0 && d < 2) s.listened += d; s.lastPos = el.currentTime; }
      const now = Date.now();
      if (now - this.lastStateSent > 5000) { this.lastStateSent = now; api.mediaState(!el.paused, el.currentTime).catch(() => {}); }
      if (el.buffered.length) this.buffered = el.buffered.end(el.buffered.length - 1);
    });
    el.addEventListener('durationchange', () => { if (isFinite(el.duration)) this.duration = el.duration; });
    el.addEventListener('playing', () => { this.playing = true; this.loading = false; api.mediaState(true, el.currentTime).catch(() => {}); });
    el.addEventListener('pause', () => { this.playing = false; api.mediaState(false, el.currentTime).catch(() => {}); });
    el.addEventListener('waiting', () => { this.loading = true; });
    el.addEventListener('canplay', () => { this.loading = false; });
    el.addEventListener('ended', () => this.onEnded());
    el.addEventListener('seeked', () => { if (this.session) this.session.lastPos = el.currentTime; });
    window.addEventListener('beforeunload', () => this.finishSession(false));
    el.addEventListener('error', () => {
      if (!el.src) return;
      this.loading = false;
      const t = this.current;
      api.log('warn', `audio element error for ${t?.videoId}: ${el.error?.message ?? el.error?.code}`);
      app.toast(`Could not play "${t?.title ?? 'track'}"; skipping`, 'error');
      setTimeout(() => this.next(), 800);
    });
  }

  async playList(items: Item[], start = 0, source: string | null = null) {
    const playable = items.filter(this.ok);
    if (!playable.length) return;
    this.source = source;
    const startItem = items[start];
    let idx = startItem ? playable.indexOf(startItem) : 0;
    if (idx < 0 && startItem) idx = Math.max(0, playable.findIndex((p) => items.indexOf(p) > start));
    if (idx < 0) idx = 0;
    this.queue = playable;
    await this.playAt(idx);
  }

  mixBuilding = $state(false);
  /** MIX: local sources first (starts at once), then YouTube likes + server songs woven into the rest of the queue. */
  async playMix() {
    if (this.mixBuilding) return;
    this.mixBuilding = true;
    try {
      const first = await api.mixBuild('fast', []);
      if (first.length) await this.playList(first, 0, 'mix');
      const more = await api.mixBuild('more', this.queue.map((q) => q.videoId!).filter(Boolean)).catch(() => [] as Item[]);
      if (!first.length) {
        if (more.length) await this.playList(more, 0, 'mix');
        else app.toast('MIX is empty: turn on more sources, or like, star or download some songs first', 'info');
        return;
      }
      if (more.length && this.source === 'mix') {
        // Weave the slower sources in, one after each local track.
        const head = this.queue.slice(0, this.index + 1), rest = this.queue.slice(this.index + 1), out: Item[] = [];
        for (let a = 0, b = 0; a < rest.length || b < more.length;) { if (a < rest.length) out.push(rest[a++]); if (b < more.length) out.push(more[b++]); }
        this.queue = [...head, ...out];
      }
    } catch (e) { app.toast(errText(e), 'error'); }
    finally { this.mixBuilding = false; }
  }

  private mixExtending = false;
  /** Near the end of a MIX: another batch that skips what was already queued (or a fresh shuffle once all are used). */
  async extendMix() {
    if (this.mixExtending) return;
    this.mixExtending = true;
    try {
      const ids = this.queue.map((q) => q.videoId!).filter(Boolean);
      let add = await api.mixBuild('fast', ids);
      if (!add.length) add = await api.mixBuild('fast', ids.slice(-30));
      if (add.length && this.source === 'mix') this.queue = [...this.queue, ...add.slice(0, 60)];
    } catch { /* keep playing what is queued */ }
    finally { this.mixExtending = false; }
  }

  /** Plays a single track and fills the queue with its radio. */
  async playRadio(item: Item, source: string | null = null) {
    this.source = source;
    this.queue = [item];
    await this.playAt(0);
    this.extendWithRadio(true);
  }

  addToQueue(items: Item[], next = false) {
    const playable = items.filter(this.ok);
    if (!playable.length) return;
    if (this.index < 0) { this.playList(playable, 0); return; }
    const q = [...this.queue];
    if (next) q.splice(this.index + 1, 0, ...playable); else q.push(...playable);
    this.queue = q;
    app.toast(playable.length === 1 ? `Added "${playable[0].title}" to queue` : `Added ${playable.length} tracks to queue`, 'success');
  }

  removeAt(i: number) {
    if (i === this.index) return;
    const q = [...this.queue];
    q.splice(i, 1);
    if (i < this.index) this.index--;
    this.queue = q;
  }

  async playAt(i: number) {
    const item = this.queue[i];
    if (!item || !this.audio) return;
    this.finishSession(false);
    this.session = { item: $state.snapshot(item) as Item, started: Math.floor(Date.now() / 1000), listened: 0, lastPos: 0 };
    supportTick();
    if (isServer(item)) api.serverScrobble(item.videoId!, false).catch(() => {});
    this.index = i;
    if (item.videoId) this.recentIds = [...this.recentIds.filter((x) => x !== item.videoId), item.videoId].slice(-60);
    this.loading = true;
    this.position = 0;
    this.duration = item.duration ?? 0;
    try {
      const url = await api.prepareTrack($state.snapshot(item) as Item);
      this.audio.src = url;
      await this.audio.play().catch((e) => api.log('warn', `play() rejected: ${e}`));
      api.mediaUpdate(item.title, artistsText(item), item.album?.name ?? '', item.thumbnail ?? null, item.duration ?? null).catch(() => {});
      // Prefetch the next track into the cache for gapless-ish, network-light playback.
      const nxt = this.queue[i + 1];
      // Resolve the next two URLs early so skipping starts at once.
      for (const q of this.queue.slice(i + 1, i + 3)) if (q.videoId && !isLocal(q)) setTimeout(() => api.preresolve($state.snapshot(q) as Item).catch(() => {}), 1500);
      if (nxt && !isLocal(nxt)) setTimeout(() => api.prefetch($state.snapshot(nxt) as Item).catch(() => {}), 4000);
      if (i >= this.queue.length - 2) { if (this.source === 'mix') this.extendMix(); else this.extendWithRadio(false); }
    } catch (e) {
      this.loading = false;
      app.toast(errText(e), 'error');
    }
  }

  async extendWithRadio(fromStart: boolean) {
    const seed = this.current;
    if (!seed?.videoId || isLocal(seed) || this.radioFetching) return;
    this.radioFetching = true;
    try {
      const more = await api.upNext(seed.videoId);
      const have = new Set([...this.queue.map((q) => q.videoId), ...this.recentIds]);
      const add = more.filter((m) => this.ok(m) && !have.has(m.videoId));
      if (add.length) this.queue = [...this.queue, ...add.slice(0, fromStart ? 40 : 25)];
    } catch (e) {
      api.log('warn', `radio failed: ${errText(e)}`);
    } finally {
      this.radioFetching = false;
    }
  }

  toggle() {
    if (!this.audio) return;
    if (this.index < 0 && this.queue.length) { this.playAt(0); return; }
    if (this.audio.paused) this.audio.play().catch(() => {}); else this.audio.pause();
  }
  play() { this.audio?.play().catch(() => {}); }
  pause() { this.audio?.pause(); }

  next() {
    if (!this.queue.length) return;
    const okAt = (i: number) => this.ok(this.queue[i]);
    if (this.shuffle && this.queue.length > 1) {
      const pool = this.queue.map((_, i) => i).filter((i) => i !== this.index && okAt(i));
      if (pool.length) this.playAt(pool[Math.floor(Math.random() * pool.length)]);
      return;
    }
    for (let i = this.index + 1; i < this.queue.length; i++) if (okAt(i)) { this.playAt(i); return; }
    if (this.repeat === 'all') { const i = this.queue.findIndex((q) => this.ok(q)); if (i >= 0) this.playAt(i); }
  }

  prev() {
    if (!this.audio) return;
    if (this.audio.currentTime > 3 || this.index <= 0) { this.audio.currentTime = 0; return; }
    this.playAt(this.index - 1);
  }

  /** Writes the play to history: completed when it reached the natural end or >= 90% was heard. */
  finishSession(ended: boolean) {
    const s = this.session;
    this.session = null;
    if (!s || !s.item.videoId || isRadio(s.item)) return;
    const dur = this.duration || s.item.duration || 0;
    const completed = ended || (dur > 0 && s.listened >= dur * 0.9);
    if (s.listened < 2 && !completed) return;
    api.historyRecord(s.item, s.started, Math.round(s.listened * 1000), completed).catch(() => {});
    if (completed && isServer(s.item)) api.serverScrobble(s.item.videoId!, true).catch(() => {});
  }

  private onEnded() {
    this.finishSession(true);
    if (this.repeat === 'one' && this.audio) {
      const cur = this.current;
      if (cur) this.session = { item: $state.snapshot(cur) as Item, started: Math.floor(Date.now() / 1000), listened: 0, lastPos: 0 };
      this.audio.currentTime = 0; this.audio.play().catch(() => {}); return;
    }
    this.next();
  }

  seek(t: number) {
    if (!this.audio) return;
    this.audio.currentTime = Math.max(0, Math.min(t, this.duration || t));
    this.position = this.audio.currentTime;
  }

  setVolume(v: number) {
    this.volume = Math.max(0, Math.min(1, v));
    if (this.audio) { this.audio.volume = this.volume; this.audio.muted = false; }
    this.muted = false;
    clearTimeout(this.volTimer);
    this.volTimer = setTimeout(() => app.saveSettings({ volume: this.volume }), 800);
  }
  private volTimer: ReturnType<typeof setTimeout> | undefined;

  toggleMute() {
    this.muted = !this.muted;
    if (this.audio) this.audio.muted = this.muted;
  }

  cycleRepeat() { this.repeat = this.repeat === 'off' ? 'all' : this.repeat === 'all' ? 'one' : 'off'; }

  async toggleLike(item?: Item) {
    const it = item ?? this.current;
    if (!it?.videoId) return;
    const id = it.videoId;
    const now = !this.liked[id];
    this.liked = { ...this.liked, [id]: now };
    if (isRadio(it)) {
      // A live station: the heart saves it to Radio > Favorites.
      try { await api.radioFavoriteId(id.slice(6), now); app.toast(now ? 'Station saved to Radio favorites' : 'Station removed from Radio favorites', 'success'); }
      catch (e) { this.liked = { ...this.liked, [id]: !now }; app.toast(errText(e), 'error'); }
      return;
    }
    try {
      await api.likeTrack($state.snapshot(it) as Item, now);
      const mp3 = now && app.settings?.autoSaveLiked && !isLocal(it);
      app.toast(now ? (mp3 ? 'Liked - saving MP3 to Music\\Nava\\Liked' : 'Added to Liked songs') : 'Removed from Liked songs', 'success');
    } catch (e) {
      this.liked = { ...this.liked, [id]: !now };
      app.toast(errText(e), 'error');
    }
  }

  async toggleFavorite(item?: Item) {
    const it = item ?? this.current;
    if (!it?.videoId) return;
    if (isRadio(it)) { this.toggleLike(it); return; }
    const id = it.videoId;
    const on = !this.fav[id];
    this.fav = { ...this.fav, [id]: on };
    try { await api.favoriteSet($state.snapshot(it) as Item, on); app.toast(on ? 'Added to Favorites' : 'Removed from Favorites', 'success'); app.playlistsTick++; }
    catch (e) { this.fav = { ...this.fav, [id]: !on }; app.toast(errText(e), 'error'); }
  }

  /** Dislike: never plays again, hidden from lists, never downloaded. Undo from Settings > Disliked songs. */
  async toggleBlock(item?: Item) {
    const it = item ?? this.current;
    if (!it?.videoId) return;
    const id = it.videoId;
    const on = !this.blocked[id];
    this.blocked = { ...this.blocked, [id]: on };
    if (on) {
      if (this.fav[id]) this.fav = { ...this.fav, [id]: false };
      if (this.liked[id]) this.liked = { ...this.liked, [id]: false };
    }
    try {
      await api.blockSet($state.snapshot(it) as Item, on);
      app.toast(on ? `Disliked "${it.title}" - it will not play again` : `"${it.title}" can play again`, 'success');
      app.playlistsTick++;
    } catch (e) { this.blocked = { ...this.blocked, [id]: !on }; app.toast(errText(e), 'error'); return; }
    if (on) {
      const wasCurrent = this.current?.videoId === id;
      const q = this.queue.filter((x, i) => x.videoId !== id || i === this.index);
      if (wasCurrent) { this.queue = q; this.next(); if (this.current?.videoId === id) this.pause(); }
      else { const cur = this.current; this.queue = q; this.index = cur ? q.indexOf(cur) : -1; }
    }
  }

  async toggleKeep(item: Item) {
    if (!item.videoId) return;
    const id = item.videoId;
    const on = !this.keep[id];
    this.keep = { ...this.keep, [id]: on };
    try { await api.keepSet($state.snapshot(item) as Item, on); app.toast(on ? 'Smart cleanup will never remove this song' : 'Smart cleanup may remove this song again', 'success'); }
    catch (e) { this.keep = { ...this.keep, [id]: !on }; app.toast(errText(e), 'error'); }
  }

  /** Plays an album / playlist / artist / mix straight from a card, without opening it. */
  async playCollection(item: Item) {
    const key = collectionKey(item);
    if (!key) return;
    if (this.source === key && this.current) { this.toggle(); return; }
    if (this.sourceLoading === key) return;
    this.sourceLoading = key;
    try {
      let tracks: Item[] = [];
      const pid = item.playlistId || item.browseId || '';
      if (pid.startsWith('srv:')) {
        tracks = (await api.serverOpen(pid)).collection.tracks;
        if (!tracks.length) throw new Error('No songs here');
      } else if (item.kind === 'artist' && item.browseId) {
        const a = await api.artist(item.browseId);
        tracks = a.sections.flatMap((s) => s.items).filter((i) => i.videoId && (i.kind === 'song' || i.kind === 'video'));
        if (!tracks.length) throw new Error('No songs found for this artist');
      } else if (item.kind === 'album' || item.kind === 'single' || item.kind === 'ep') tracks = (await api.album(item.browseId!)).tracks;
      else if (/^(RD|VLRD)/.test(pid)) tracks = await api.upNext('', pid.replace(/^VL/, ''));
      else {
        try { tracks = (await api.playlist(pid)).tracks; } catch (e) { if (!pid.startsWith('RD')) throw e; }
        if (!tracks.length) tracks = await api.upNext('', pid.replace(/^VL/, ''));
      }
      if (!tracks.some((t) => t.videoId)) throw new Error('Nothing playable here');
      await this.playList(tracks, 0, key);
    } catch (e) {
      app.toast(errText(e), 'error');
    } finally {
      if (this.sourceLoading === key) this.sourceLoading = null;
    }
  }

  /** Backend gave up on a track (region block / every fallback failed): skip it instead of spinning. */
  failed(videoId: string, message: string, unavailable: boolean) {
    if (unavailable) this.unavailable = { ...this.unavailable, [videoId]: message };
    const cur = this.current;
    if (cur?.videoId !== videoId) return;
    app.toast(unavailable ? `"${cur.title}" is not available in your region - skipped` : `Could not load "${cur.title}" - skipped`, 'error');
    this.loading = false;
    if (this.audio) { this.audio.removeAttribute('src'); this.audio.load(); }
    setTimeout(() => this.next(), 500);
  }

  markCached(videoId: string) {
    this.queue = this.queue.map((q) => (q.videoId === videoId ? { ...q, cached: true } : q));
  }
}

export const player = new PlayerStore();

let hoverT: ReturnType<typeof setTimeout> | undefined;
/** Hovering a song for a moment resolves its stream URL in the background (one click then plays at once). */
export function hoverResolve(item: Item | null) {
  clearTimeout(hoverT);
  if (!item?.videoId || isLocal(item) || item.cached) return;
  const it = $state.snapshot(item) as Item;
  hoverT = setTimeout(() => api.preresolve(it).catch(() => {}), 300);
}

/** Low-priority pre-resolve of the first tracks of a list that just became visible (each id once per session). */
const listSeen = new Set<string>();
let listT: ReturnType<typeof setTimeout> | undefined;
export function listResolve(items: Item[], n = 3) {
  const pick = items.filter((t) => t.videoId && !isLocal(t) && !t.cached && (t.kind === 'song' || t.kind === 'video') && !listSeen.has(t.videoId!)).slice(0, n);
  if (!pick.length) return;
  const snap = pick.map((t) => $state.snapshot(t) as Item);
  clearTimeout(listT);
  listT = setTimeout(() => snap.forEach((t, i) => { listSeen.add(t.videoId!); setTimeout(() => api.preresolve(t).catch(() => {}), i * 700); }), 1200);
}

export function collectionKey(item: Item): string | null {
  if (item.videoId && (item.kind === 'song' || item.kind === 'video' || item.kind === 'local')) return null;
  const id = item.playlistId || item.browseId;
  return id ? `${item.kind}:${id}` : null;
}
