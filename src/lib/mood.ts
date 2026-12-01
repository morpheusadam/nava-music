// Music mood for the pet: blends live audio features, title/artist keywords and (when loaded) lyrics.
// Everything is local and free. Pure scoring functions are exported for tests (scripts/mood.test.ts).

export type Mood = 'happy' | 'energetic' | 'calm' | 'sad' | 'romantic' | 'angry' | 'mysterious';
export const MOODS: Mood[] = ['happy', 'energetic', 'calm', 'sad', 'romantic', 'angry', 'mysterious'];
export const MOOD_EMOJI: Record<Mood | 'idle' | 'sleep', string> = {
  happy: '😊', energetic: '⚡', calm: '😌', sad: '😢', romantic: '💕', angry: '🔥', mysterious: '🌙', idle: '🙂', sleep: '💤',
};
export type Scores = Record<Mood, number>;
const zero = (): Scores => ({ happy: 0, energetic: 0, calm: 0, sad: 0, romantic: 0, angry: 0, mysterious: 0 });

// Title / artist / genre words (English + Persian, also Finglish). Substring match on lower-cased text.
const KEYWORDS: Record<Mood, string[]> = {
  sad: ['sad', 'cry', 'tears', 'alone', 'lonely', 'broken', 'goodbye', 'miss you', 'pain', 'hurt', 'sorrow', 'melanchol', 'غمگین', 'غم', 'دلتنگ', 'گریه', 'تنها', 'جدایی', 'خداحافظ', 'درد', 'اشک', 'حسرت', 'غمگینه', 'delam', 'ghamgin', 'deltang'],
  happy: ['happy', 'joy', 'smile', 'sunshine', 'good vibes', 'feel good', 'party', 'celebrat', 'dance', 'fun', 'شاد', 'شادی', 'خوشحال', 'جشن', 'عروسی', 'رقص', 'بندری', 'shad', 'arousi', 'bandari'],
  energetic: ['remix', 'club', 'edm', 'workout', 'gym', 'hype', 'bass boosted', 'phonk', 'drum and bass', 'dnb', 'techno', 'house', 'rap', 'hip hop', 'trap', 'رپ', 'ریمیکس', 'تند', 'باشگاه'],
  calm: ['lofi', 'lo-fi', 'chill', 'relax', 'sleep', 'ambient', 'acoustic', 'piano', 'meditation', 'study', 'calm', 'soft', 'آرام', 'آروم', 'بی کلام', 'بیکلام', 'سنتور', 'تار', 'نی', 'لالایی', 'ارامش', 'آرامش', 'instrumental'],
  romantic: ['love', 'heart', 'kiss', 'baby', 'darling', 'romantic', 'valentine', 'my girl', 'عاشق', 'عشق', 'عاشقانه', 'دلبر', 'جانان', 'نازنین', 'یار', 'دوستت دارم', 'eshgh', 'asheghane', 'delbar'],
  angry: ['metal', 'rage', 'angry', 'hate', 'war', 'fight', 'scream', 'hardcore', 'kill', 'blood', 'drill', 'خشم', 'جنگ', 'نفرت', 'عصبانی', 'دیس'],
  mysterious: ['dark', 'night', 'shadow', 'mystery', 'ghost', 'witch', 'moon', 'secret', 'haunt', 'wednesday', 'gothic', 'sweet dreams', 'شب', 'تاریک', 'راز', 'مهتاب', 'سایه'],
};

// Lyrics lexicon: weaker per hit, counted over the whole text.
const LYRIC_WORDS: Record<Mood, string[]> = {
  sad: ['cry', 'tears', 'alone', 'lonely', 'broken', 'goodbye', 'pain', 'lost', 'gone', 'never again', 'die', 'گریه', 'اشک', 'تنها', 'غم', 'درد', 'رفتی', 'نیستی', 'دلم', 'جدا', 'شکست'],
  happy: ['happy', 'smile', 'laugh', 'sun', 'shine', 'dance', 'party', 'celebrate', 'شاد', 'خنده', 'بخند', 'رقص', 'جشن', 'خوشحال'],
  energetic: ['go', 'run', 'jump', 'fire', 'loud', 'move', 'bounce', 'یالا', 'بزن', 'بپر', 'برقص'],
  calm: ['slow', 'breathe', 'quiet', 'sleep', 'dream', 'peace', 'gentle', 'آروم', 'آرام', 'خواب', 'آسمون', 'آسمان'],
  romantic: ['love', 'heart', 'kiss', 'baby', 'darling', 'hold me', 'forever', 'عشق', 'عاشق', 'دلم', 'دوستت', 'جانم', 'عزیزم', 'چشمات', 'یار'],
  angry: ['hate', 'kill', 'fight', 'blood', 'rage', 'enemy', 'war', 'fuck', 'نفرت', 'جنگ', 'دشمن', 'خون'],
  mysterious: ['dark', 'night', 'shadow', 'secret', 'ghost', 'moon', 'mystery', 'شب', 'تاریک', 'سایه', 'راز', 'ماه'],
};

const norm = (s: string) => s.toLowerCase().replace(/[ً-ْ‌]/g, ' ');

