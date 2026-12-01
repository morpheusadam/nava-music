import { invoke } from '@tauri-apps/api/core';

export interface Ref { name: string; id?: string | null }
export interface Item {
  kind: string;
  title: string;
  subtitle: string;
  videoId?: string | null;
  browseId?: string | null;
  playlistId?: string | null;
  artists: Ref[];
  album?: Ref | null;
  duration?: number | null;
  thumbnail?: string | null;
  cached: boolean;
}
export interface Section { title: string; layout: 'list' | 'carousel'; items: Item[] }
export interface Collection {
  id: string; kind: string; title: string; subtitle: string; secondSubtitle: string;
  description: string; thumbnail?: string | null; playlistId?: string | null; tracks: Item[];
}
export interface ArtistPage { id: string; name: string; description: string; thumbnail?: string | null; sections: Section[] }
export interface ProxyProfile { id: string; name: string; kind: 'http' | 'socks5' | 'direct'; host: string; port: number }
export interface Settings {
  version: number; proxies: ProxyProfile[]; activeProxy: string; autoFailover: boolean;
  quality: 'saver' | 'normal' | 'high'; cacheLimitMb: number; downloadDir: string;
  downloadFormat: 'opus' | 'mp3'; closeToTray: boolean; accent: string; language: string;
  oauthClientId: string; volume: number; autoSaveLiked: boolean; translateLyrics: boolean; localFolders: string[];
}
export interface AuthStatus { signedIn: boolean; method: 'oauth' | 'cookies' | 'none'; hasClient: boolean }
export interface Bootstrap { base: string; token: string; settings: Settings; auth: AuthStatus; hasClientSecret: boolean; version: string }
export interface ProxyTest { id: string; ok: boolean; latencyMs: number; geoOk: boolean; streamOk: boolean; error?: string | null }
export interface CacheStats { tracks: number; bytes: number; limitBytes: number; networkBytes: number; savedBytes: number }
export interface LyricLine { t: number; text: string }
export interface Lyrics { synced?: string | null; plain?: string | null; lines?: LyricLine[]; source?: string }
export interface PlaylistInfo { id: string; name: string; count: number; ytId?: string | null; thumbnail?: string | null }
export interface ScanResult { total: number; added: number; removed: number; folders: number }
export interface DeviceCode { userCode: string; verificationUrl: string; expiresIn: number }
export interface DownloadItem {
  id: string; videoId: string; title: string; artist: string; thumbnail?: string | null; format: string;
  status: 'queued' | 'downloading' | 'converting' | 'done' | 'error'; progress: number; path?: string | null; error?: string | null;
}

