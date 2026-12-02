<p align="center">
  <img src="https://capsule-render.vercel.app/api?type=waving&color=0:111418,100:2FD18B&height=140&section=header" alt="" width="100%">
</p>

<p align="center">
  <img src="src/assets/logo.png" width="96" alt="Nava logo">
</p>

<h1 align="center">Nava</h1>

<p align="center">
  <a href="https://github.com/morpheusadam/nava-music"><img src="https://readme-typing-svg.demolab.com?font=Inter&weight=600&size=22&duration=3000&pause=900&color=2FD18B&center=true&vCenter=true&width=560&lines=Ad-free+YouTube+Music+for+Windows;Bilingual+lyrics+%C2%B7+31+visualizers+%C2%B7+Audio+FX;Pets+that+feel+the+music" alt="Ad-free YouTube Music for Windows. Bilingual lyrics, 31 visualizers, audio FX. Pets that feel the music."></a>
</p>

<p align="center">
  A fast, ad-free YouTube Music desktop player for Windows, built with Rust, Tauri v2 and Svelte 5.<br>
  Bilingual lyrics, 31 visualizers, live audio effects, music-reactive pets, Navidrome support and smart proxy lanes.
</p>

<p align="center">
  <a href="https://github.com/morpheusadam/nava-music/releases/latest"><img alt="Download" src="https://img.shields.io/github/v/release/morpheusadam/nava-music?label=download&color=2fd18b"></a>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-1f2937">
  <img alt="License" src="https://img.shields.io/github/license/morpheusadam/nava-music?color=1f2937">
  <img alt="Built with" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%20v2-orange">
</p>

<p align="center">
  <img src="docs/screenshots/demo-discover.gif" alt="Nava in action: scrolling the Discover feed and starting a mix" width="860">
</p>

## What is Nava?

**Nava** is a free, open-source desktop client for YouTube Music on Windows 10 and 11. It plays YouTube Music natively, without ads, through a small Rust backend, and it routes every request through local proxy lanes with automatic failover. The name means "melody" in Persian. Nava is written in Rust (Tauri v2) with a Svelte 5 interface. The installer is about 7 MB, and the app uses under 1% CPU while it plays.

