# Export to Nava (Spicetify extension)

Adds **Export to Nava** to the right-click menu of any playlist and of Liked Songs in the Spotify desktop app.
It saves a `.nava.json` file; open it in Nava under **Settings > Library > Import a playlist**.

This file is only stored in the Nava repository. Nothing installs it automatically.

## Install by hand (once)

1. Install [Spicetify](https://spicetify.app) (skip if you already use it).
2. Copy `nava-export.js` into your Spicetify `Extensions` folder (`spicetify path userdata` shows where).
3. Run:
   ```
   spicetify config extensions nava-export.js
   spicetify apply
   ```
4. In Spotify, right-click a playlist > **Export to Nava**.

No Spotify login, API key or network call is used; the playlist is read inside the Spotify client.
To remove it: `spicetify config extensions nava-export.js-` then `spicetify apply`.

No Spicetify? In Nava you can also import an **Exportify CSV** or paste a **public playlist link**.
