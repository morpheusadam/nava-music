# Nava MCP server

Nava exposes its music tools to other AI apps (Claude Desktop, Claude Code, Cursor and other MCP clients)
through the Model Context Protocol. The same tools power the in-app AI assistant.

Turn it on or off in **Settings > AI assistant > MCP** (on by default). Nava must be installed; it is started
automatically when an MCP client connects.

## Setup (stdio, recommended)

Claude Desktop (`%APPDATA%\Claude\claude_desktop_config.json`) or any client that takes an `mcpServers` block:

```json
{
  "mcpServers": {
    "nava": {
      "command": "C:\Users\<you>\AppData\Local\Nava\nava.exe",
      "args": ["--mcp"]
    }
  }
}
```

Claude Code:

```
claude mcp add nava -- "%LOCALAPPDATA%\Nava\nava.exe" --mcp
```

The exact path is shown (ready to copy) in Settings > AI assistant.

`nava.exe --mcp` is a small bridge: it reads `%LOCALAPPDATA%\Nava\mcp.json` (port, pid and the access token
protected with Windows DPAPI for the current user), starts Nava if it is not running, and forwards JSON-RPC
lines from stdin to the running app.

## HTTP endpoint

`POST http://127.0.0.1:<port>/mcp` with `Authorization: Bearer <token>` (Streamable HTTP, JSON responses,
batches allowed). Only loopback, a per-run random token, and an Origin check (browser pages cannot call it).
`GET` returns 405 (no server-sent stream). Protocol versions: 2025-06-18, 2025-03-26, 2024-11-05.

## Tools

| Tool | What it does |
|---|---|
| search_music | Search YouTube Music (songs, videos, albums, artists, playlists) |
| play_songs | Play songs now (search query or video ids), replacing the queue |
| add_to_queue | Add songs to the queue (end or next) |
| play_collection | Play an album or playlist |
| similar_songs | Songs similar to the current or a given song (radio) |
| player_control | play / pause / toggle / next / previous |
| now_playing | Current song and player state |
| get_favorites | The user's favourite songs |
| get_liked | Liked songs from the YouTube Music account |
| get_history | Recent listening history |
| get_charts | Country charts or curated "Best of" lists |
| list_playlists | The user's playlists |
| get_playlist | Songs of one playlist |
| create_playlist | Create a playlist from video ids |
| add_to_playlist | Add songs to a playlist |
| set_favorite | Favourite / unfavourite a song |
| set_dislike | Dislike (hide everywhere) / undo |
| get_lyrics | Lyrics of the current or a given song |

## Security

- The token never leaves the PC; `mcp.json` stores it DPAPI-encrypted (only this Windows user can read it).
- No API keys, cookies or passwords are exposed through MCP. Turning MCP off deletes `mcp.json` and the
  endpoint refuses requests.
- Tools can control playback and change playlists/favourites; they cannot delete files or change settings.