/** 0..1 per mood from title/artist/album/genre text. */
export function keywordScores(text: string): Scores {
  const t = norm(text), s = zero();
  for (const m of MOODS) for (const w of KEYWORDS[m]) if (t.includes(w)) s[m] += 0.5;
  for (const m of MOODS) s[m] = Math.min(1, s[m]);
  return s;
}

/** 0..1 per mood from lyrics (relative frequency of lexicon hits). */
export function lyricsScores(text: string): Scores {
  const t = ' ' + norm(text).replace(/[^\p{L}\p{N}']+/gu, ' ') + ' ', s = zero();
  let total = 0;
  for (const m of MOODS) for (const w of LYRIC_WORDS[m]) {
    const re = new RegExp(`(?:^|\\s)${w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`, 'g');
    const n = (t.match(re) || []).length;
    s[m] += n; total += n;
  }
  if (total < 3) return zero(); // too little evidence
  for (const m of MOODS) s[m] = Math.min(1, (s[m] / total) * 1.6);
  return s;
}

export interface AudioFeat { energy: number; bright: number; bpm: number; bassy: number }

/** 0..1 per mood from smoothed audio features (energy 0..1, brightness 0..1, bpm, bass share 0..1). */
export function audioScores(f: AudioFeat): Scores {
  const s = zero();
  const e = Math.min(1, Math.max(0, f.energy)), b = Math.min(1, Math.max(0, f.bright));
  const fast = f.bpm ? Math.min(1, Math.max(0, (f.bpm - 90) / 50)) : e; // 90 bpm -> 0, 140 -> 1
  const slow = 1 - fast;
  s.energetic = e * 0.6 + fast * 0.4;
  s.happy = (1 - Math.abs(e - 0.55) * 1.6) * 0.5 + b * 0.35 + fast * 0.15;
  s.calm = (1 - e) * 0.65 + slow * 0.35;
  s.sad = (1 - e) * 0.4 + (1 - b) * 0.45 + slow * 0.2;
  s.angry = Math.max(0, e - 0.55) * 1.4 * (0.5 + f.bassy * 0.5) + (1 - b) * 0.15;
  s.mysterious = (1 - b) * 0.5 + (1 - Math.abs(e - 0.4) * 2) * 0.3;
  s.romantic = (1 - Math.abs(e - 0.4) * 2) * 0.25 + slow * 0.15;
  for (const m of MOODS) s[m] = Math.min(1, Math.max(0, s[m]));
  return s;
}

/** Weighted blend. Audio is the steady base; keywords and lyrics tip the balance. */
export function blend(audio: Scores | null, keys: Scores, lyr: Scores | null): Scores {
  const s = zero();
  const wa = audio ? 0.5 : 0, wl = lyr ? 0.2 : 0, wk = 1 - wa - wl;
  for (const m of MOODS) s[m] = (audio ? audio[m] * wa : 0.3 * 0.5) + keys[m] * wk + (lyr ? lyr[m] * wl : 0);
  return s;
}

export const top = (s: Scores): Mood => MOODS.reduce((a, m) => (s[m] > s[a] ? m : a), MOODS[0]);

/** Hysteresis: a new mood must lead by `margin` for `hold` consecutive updates before it replaces the current one. */
export class MoodGate {
  current: Mood = 'calm';
  private cand: Mood | null = null;
  private count = 0;
  private margin: number;
  private hold: number;
  constructor(margin = 0.08, hold = 8) { this.margin = margin; this.hold = hold; }
  update(s: Scores): Mood {
    const best = top(s);
    if (best === this.current || s[best] - s[this.current] < this.margin) { this.cand = null; this.count = 0; return this.current; }
    if (best !== this.cand) { this.cand = best; this.count = 0; }
    if (++this.count >= this.hold) { this.current = best; this.cand = null; this.count = 0; }
    return this.current;
  }
  force(m: Mood) { this.current = m; this.cand = null; this.count = 0; }
}

/** Beat onsets from bass energy samples (~12 Hz) and a tempo estimate from the gaps between them. */
export class BeatTracker {
  private avg = 0;
  private last = 0;
  private gaps: number[] = [];
  bpm = 0;
  /** Returns true on a beat. */
  push(bass: number, now: number): boolean {
    this.avg = this.avg ? this.avg * 0.9 + bass * 0.1 : bass;
    if (bass > 0.12 && bass > this.avg * 1.18 && now - this.last > 280) {
      if (this.last) {
        let g = now - this.last;
        while (g > 1000) g /= 2; // missed beats: fold into 60..215 bpm
        if (g >= 280) { this.gaps.push(g); if (this.gaps.length > 16) this.gaps.shift(); }
        const sorted = [...this.gaps].sort((a, b) => a - b);
        if (sorted.length >= 4) this.bpm = Math.round(60000 / sorted[sorted.length >> 1]);
      }
      this.last = now;
      return true;
    }
    return false;
  }
  reset() { this.avg = 0; this.last = 0; this.gaps = []; this.bpm = 0; }
}

// Lyrics text handed over by the lyrics views (NowPlaying / VizFull) for the current track.
let lyricsFor = '', lyricsText = '';
export function setMoodLyrics(videoId: string, text: string) { lyricsFor = videoId; lyricsText = text; }
export function moodLyrics(videoId: string): string { return videoId === lyricsFor ? lyricsText : ''; }
