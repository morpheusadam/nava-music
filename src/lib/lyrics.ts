// Shared lyric translation requests: Now playing and the full-screen visualizer ask for the same track at the
// same time; one backend call (Gemini -> Google Translate chain, cached per track) serves both.
import { api, errText, type Translated } from './api';

const inflight = new Map<string, Promise<Translated>>();

export function translateLyrics(videoId: string, lines: string[], title: string, artist: string, force = false): Promise<Translated> {
  const key = `${videoId}:${lines.length}`;
  if (!force && inflight.has(key)) return inflight.get(key)!;
  const p = api.lyricsTranslate(videoId || null, lines, title, artist, force).catch((e) => {
    inflight.delete(key);
    throw new Error(errText(e));
  });
  inflight.set(key, p);
  if (inflight.size > 40) inflight.delete(inflight.keys().next().value!);
  return p;
}

export const PROVIDER_LABEL: Record<string, string> = { gemini: 'Gemini', free: 'Google Translate', same: '' };
