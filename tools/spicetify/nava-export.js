// Nava export - Spicetify extension (manual install, see README.md).
// Adds "Export to Nava" to the right-click menu of a playlist and of Liked Songs.
// It reads the playlist through Spotify's own client API (no login, no key, nothing leaves your PC)
// and downloads a .json file you can open in Nava: Settings > Library > Import a playlist.
(function NavaExport() {
  if (!(Spicetify && Spicetify.ContextMenu && Spicetify.Platform)) {
    setTimeout(NavaExport, 300);
    return;
  }

  const isPlaylist = (uri) => /^spotify:(user:[^:]+:)?playlist:/.test(uri);
  const isLiked = (uri) => /^spotify:(user:[^:]+:)?collection(:tracks)?$/.test(uri);

  const toTrack = (t) => {
    const x = t.track || t; // some APIs wrap the track
    const artists = (x.artists || []).map((a) => a.name).filter(Boolean);
    const ms = (x.duration && (x.duration.milliseconds ?? x.duration)) || x.duration_ms || 0;
    const out = {
      title: x.name || x.title || '',
      artists,
      album: (x.album && x.album.name) || '',
      durationMs: Number(ms) || 0,
    };
    const isrc = x.isrc || (x.external_ids && x.external_ids.isrc);
    if (isrc) out.isrc = isrc;
    return out;
  };

  async function load(uri) {
    if (isLiked(uri)) {
      const r = await Spicetify.Platform.LibraryAPI.getTracks({ limit: 100000, offset: 0 });
      return { name: 'Liked Songs', items: r.items || [] };
    }
    const P = Spicetify.Platform.PlaylistAPI;
    const [meta, contents] = await Promise.all([
      P.getMetadata ? P.getMetadata(uri).catch(() => null) : null,
      P.getContents(uri, { limit: 100000 }),
    ]);
    return { name: (meta && meta.name) || 'Spotify playlist', items: contents.items || [] };
  }

  function download(name, data) {
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = name.replace(/[\/:*?"<>|]+/g, '_') + '.nava.json';
    document.body.appendChild(a);
    a.click();
    setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 1000);
  }

  async function exportUri(uris) {
    const uri = uris[0];
    try {
      Spicetify.showNotification('Nava: reading playlist...');
      const { name, items } = await load(uri);
      const tracks = items.map(toTrack).filter((t) => t.title);
      if (!tracks.length) {
        Spicetify.showNotification('Nava: no songs found', true);
        return;
      }
      download(name, { source: 'spotify', name, tracks });
      Spicetify.showNotification(`Nava: exported ${tracks.length} songs`);
    } catch (e) {
      console.error('[nava-export]', e);
      Spicetify.showNotification('Nava: export failed (see console)', true);
    }
  }

  new Spicetify.ContextMenu.Item(
    'Export to Nava',
    exportUri,
    (uris) => uris.length === 1 && (isPlaylist(uris[0]) || isLiked(uris[0])),
    'download'
  ).register();
})();
