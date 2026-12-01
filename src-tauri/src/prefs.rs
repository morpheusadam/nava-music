//! Preference score: how much the listener seems to like a track, 0.0 (avoid) .. 1.0 (loves it).
//! Built only from local signals (plays, finishes, skips, likes, stars, downloads, recency); nothing leaves the PC.
//! Used by MIX to lean slightly toward favourites. Pure function, unit-tested below.
use crate::history::PlayStats;

#[derive(Debug, Clone, Copy, Default)]
pub struct Signals {
    pub stats: PlayStats,
    pub liked: bool,
    pub favorite: bool,
    pub downloaded: bool,
}

const DAY: f64 = 86_400.0;

pub fn score(now: i64, s: &Signals) -> f64 {
    let st = &s.stats;
    let mut v = 0.35;
    if s.liked {
        v += 0.2;
    }
    if s.favorite {
        v += 0.25;
    }
    if s.downloaded {
        v += 0.08;
    }
    if st.total > 0 {
        // Finish rate, trusted more as plays add up (full trust at 8 plays).
        let rate = st.completed as f64 / st.total as f64;
        let trust = (st.total as f64 / 8.0).min(1.0);
        v += (rate - 0.5) * 0.4 * trust;
        // Many finished plays: a mild "on repeat" bonus.
        v += (st.completed as f64).ln_1p() * 0.03;
        // Mostly skipped: strong penalty.
        if st.unfinished >= 4 && rate < 0.3 {
            v -= 0.25;
        }
    }
    if let Some(last) = st.last_played {
        let days = ((now - last) as f64 / DAY).max(0.0);
        v += 0.08 * (-days / 21.0).exp(); // listened lately: small boost that fades over a few weeks
    }
    v.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_800_000_000;
    fn st(total: u32, completed: u32, days_ago: Option<i64>) -> PlayStats {
        PlayStats { total, completed, unfinished: total - completed, last_played: days_ago.map(|d| NOW - d * 86_400) }
    }

    #[test]
    fn neutral_unknown_track() {
        let v = score(NOW, &Signals::default());
        assert!((0.3..=0.4).contains(&v), "{v}");
    }

    #[test]
    fn likes_and_stars_raise_score() {
        let base = score(NOW, &Signals::default());
        let liked = score(NOW, &Signals { liked: true, ..Default::default() });
        let fav = score(NOW, &Signals { liked: true, favorite: true, ..Default::default() });
        assert!(liked > base && fav > liked);
    }

    #[test]
    fn skipped_tracks_sink() {
        let skipped = score(NOW, &Signals { stats: st(10, 1, Some(2)), ..Default::default() });
        let finished = score(NOW, &Signals { stats: st(10, 9, Some(2)), ..Default::default() });
        assert!(skipped < 0.2, "{skipped}");
        assert!(finished > 0.6, "{finished}");
    }

    #[test]
    fn few_plays_are_trusted_less() {
        let one_skip = score(NOW, &Signals { stats: st(1, 0, Some(1)), ..Default::default() });
        let many_skips = score(NOW, &Signals { stats: st(8, 0, Some(1)), ..Default::default() });
        assert!(one_skip > many_skips);
    }

    #[test]
    fn recency_fades() {
        let fresh = score(NOW, &Signals { stats: st(3, 3, Some(0)), ..Default::default() });
        let old = score(NOW, &Signals { stats: st(3, 3, Some(120)), ..Default::default() });
        assert!(fresh > old);
    }

    #[test]
    fn always_in_range() {
        let max = score(NOW, &Signals { stats: st(500, 500, Some(0)), liked: true, favorite: true, downloaded: true });
        let min = score(NOW, &Signals { stats: st(500, 0, Some(400)), ..Default::default() });
        assert!(max <= 1.0 && min >= 0.0);
    }
}
