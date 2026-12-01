import { api, artistsText, errText, isLocal, type AuthStatus, type Bootstrap, type Item, type Settings } from './api';

export type View =
  | { name: 'home' }
  | { name: 'search'; q?: string }
  | { name: 'library' }
  | { name: 'downloads' }
  | { name: 'settings' }
  | { name: 'album'; id: string }
  | { name: 'playlist'; id: string }
  | { name: 'artist'; id: string }
  | { name: 'localplaylist'; id: string };

export interface Toast { id: number; text: string; kind: 'info' | 'error' | 'success' }

class AppStore {
  view = $state<View>({ name: 'home' });
  history: View[] = [];
  boot = $state<Bootstrap | null>(null);
  settings = $state<Settings | null>(null);
  auth = $state<AuthStatus>({ signedIn: false, method: 'none', hasClient: false });
  toasts = $state<Toast[]>([]);
  queueOpen = $state(false);
  nowPlayingOpen = $state(false);
  cachedTick = $state(0);
  searchFocusTick = $state(0);
  focusAccount = false;
  /** Tracks waiting for the 'Add to playlist' picker (null = closed). */
  pickFor = $state<Item[] | null>(null);
  playlistsTick = $state(0);
  private toastId = 0;

  go(v: View) {
    if (JSON.stringify(v) === JSON.stringify(this.view)) return;
    this.history.push(this.view);
    if (this.history.length > 50) this.history.shift();
    this.view = v;
    this.nowPlayingOpen = false;
  }

  back() {
    const v = this.history.pop();
    if (v) this.view = v;
  }

  open(item: Item) {
    if (item.kind === 'artist' && item.browseId) this.go({ name: 'artist', id: item.browseId });
    else if ((item.kind === 'album' || item.kind === 'single' || item.kind === 'ep') && item.browseId) this.go({ name: 'album', id: item.browseId });
    else if (item.kind === 'playlist' && (item.playlistId || item.browseId)) this.go({ name: 'playlist', id: (item.playlistId || item.browseId)! });
  }

  toast(text: string, kind: Toast['kind'] = 'info') {
    const id = ++this.toastId;
    this.toasts = [...this.toasts, { id, text, kind }];
    setTimeout(() => { this.toasts = this.toasts.filter((t) => t.id !== id); }, kind === 'error' ? 6000 : 3500);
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

export const app = new AppStore();

export const ACCENTS: Record<string, { name: string; color: string; soft: string }> = {
  pomegranate: { name: 'Pomegranate', color: '#FF3D6E', soft: 'rgba(255,61,110,.16)' },
  turquoise: { name: 'Turquoise', color: '#2DE2C6', soft: 'rgba(45,226,198,.16)' },
  saffron: { name: 'Saffron', color: '#FFB547', soft: 'rgba(255,181,71,.16)' },
  violet: { name: 'Violet', color: '#8B5CF6', soft: 'rgba(139,92,246,.18)' },
};

export function applyAccent(name: string) {
  const a = ACCENTS[name] ?? ACCENTS.pomegranate;
  document.documentElement.style.setProperty('--accent', a.color);
  document.documentElement.style.setProperty('--accent-soft', a.soft);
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
  current = $derived(this.index >= 0 ? this.queue[this.index] : undefined);
  audio: HTMLAudioElement | null = null;
  private radioFetching = false;
  private lastStateSent = 0;

  attach(el: HTMLAudioElement) {
    this.audio = el;
    el.volume = this.volume;
    el.addEventListener('timeupdate', () => {
      this.position = el.currentTime;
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
    el.addEventListener('error', () => {
      if (!el.src) return;
      this.loading = false;
      const t = this.current;
      api.log('warn', `audio element error for ${t?.videoId}: ${el.error?.message ?? el.error?.code}`);
      app.toast(`Could not play "${t?.title ?? 'track'}"; skipping`, 'error');
      setTimeout(() => this.next(), 800);
    });
  }

  async playList(items: Item[], start = 0) {
    const playable = items.filter((i) => i.videoId);
    if (!playable.length) return;
    const startItem = items[start];
    let idx = startItem ? playable.indexOf(startItem) : 0;
    if (idx < 0) idx = 0;
    this.queue = playable;
    await this.playAt(idx);
  }

  /** Plays a single track and fills the queue with its radio. */
  async playRadio(item: Item) {
    this.queue = [item];
    await this.playAt(0);
    this.extendWithRadio(true);
  }

  addToQueue(items: Item[], next = false) {
    const playable = items.filter((i) => i.videoId);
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
    this.index = i;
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
      if (nxt && !isLocal(nxt)) setTimeout(() => api.prefetch($state.snapshot(nxt) as Item).catch(() => {}), 4000);
      if (i >= this.queue.length - 2) this.extendWithRadio(false);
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
      const have = new Set(this.queue.map((q) => q.videoId));
      const add = more.filter((m) => m.videoId && !have.has(m.videoId));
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
    if (this.shuffle && this.queue.length > 1) {
      let r = this.index;
      while (r === this.index) r = Math.floor(Math.random() * this.queue.length);
      this.playAt(r);
      return;
    }
    if (this.index + 1 < this.queue.length) this.playAt(this.index + 1);
    else if (this.repeat === 'all') this.playAt(0);
  }

  prev() {
    if (!this.audio) return;
    if (this.audio.currentTime > 3 || this.index <= 0) { this.audio.currentTime = 0; return; }
    this.playAt(this.index - 1);
  }

  private onEnded() {
    if (this.repeat === 'one' && this.audio) { this.audio.currentTime = 0; this.audio.play().catch(() => {}); return; }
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
    try {
      await api.likeTrack($state.snapshot(it) as Item, now);
      const mp3 = now && app.settings?.autoSaveLiked && !isLocal(it);
      app.toast(now ? (mp3 ? 'Liked - saving MP3 to Music\\Nava\\Liked' : 'Added to Liked songs') : 'Removed from Liked songs', 'success');
    } catch (e) {
      this.liked = { ...this.liked, [id]: !now };
      app.toast(errText(e), 'error');
    }
  }

  markCached(videoId: string) {
    this.queue = this.queue.map((q) => (q.videoId === videoId ? { ...q, cached: true } : q));
  }
}

export const player = new PlayerStore();
