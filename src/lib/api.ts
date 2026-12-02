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
export interface Section { title: string; layout: 'list' | 'carousel' | 'grid'; items: Item[] }
export interface Collection {
  id: string; kind: string; title: string; subtitle: string; secondSubtitle: string;
  description: string; thumbnail?: string | null; playlistId?: string | null; tracks: Item[];
}
export interface Chip { title: string; params?: string | null; selected: boolean }
export interface HomeFeed { sections: Section[]; chips: Chip[]; account?: string | null; continuation?: string | null }
export interface HomePage { sections: Section[]; continuation?: string | null }
export interface ArtistPage { id: string; name: string; description: string; thumbnail?: string | null; sections: Section[] }
export interface Country { code: string; name: string }
export interface ChartRef { id: string; title: string; kind: string; tab: string; thumbnail?: string | null }
export interface ChartEntry { rank: number; movement: '' | 'up' | 'down' | 'same' | 'new'; item: Item }
export interface ChartsPage { country: string; countryName: string; countries: Country[]; charts: ChartRef[]; genres: ChartRef[]; artists: ChartEntry[]; fetchedAt: number; cached: boolean; stale: boolean }
export interface ChartList { id: string; title: string; thumbnail?: string | null; entries: ChartEntry[]; fetchedAt: number; cached: boolean; stale: boolean }
export interface Station { uuid: string; name: string; url: string; homepage: string; favicon: string; tags: string; country: string; countrycode: string; language: string; votes: number; clickcount: number; codec: string; bitrate: number; hls: boolean }
export interface Mood { title: string; color?: string | null; params: string }
export interface MoodGroup { title: string; moods: Mood[] }
export interface ProxyProfile { id: string; name: string; kind: 'http' | 'socks5' | 'direct'; host: string; port: number }
export interface Settings {
  version: number; proxies: ProxyProfile[]; activeProxy: string; autoFailover: boolean;
  quality: 'saver' | 'normal' | 'high'; cacheLimitMb: number; downloadDir: string;
  downloadFormat: 'opus' | 'mp3'; closeToTray: boolean; accent: string; language: string;
  oauthClientId: string; volume: number; autoSaveLiked: boolean; translateLyrics: boolean; lyricsUseDualyrics: boolean; localFolders: string[];
  signinBrowser: string; cleanup: CleanupRules; visualizer: VisualizerSettings; pet: PetSettings; performance: PerformanceSettings; mix: MixSources; showSponsors: boolean; servers: ServerCfg[]; sound: SoundSettings;
  ai: AiSettings; backup: BackupSettings;
}
export interface AiSettings { provider: string; model: string; mcp: boolean }
export interface BackupSettings { parts: string[]; dir: string }
export interface ChatMsg { role: 'user' | 'assistant'; text: string }
export interface ChatOut { text: string; tracks: Item[]; actions: string[]; provider: string; model: string }
export interface AiInfo { providers: { id: string; name: string; available: boolean }[]; models: string[]; hasKeys: boolean; mcpUrl: string; mcpCommand: string }
export interface BackupResult { path: string; bytes: number; parts: string[]; counts: Record<string, number> }
export interface BackupInfo { path: string; name: string; bytes: number; created: number; version: number; parts: string[]; counts: Record<string, number> }
export interface SrcTrack { title: string; artists: string[]; album: string; durationMs?: number | null; isrc?: string | null }
export interface SrcList { name: string; tracks: SrcTrack[] }
export interface ImportCand { item: Item; confidence: number }
export interface ImportMatch { index: number; candidates: ImportCand[]; error?: string | null }
/** One FX entry: `on` plus numeric params (see FX_DEFS in src/lib/audiofx.ts). */
export type FxParams = { on: boolean; [param: string]: number | boolean };
export type FxMap = Record<string, FxParams>;
export interface SoundPreset { name: string; fx: FxMap }
export interface SoundSettings {
  extra: boolean; boost: number; normalize: boolean; bass: number; clarity: number; eq: number[]; eqPreset: string;
  width: number; night: boolean; fxOn: boolean; fx: FxMap; fxPreset: string; presets: SoundPreset[]; perTrack: boolean;
}
export interface ServerCfg { id: string; name: string; url: string; username: string; transcode: '' | 'opus' | 'mp3'; bitrate: number; scrobble: boolean }
export interface ServerInfo extends ServerCfg { hasPassword: boolean }
export interface ServerSearch { artists: Item[]; albums: Item[]; songs: Item[] }
export interface ServerPage { collection: Collection; albums: Item[] }
export interface Translated { lines: string[]; provider: 'gemini' | 'free' | 'same' }
export interface GeminiStatus { ownKeys: string[]; dualyricsKeys: number; useDualyrics: boolean }
export interface AuthStatus { signedIn: boolean; method: 'oauth' | 'cookies' | 'none'; hasClient: boolean }
export interface Bootstrap { base: string; token: string; settings: Settings; auth: AuthStatus; hasClientSecret: boolean; version: string }
export interface ProxyTest { id: string; ok: boolean; latencyMs: number; geoOk: boolean; streamOk: boolean; error?: string | null }
export interface CacheStats { tracks: number; bytes: number; limitBytes: number; networkBytes: number; savedBytes: number }
export interface LyricLine { t: number; text: string }
export interface Lyrics { synced?: string | null; plain?: string | null; lines?: LyricLine[]; source?: string }
export interface PlaylistInfo { id: string; name: string; count: number; ytId?: string | null; thumbnail?: string | null; smart?: string | null; covers?: string[] }
export type VizStyle = string;
export interface PetSettings { enabled: boolean; kind: string; size: number; chaseMouse: boolean; moodReactive: boolean; debug: boolean; smart?: boolean }
export interface PerformanceSettings { lowResource: boolean; vizFps: number }
export interface MixSources { downloads: boolean; liked: boolean; favorites: boolean; history: boolean; server: boolean }
export interface VisualizerSettings {
  enabled: boolean; style: VizStyle; sensitivity: number; autoGain: boolean; fullLyrics: boolean;
  /** Strip height: px (> 1) or a fraction of the content area (<= 1). */
  height: number; sizes: Record<string, number>; favorites: string[]; randomPerSong: boolean;
}
export interface CleanupRules { enabled: boolean; unplayedDays: number; minUnfinished: number; maxCompletionPct: number; graceDays: number }
export interface HistoryEntry { item: Item; last: number; count: number }
export interface RemovedEntry { id: number; item: Item; source: string; reason: string; at: number }
export interface BrowserInfo { id: string; name: string; exe: string; ytdlp?: string | null }
export interface BrowserChoice { browsers: BrowserInfo[]; selected?: string | null; profile?: string | null }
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
  homeFeed: (params?: string | null) => invoke<HomeFeed>('home_feed', { params: params ?? null }),
  homeMore: (token: string) => invoke<HomePage>('home_more', { token }),
  unavailableIds: () => invoke<string[]>('unavailable_ids'),
  clearUnavailable: (id: string) => invoke<void>('clear_unavailable', { id }),
  explore: () => invoke<Section[]>('explore'),
  browseFeed: (id: 'FEmusic_charts' | 'FEmusic_moods_and_genres' | 'FEmusic_new_releases') => invoke<Section[]>('browse_feed', { id }),
  album: (id: string) => invoke<Collection>('album', { id }),
  playlist: (id: string) => invoke<Collection>('playlist', { id }),
  artist: (id: string) => invoke<ArtistPage>('artist', { id }),
  upNext: (videoId: string, playlistId?: string | null) => invoke<Item[]>('up_next', { videoId, playlistId: playlistId ?? null }),
  lyrics: (videoId: string | null, title: string, artist: string, album: string, duration?: number | null) =>
    invoke<Lyrics>('lyrics', { videoId, title, artist, album, duration: duration ?? null }),
  lyricsTranslate: (videoId: string | null, lines: string[], title = '', artist = '', force = false, target = 'fa') =>
    invoke<Translated>('lyrics_translate', { videoId, lines, target, title, artist, force }),
  geminiStatus: () => invoke<GeminiStatus>('gemini_status'),
  geminiKeysSet: (keys: string) => invoke<GeminiStatus>('gemini_keys_set', { keys }),
  geminiKeysClear: () => invoke<GeminiStatus>('gemini_keys_clear'),
  aiChat: (messages: ChatMsg[]) => invoke<ChatOut>('ai_chat', { messages }),
  aiNow: (item: Item | null, playing: boolean, queueLen: number) => invoke<void>('ai_now', { item, playing, queueLen }),
  aiInfo: () => invoke<AiInfo>('ai_info'),
  backupExport: (parts: string[], path: string | null) => invoke<BackupResult>('backup_export', { parts, path }),
  backupImport: (path: string, parts: string[], mode: 'merge' | 'replace') => invoke<BackupResult>('backup_import', { path, parts, mode }),
  backupInspect: (path: string) => invoke<BackupInfo>('backup_inspect', { path }),
  backupList: () => invoke<BackupInfo[]>('backup_list'),
  backupPick: (save: boolean) => invoke<string | null>('backup_pick', { save }),
  geminiTest: () => invoke<{ key: string; ok: boolean; message: string }[]>('gemini_test'),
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
  preresolve: (item: Item) => invoke<void>('preresolve', { item }),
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
  signinBrowsers: () => invoke<BrowserChoice>('signin_browsers'),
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
  openUrl: (url: string) => invoke<void>('open_url', { url }),
  sponsorsConfig: () => invoke<import('./sponsors.svelte').SponsorConfig>('sponsors_config'),
  importParse: (kind: 'json' | 'csv', text: string, name?: string) => invoke<SrcList>('import_parse', { kind, text, name: name ?? null }),
  importSpotifyUrl: (url: string) => invoke<SrcList>('import_spotify_url', { url }),
  importMatch: (tracks: SrcTrack[]) => invoke<ImportMatch[]>('import_match', { tracks }),
  importCancel: () => invoke<void>('import_cancel'),
  mediaUpdate: (title: string, artist: string, album: string, thumbnail: string | null, duration: number | null) =>
    invoke<void>('media_update', { title, artist, album, thumbnail, duration }),
  mediaState: (playing: boolean, position: number) => invoke<void>('media_state', { playing, position }),
  historyRecord: (item: Item, started: number, playedMs: number, completed: boolean) => invoke<void>('history_record', { item, started, playedMs, completed }),
  lastListened: () => invoke<HistoryEntry[]>('last_listened'),
  favorites: () => invoke<Collection>('favorites_list'),
  mixBuild: (phase: 'fast' | 'more', seen: string[]) => invoke<Item[]>('mix_build', { phase, seen }),
  favoriteIds: () => invoke<string[]>('favorite_ids'),
  favoriteSet: (item: Item, on: boolean) => invoke<void>('favorite_set', { item, on }),
  favoriteGenres: () => invoke<Record<string, string>>('favorite_genres'),
  genreSet: (videoId: string, genre: string) => invoke<void>('genre_set', { videoId, genre }),
  blockedIds: () => invoke<string[]>('blocked_ids'),
  blockedList: () => invoke<Item[]>('blocked_list'),
  blockSet: (item: Item, on: boolean) => invoke<void>('block_set', { item, on }),
  chartPick: (id: string, force?: boolean) => invoke<ChartList>('chart_pick', { id, force: force ?? false }),
  keepIds: () => invoke<string[]>('keep_ids'),
  keepSet: (item: Item, on: boolean) => invoke<void>('keep_set', { item, on }),
  downloadedTracks: () => invoke<Item[]>('downloaded_tracks'),
  revealTrack: (item: Item) => invoke<void>('reveal_track', { item }),
  cleanupRun: () => invoke<number>('cleanup_run'),
  cleanupRemoved: () => invoke<RemovedEntry[]>('cleanup_removed'),
  cleanupRestore: (id: number) => invoke<void>('cleanup_restore', { id }),
  serverList: () => invoke<ServerInfo[]>('server_list'),
  serverTest: (cfg: ServerCfg, password: string) => invoke<string>('server_test', { cfg, password }),
  serverSave: (cfg: ServerCfg, password: string) => invoke<ServerInfo[]>('server_save', { cfg, password }),
  serverRemove: (id: string) => invoke<ServerInfo[]>('server_remove', { id }),
  serverArtists: (id: string) => invoke<Item[]>('server_artists', { id }),
  serverAlbums: (id: string, kind = 'newest', offset = 0) => invoke<Item[]>('server_albums', { id, kind, offset }),
  serverPlaylists: (id: string) => invoke<Item[]>('server_playlists', { id }),
  serverSearch: (id: string, query: string) => invoke<ServerSearch>('server_search', { id, query }),
  serverOpen: (browseId: string) => invoke<ServerPage>('server_open', { browseId }),
  serverScrobble: (videoId: string, submission: boolean) => invoke<void>('server_scrobble', { videoId, submission }),
  chartsPage: (country?: string | null, force?: boolean) => invoke<ChartsPage>('charts_page', { country: country ?? null, force: force ?? false }),
  chartList: (id: string, force?: boolean) => invoke<ChartList>('chart_list', { id, force: force ?? false }),
  radioArtist: (browseId: string) => invoke<Item[]>('radio_artist', { browseId }),
  radioMoods: () => invoke<MoodGroup[]>('radio_moods'),
  radioMood: (params: string) => invoke<Section[]>('radio_mood', { params }),
  radioSearch: (query?: string | null, country?: string | null, language?: string | null, tag?: string | null) => invoke<Station[]>('radio_search', { query: query ?? null, country: country ?? null, language: language ?? null, tag: tag ?? null }),
  radioFeatured: (kind: string, force?: boolean) => invoke<Station[]>('radio_featured', { kind, force: force ?? false }),
  radioFavorites: () => invoke<Station[]>('radio_favorites'),
  radioFavoriteSet: (station: Station, on: boolean) => invoke<Station[]>('radio_favorite_set', { station, on }),
  radioFavoriteId: (uuid: string, on: boolean) => invoke<Station[]>('radio_favorite_id', { uuid, on }),
  radioNow: (uuid: string) => invoke<string | null>('radio_now', { uuid }),
  log: (level: string, message: string) => invoke<void>('log_frontend', { level, message }).catch(() => {}),
};

