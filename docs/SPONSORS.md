# Sponsor slots

Nava can show small, clearly labelled **Sponsored** cards. Today it shows **nothing**: the shipped `sponsors.json` has `enabled: false` and no slots.

## Turning sponsors on (no rebuild)
Edit `sponsors.json` in the GitHub repo (`morpheusadam/nava-music`, branch `main`) and commit. Installed apps fetch
`https://raw.githubusercontent.com/morpheusadam/nava-music/main/sponsors.json` at startup and every 12 h (5 s timeout,
cached on disk, silent on failure). The URL lives in one constant: `CONFIG_URL` in `src-tauri/src/sponsors.rs`.
Set `"enabled": true` and add slots. Set it back to `false` to switch everything off.

## Fields
Top level: `version` (number), `enabled` (bool), `support_url` (https link; shows a "Support Nava" heart in the sidebar and Settings > About, empty = hidden), `slots` (list), `donate` (list, see below).

Slot:
| field | meaning |
|---|---|
| `id` | unique, stable (used for caps and hiding) |
| `placement` | `sidebar` (small card above the sidebar footer), `feed` (one card in a Discover shelf), `empty` (soft card in empty queue / empty search), `pet` (pet sign) |
| `title`, `subtitle` | text |
| `image` | https image URL, optional; loaded lazily only when the slot is shown |
| `url` | https link; opened in the default browser with `ref=nava` added |
| `accent` | optional `#rrggbb` border/tint |
| `start`, `end` | optional `YYYY-MM-DD`, inclusive |
| `weight` | relative chance when several slots share a placement (default 1) |
| `countries` | optional list like `["GB","DE"]`; empty = everywhere (matched against the system locale region) |
| `max_per_day` | optional cap of shown impressions per day on this PC; 0 = unlimited |

Entries with a non-https `url` are dropped.

## Donate entries (Settings > About > Support Nava)
`donate` works even when `enabled` is `false`. Each entry is either a button or a crypto address:
```json
"donate": [
  { "label": "Ko-fi", "url": "https://ko-fi.com/yourname", "icon": "coffee" },
  { "label": "USDT (TRC20)", "address": "T..." }
]
```
- `url` must be https (opened in the default browser); `icon` is one of `heart`, `coffee`, `gift`, `wallet`, `link` (default `heart`).
- `address` (letters/digits only, max 128) is shown with a copy button and a QR code drawn locally in the app.
- With no entries the card shows "Contact on Telegram to support" (https://t.me/Bineretweb), so it is never empty.

## Rules and caps
- Each card says "Sponsored" and has an x that hides that slot for 7 days.
- Users can turn all sponsor cards off in Settings > About (`showSponsors`).
- No popups, audio, video, tracking SDKs; never in full-screen visuals or lyrics.
- No user data is sent anywhere. Impressions and hides are counted only in the app's local storage.
- Empty or disabled config renders nothing (no placeholder, no layout shift).
