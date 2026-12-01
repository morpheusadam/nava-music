# Nava: YouTube Music desktop client for Windows with proxy support

![License: MIT](https://img.shields.io/badge/license-MIT-blue)
![Platform: Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4)
![Rust](https://img.shields.io/badge/backend-Rust-orange)
![Tauri v2](https://img.shields.io/badge/shell-Tauri%20v2-24C8DB)
![Svelte 5](https://img.shields.io/badge/UI-Svelte%205-FF3E00)

Nava is a lightweight YouTube Music desktop client for Windows, written in Rust with Tauri v2 and a Svelte 5 interface. I built it because existing desktop clients fail often on restricted networks. Here, every request goes through a proxy profile you control, and audio is cached as you listen, so a replayed track costs no data.

## Features

- Proxy profiles (HTTP or SOCKS5) with auto-detect of common local ports, a Test button, and automatic failover to the next working profile.
- The WebView never talks to the internet. Data, audio and images come from the Rust backend through Tauri commands and a token-protected loopback server on `127.0.0.1`.
- YouTube Music browsing through the InnerTube API: home, search (songs, albums, artists, playlists, videos), albums, playlists, artists, radio and up next.
- Playback through native InnerTube clients first, with `yt-dlp` as fallback. Quality presets: data saver, normal, high.
- Cache-as-you-play: audio is streamed while it downloads (Range requests), indexed in SQLite, capped by an LRU limit (5 GB by default).
- Downloads as Opus (stream copy) or MP3 320 with tags and cover art.
- Synced lyrics from LRCLIB, queue panel, Now Playing screen, keyboard shortcuts.
- Windows media keys and flyout (SMTC), tray menu, single instance, close to tray.
- Local music folders can be scanned and added to the library.
- Web mode: music.youtube.com in a separate proxied window with ad blocking and auto-skip.

Sign-in UI and the liked-songs page are hidden in this version. The backend for them exists (OAuth device flow, browser cookie import).

## Requirements

- Windows 10 or 11 with WebView2 (already present on current Windows 11).
- `yt-dlp` and `ffmpeg` on `PATH`. They are used for the playback fallback and for downloads.
- To build: Rust (MSVC toolchain), Visual Studio Build Tools, Node.js and npm.

## Installation

Build from source:

```
npm install
npx tauri build
```

The NSIS installer is written to `src-tauri/target/release/bundle/nsis/`. For development use `npx tauri dev`.

## Usage

1. Open Settings > Network, add a proxy profile (or use Auto-detect for local ports) and press Test.
2. Search for a song, album or artist and press play. The track is cached while it plays.
3. Use the download button on a track, or Download all on an album or playlist.

Shortcuts: Space play/pause, Ctrl+F search, Left/Right seek 5 s, Shift+Left/Right previous/next, Up/Down volume, L like, Q queue.

## Configuration

- Settings file: `%APPDATA%\Nava\settings.json`
- Cache, database and logs: `%LOCALAPPDATA%\Nava\`
- Downloads: `%USERPROFILE%\Music\Nava`
- Secrets are kept only in Windows Credential Manager or in DPAPI-encrypted files, and are never logged.
- Nava never changes the Windows system proxy.

## How it works

The Svelte UI calls Rust commands. The backend resolves streams with InnerTube clients (or `yt-dlp`), pulls them through the active proxy, writes them to the disk cache and serves them to the player over the local token-protected HTTP server. Network health is checked per profile, and the active profile switches if it stops working.

## FAQ / Troubleshooting

**Playback fails or loops on loading.** Press Test in Settings > Network. Some exit IPs are flagged or geo-blocked by YouTube. Try another profile.

**Downloads do nothing.** Check that `yt-dlp` and `ffmpeg` run from a terminal. Both must be on `PATH`.

**Seeking to a part that is not downloaded yet hangs.** Seek waits until the cache download reaches that point. This is a known limit.

**The cache grows too large.** Lower the cache cap in Settings.

## Contributing

Issues and pull requests are welcome. Run `npm run check` for type checks and `cargo test` inside `src-tauri/` before sending a change.

## License

MIT, see [LICENSE](LICENSE).

## Credits

[Tauri](https://tauri.app), [Svelte](https://svelte.dev), [yt-dlp](https://github.com/yt-dlp/yt-dlp), [FFmpeg](https://ffmpeg.org), [LRCLIB](https://lrclib.net) for lyrics, [Lucide](https://lucide.dev) icons.

Nava is not affiliated with YouTube or Google.

## فارسی

Nava یک کلاینت دسکتاپ YouTube Music برای ویندوز است که همه‌ی ترافیکش از پروکسی انتخابی شما رد می‌شود و آهنگ‌ها هنگام پخش کش می‌شوند. راهنمای کوتاه فارسی: [docs/GUIDE-fa.md](docs/GUIDE-fa.md).