let base = '';
let token = '';
export function setLoopback(b: string, t: string) { base = b; token = t; }

/** Loopback URL for a remote image (the WebView never fetches the internet itself). */
export function img(url?: string | null): string {
  if (!url) return '';
  if (url.startsWith('local-art:')) return `${base}/localart/${url.slice(10)}?t=${token}`;
  if (url.startsWith('radio-art:')) return `${base}/radioart?u=${encodeURIComponent(url.slice(10))}&t=${token}`;
  if (url.startsWith('srv-art:')) { const [sid, ...c] = url.slice(8).split(':'); return `${base}/srvart/${sid}/${encodeURIComponent(c.join(':'))}?t=${token}`; }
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

/** Not a YouTube track: a local file or a personal-server (Navidrome) track. */
export function isLocal(it?: Item | null): boolean { const v = it?.videoId; return !!v && (v.startsWith('local:') || v.startsWith('srv:') || v.startsWith('radio:')); }
/** A live internet-radio station (videoId `radio:<uuid>`). */
export function isRadio(it?: Item | null): boolean { return !!it?.videoId?.startsWith('radio:'); }
/** Player item for a Radio Browser station. */
export function stationItem(s: Station): Item {
  const tags = s.tags.split(',').map((t) => t.trim()).filter(Boolean).slice(0, 2);
  return { kind: 'song', title: s.name, subtitle: [s.country, ...tags].filter(Boolean).join(' · ') || 'Live radio', videoId: `radio:${s.uuid}`, artists: [{ name: 'Live radio' }], thumbnail: s.favicon ? `radio-art:${s.favicon}` : null, cached: false };
}
export function isServer(it?: Item | null): boolean { return !!it?.videoId?.startsWith('srv:'); }
export function isLocalFile(it?: Item | null): boolean { return !!it?.videoId?.startsWith('local:'); }

export function errText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  try { return JSON.stringify(e); } catch { return 'Unknown error'; }
}

/** Favourites styles (ids match the backend genre.rs buckets), in display order. */
export const GENRES: { id: string; label: string }[] = [
  { id: 'rap', label: 'Rap & Hip-Hop' }, { id: 'pop', label: 'Pop' }, { id: 'rock', label: 'Rock' }, { id: 'metal', label: 'Metal' },
  { id: 'electronic', label: 'Electronic & Dance' }, { id: 'rnb', label: 'R&B & Soul' }, { id: 'classical', label: 'Classical' },
  { id: 'instrumental', label: 'Instrumental (no vocals)' }, { id: 'soundtrack', label: 'Soundtrack' }, { id: 'jazz', label: 'Jazz & Blues' },
  { id: 'chill', label: 'Chill & Lo-fi' }, { id: 'latin', label: 'Latin & Spanish' }, { id: 'folk', label: 'Folk & Country' },
  { id: 'persian', label: 'Persian' }, { id: 'kurdish', label: 'Kurdish' }, { id: 'other', label: 'Other' },
];