export const api = {
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  search: (query: string, filter?: string) => invoke<Section[]>('search', { query, filter: filter || null }),
  suggestions: (query: string) => invoke<string[]>('search_suggestions', { query }),
  home: () => invoke<Section[]>('home'),
  album: (id: string) => invoke<Collection>('album', { id }),
  playlist: (id: string) => invoke<Collection>('playlist', { id }),
  artist: (id: string) => invoke<ArtistPage>('artist', { id }),
  upNext: (videoId: string, playlistId?: string | null) => invoke<Item[]>('up_next', { videoId, playlistId: playlistId ?? null }),
  lyrics: (videoId: string | null, title: string, artist: string, album: string, duration?: number | null) =>
    invoke<Lyrics>('lyrics', { videoId, title, artist, album, duration: duration ?? null }),
  lyricsTranslate: (videoId: string | null, lines: string[], target = 'fa') => invoke<string[]>('lyrics_translate', { videoId, lines, target }),
  localScan: () => invoke<ScanResult>('local_scan'),
  localTracks: (query?: string) => invoke<Item[]>('local_tracks', { query: query || null }),
  localCount: () => invoke<number>('local_count'),
  playlists: () => invoke<PlaylistInfo[]>('playlists_list'),
  playlistCreate: (name: string, ytId?: string | null, items?: Item[]) => invoke<PlaylistInfo>('playlist_create', { name, ytId: ytId ?? null, items: items ?? null }),
  playlistRename: (id: string, name: string) => invoke<void>('playlist_rename', { id, name }),
  playlistDelete: (id: string) => invoke<void>('playlist_delete', { id }),
  playlistGet: (id: string) => invoke<Collection>('playlist_get', { id }),
  playlistAdd: (id: string, items: Item[]) => invoke<number>('playlist_add', { id, items }),
  playlistRemove: (id: string, index: number) => invoke<void>('playlist_remove', { id, index }),
  playlistMove: (id: string, from: number, to: number) => invoke<void>('playlist_move', { id, from, to }),
  prepareTrack: (item: Item) => invoke<string>('prepare_track', { item }),
  prefetch: (item: Item) => invoke<void>('prefetch', { item }),
  cacheStats: () => invoke<CacheStats>('cache_stats'),
  cachedTracks: () => invoke<Item[]>('cached_tracks'),
  cachedIds: (ids: string[]) => invoke<string[]>('cached_ids', { ids }),
  clearCache: () => invoke<CacheStats>('clear_cache'),
  saveSettings: (settings: Settings) => invoke<Settings>('save_settings', { settings }),
  proxyDetect: () => invoke<Settings>('proxy_detect'),
  proxyTest: (profile: ProxyProfile) => invoke<ProxyTest>('proxy_test', { profile }),
  authDeviceStart: (clientId: string, clientSecret: string) => invoke<DeviceCode>('auth_device_start', { clientId, clientSecret }),
  authCancel: () => invoke<void>('auth_cancel'),
  authStatus: () => invoke<AuthStatus>('auth_status'),
  signOut: () => invoke<void>('auth_sign_out'),
  openSignin: () => invoke<void>('open_signin_window'),
  signinBrowserStart: () => invoke<{ progId: string; name: string; ytdlp: string | null }>('signin_browser_start'),
  signinBrowserImport: () => invoke<string>('signin_browser_import'),
  accountName: () => invoke<string | null>('account_name'),
  captureSignin: () => invoke<void>('capture_signin'),
  openWebMode: () => invoke<void>('open_web_mode'),
  likedSongs: () => invoke<Collection>('liked_songs'),
  libraryPlaylists: () => invoke<Item[]>('library_playlists'),
  rate: (videoId: string, like: boolean) => invoke<void>('rate_track', { videoId, like }),
  likeTrack: (item: Item, like: boolean) => invoke<void>('like_track', { item, like }),
  likedIds: () => invoke<string[]>('liked_ids'),
  syncLikedMp3: () => invoke<number>('sync_liked_mp3'),
  download: (tracks: Item[], format?: string) => invoke<number>('download_tracks', { tracks, format: format ?? null }),
  downloads: () => invoke<DownloadItem[]>('downloads_list'),
  downloadsClear: () => invoke<DownloadItem[]>('downloads_clear'),
  openPath: (path?: string | null) => invoke<void>('open_path', { path: path ?? null }),
  mediaUpdate: (title: string, artist: string, album: string, thumbnail: string | null, duration: number | null) =>
    invoke<void>('media_update', { title, artist, album, thumbnail, duration }),
  mediaState: (playing: boolean, position: number) => invoke<void>('media_state', { playing, position }),
  log: (level: string, message: string) => invoke<void>('log_frontend', { level, message }).catch(() => {}),
};

let base = '';
let token = '';
export function setLoopback(b: string, t: string) { base = b; token = t; }

/** Loopback URL for a remote image (the WebView never fetches the internet itself). */
export function img(url?: string | null): string {
  if (!url) return '';
  if (url.startsWith('local-art:')) return `${base}/localart/${url.slice(10)}?t=${token}`;
  return `${base}/img?u=${encodeURIComponent(url)}&t=${token}`;
}

export function fmtTime(sec?: number | null): string {
  if (sec == null || !isFinite(sec) || sec < 0) return '0:00';
  const s = Math.floor(sec % 60), m = Math.floor(sec / 60) % 60, h = Math.floor(sec / 3600);
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}` : `${m}:${String(s).padStart(2, '0')}`;
}

export function fmtBytes(n: number): string {
  if (!n) return '0 MB';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0; let v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v >= 10 || i < 2 ? 0 : 1)} ${u[i]}`;
}

export function artistsText(it: Item): string {
  return it.artists?.map((a) => a.name).join(', ') || it.subtitle || '';
}

export function isLocal(it?: Item | null): boolean { return !!it?.videoId?.startsWith('local:'); }

export function errText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  try { return JSON.stringify(e); } catch { return 'Unknown error'; }
}