Nava is made by [Morpheus Adam](https://github.com/morpheusadam) ([bineret.com](https://bineret.com)). It is a personal project, not affiliated with Google or YouTube.

## Download

1. Download `Nava_0.2.0_x64-setup.exe` from the [latest release](https://github.com/morpheusadam/nava-music/releases/latest).
2. Run it. It installs for the current user only and does not ask for admin rights.
3. Install [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) and [`ffmpeg`](https://ffmpeg.org) and make sure both are on your `PATH`. Nava uses them to resolve streams and to save MP3 files.

Windows SmartScreen may warn you the first time, because the installer is not code-signed. Choose **More info → Run anyway**.

## Features

| Area | What you get |
|---|---|
| **Discover** | The YouTube Music home feed, in YouTube's own order, with mood chips and infinite scroll. Personalized when you are signed in. |
| **Top Charts** | Top songs, top videos, trending and top artists for Global and every country YouTube offers, with rank movement arrows. A **Best of** tab adds curated lists (Persian, Kurdish, Spanish, Classical, golden-era hits and more). |
| **AI assistant** | Ask in plain language, in English or Persian: "play something calm for studying", "make a playlist of happy Persian songs". It searches, plays, queues, builds playlists, reads your favourites, history and charts, and likes or dislikes songs. Uses Google Gemini with your own free key; built so other AI providers can be added later. |
| **MCP server** | Let other AI apps (Claude Desktop, Claude Code, Cursor) control Nava through the Model Context Protocol: `nava.exe --mcp`, or the token-protected loopback endpoint. See [docs/MCP.md](docs/MCP.md). |
| **Phone mode** | One click on the phone icon next to the logo turns the window into a small, phone-style player with artwork, controls, an Up next sheet and always-on-top. |
| **Backup** | Export and import one `.zip` backup. Choose the parts (settings, favourites, playlists, history, liked, disliked, radio stations, downloaded files) or everything; restore by merging or replacing. No keys or passwords are included. |
| **Radio** | Endless song and artist radio, mood and genre stations, plus thousands of live internet radio stations from [Radio Browser](https://www.radio-browser.info), including Persian stations. |
| **MIX** | One endless shuffle of your downloads, likes, favourites, recent plays and your Navidrome server. No artist plays twice in a row. |
| **Lyrics** | Synced lyrics from LRCLIB, with an optional second line translated by Gemini (bring your own free key). |
| **Visualizers** | 31 visualizer styles in a resizable strip or full screen. |
| **Pets** | Nine original pixel pets (Shiba, Kitsune, Tanuki, Red panda, Bunny, Penguin, Hamster, Mochi slime and Chibi dragon) plus the Neko cat in four colours. They walk along the player bar, chase your mouse and react to the mood of the music: sad, happy, energetic, calm, romantic or intense. In Smart mode the pet comes and goes by itself. |
| **Extra Sound** | Volume boost up to 300% with a limiter so loud tracks don't distort. Also loudness normalization, bass and clarity boost, a 10-band EQ with presets and a night mode. |
| **Audio FX** | Live effects while the song plays: reverb, 8D audio, headphone surround, echo, slowed + reverb, nightcore, karaoke, lo-fi, chorus, flanger and more. Press `E`. |
| **Navidrome** | Stream your own music server (Subsonic API) next to YouTube Music, with scrobbling. |
| **Library** | Liked songs, favourites grouped by style, playlists (with a quick **+ Add to playlist** button on the player), smart playlists, local files, and a smart cleanup that removes favourites you have not played in 20 days. **Dislike** hides a song everywhere. |
| **Downloads** | Save tracks as Opus or MP3 320 with tags and cover art. |
| **Spotify import** | Bring your Spotify playlists over with a small export script. |
| **Speed** | A warm `yt-dlp` worker, lane racing and pre-resolving. New tracks usually start in 3 to 5 seconds, and cached ones start instantly. |
| **Cache** | Cache-as-you-play. A song you play again uses no data. |
| **Privacy** | No tracking. Keys and cookies stay in Windows Credential Manager. |
| **Desktop** | Media keys and the Windows media flyout (one clean media session, so docks and widgets such as Seelen UI show Nava correctly), tray menu, single instance, low resource mode. |

## What's new in 0.2.3

AI music assistant, MCP server, backup and restore, phone mode, the **+ Add to playlist** button, curated **Best of** charts, favourites grouped by style, Dislike, and the pet Smart mode. The installer on the Releases page is still 0.2.0; to try 0.2.3 now, [build from source](#build-from-source).

## Feature highlights

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/demo-visualizer.gif" alt="Full-screen visualizer switching styles"><br><b>Full-screen visualizers.</b> Switch between 31 styles while the lyric line plays on top.</td>
    <td width="50%"><img src="docs/screenshots/demo-fx.gif" alt="Audio FX panel applying presets"><br><b>Live audio FX.</b> Open the panel with <code>E</code> and try 8D, slowed + reverb, lo-fi and more without stopping the song.</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/demo-pet.gif" alt="Red panda pet chasing the mouse on the player bar"><br><b>Pets.</b> A pixel pet lives on the player bar, follows your mouse and changes mood with the music.</td>
    <td width="50%"><img src="docs/screenshots/demo-discover.gif" alt="Discover feed with mood chips"><br><b>Discover.</b> The YouTube Music home feed with mood chips. Pick a mix and it starts playing.</td>
  </tr>
</table>

## Screenshots

| | |
|---|---|
| ![Discover feed](docs/screenshots/discover.png) **Discover**: YouTube Music home feed | ![Now playing with bilingual lyrics](docs/screenshots/lyrics.png) **Lyrics**: synced, with a translated line |
| ![Full screen visualizer](docs/screenshots/visualizer.png) **Full-screen visualizer** | ![Visualizer picker](docs/screenshots/viz-picker.png) **31 visualizer styles** |
| ![Top charts](docs/screenshots/charts.png) **Top Charts** by country | ![Radio](docs/screenshots/radio.png) **Radio**: YouTube stations and live radio |
| ![MIX](docs/screenshots/mix.png) **MIX** of all your music | ![Audio FX panel](docs/screenshots/fx.png) **Audio FX** and Extra Sound |
| ![Pets](docs/screenshots/pets.png) **Pets** that follow the music's mood | ![Navidrome server](docs/screenshots/server.png) **Navidrome** server source |
| ![Playlist](docs/screenshots/playlist.png) **Playlists** | ![Settings](docs/screenshots/settings.png) **Settings** |
| ![Network lanes](docs/screenshots/network.png) **Proxy lanes** with failover | ![About](docs/screenshots/about.png) **About** and support |

## How does Nava play music without ads?

Nava doesn't run YouTube in a hidden browser. The Rust backend resolves the audio stream with a warm `yt-dlp` worker, then serves it to the player through a token-protected loopback server on `127.0.0.1`, caching it on disk as it plays. Only the audio stream is fetched, so there are no video ads or ad breaks. The app window never talks to the internet directly: data, audio and images all go through the backend.

## How do the proxy lanes work?

Nava sends every request through local proxies (HTTP or SOCKS5), such as the inbound ports of v2rayN or Xray. **Auto-detect** finds `127.0.0.1:10808`, `10820` and `10821`. For each new track Nava races the lanes and plays from whichever answers first; if a lane is blocked for a track, the next one takes over at once. Nava never changes the Windows system proxy.

## Does Nava work with Navidrome?

Yes. Nava supports [Navidrome](https://www.navidrome.org) and other Subsonic-compatible servers. Add your server in **Settings → Servers**. Your username and password are kept in Windows Credential Manager. Server tracks appear under **Server** in the sidebar, stream with seeking, show up in MIX and are scrobbled back to the server.

## Nava compared with YouTube Music in a browser

| | Nava | YouTube Music (browser, free) |
|---|---|---|
| Ads | None | Audio and video ads |
| Background play | Yes, from the tray | Only while the tab is open |
| Proxy lanes with failover | Built in | Not available |
| Offline cache of played songs | Yes | No |
| MP3 / Opus downloads | Yes | No (Premium offers in-app offline only) |
| Bilingual lyrics | Yes | Single-language lyrics |
| Visualizers, pets, audio FX | Yes | No |
| Navidrome / own server | Yes | No |
| Platforms | Windows | Any browser |

If you need macOS, Linux or mobile today, [Spotube](https://github.com/KRTirtho/spotube) is a good cross-platform open-source player.

## FAQ

**Is Nava free?**
Yes. Nava is free and open source under the MIT license, with no ads and no tracking.

**Do I need a YouTube Premium or Google account?**
No. Nava plays without signing in. If you sign in, Discover and Radio are personalized to your account.

**Which Windows versions are supported?**
Windows 10 and Windows 11 (64-bit), with the WebView2 runtime that ships with Windows 11.

**How much RAM and CPU does Nava use?**
In our tests, CPU use was 0.08% when idle and about 0.2% while playing, 0.65% with a visualizer at 30 fps. **Low resource mode** in Settings turns off animations and pre-loading for slower PCs.

**Where does Nava keep my data?**
Settings live in `%APPDATA%\Nava\settings.json`. Cache, database and logs live in `%LOCALAPPDATA%\Nava\`. Secrets live only in Windows Credential Manager or DPAPI-encrypted files.

**Why does a track sometimes take longer to start?**
Some tracks are blocked on some proxy exits. Nava then switches to the next lane automatically, which can add a few seconds the first time. After that the track is cached.

**Is there a Persian guide?**
Yes, see [docs/GUIDE-fa.md](docs/GUIDE-fa.md).

## Keyboard shortcuts

| Key | Action |
|---|---|
| `Space` | Play / pause |
| `Ctrl+F` | Search |
| `←` / `→` | Seek 5 s |
| `Shift+←` / `Shift+→` | Previous / next track |
| `↑` / `↓` | Volume |
| `Ctrl+↑` / `Ctrl+↓` | Extra Sound boost |
| `L` | Lyrics |
| `Shift+L` | Like |
| `Q` | Queue |
| `E` | Audio FX panel |
| `F5` | Refresh Discover |

## Build from source

Requirements: Rust (MSVC toolchain), Node.js 20+, the WebView2 runtime, and `yt-dlp` plus `ffmpeg` on `PATH`.

```bash
git clone https://github.com/morpheusadam/nava-music.git
cd nava-music
npm install
npx tauri build
```

The installer is written to `src-tauri/target/release/bundle/nsis/`. Use `npx tauri dev` for a development run, `cargo test` in `src-tauri` for the Rust tests.

## Support Nava

Nava is free and has no ads. If you like it and want to chip in, get in touch on Telegram for now: [t.me/Bineretweb](https://t.me/Bineretweb). In the app, the heart in the sidebar opens **Settings → About → Support Nava**.

## Credits and licenses

- Nava is released under the [MIT License](LICENSE).
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense) and [FFmpeg](https://ffmpeg.org) are used as external tools.
- Synced lyrics come from [LRCLIB](https://lrclib.net). The translation chain is ported from Dualyrics (MIT).
- Live radio data comes from [Radio Browser](https://www.radio-browser.info) (public data).
- The Neko pet sprite comes from [oneko.js](https://github.com/adryd325/oneko.js) (MIT). The other nine pets are original pixel art, released as CC0. See [third_party/pets/CREDITS.md](third_party/pets/CREDITS.md).
- [Feishin](https://github.com/jeffvli/feishin) was used as a reference for the Subsonic flow only; no code was copied.

YouTube and YouTube Music are trademarks of Google LLC. Nava is not affiliated with or endorsed by Google.

## Contact

Made by Morpheus Adam · [GitHub](https://github.com/morpheusadam) · [bineret.com](https://bineret.com) · [Telegram](https://t.me/Bineretweb)

<p align="center">
  <img src="https://capsule-render.vercel.app/api?type=waving&color=0:2FD18B,100:111418&height=100&section=footer" alt="" width="100%">
</p>
