//! MIX: one shuffled queue from Downloads, Liked, Favourites, Last listened and the Navidrome/Subsonic server.
//! Tracks are deduplicated (video id, plus artist+title so a downloaded copy and its YouTube original count once),
//! shuffled with a slight lean toward higher preference scores, and woven source by source (weighted round-robin)
//! without the same artist twice in a row. `weave` is pure and unit-tested.
use std::collections::HashSet;

use rand::Rng;

use crate::innertube::Item;

pub struct Cand {
    pub item: Item,
    pub score: f64,
}

/// Lower-cased "artist|title" without (feat ...), [official video] and punctuation.
pub fn norm_key(item: &Item) -> String {
    let artist = item.artists.first().map(|a| a.name.as_str()).unwrap_or(item.subtitle.split(" • ").next().unwrap_or(""));
    let clean = |s: &str| {
        let mut out = String::new();
        let mut depth = 0;
        for ch in s.chars() {
            match ch {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = (depth - 1).max(0),
                _ if depth == 0 && (ch.is_alphanumeric() || ch == ' ') => out.extend(ch.to_lowercase()),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    format!("{}|{}", clean(artist), clean(&item.title))
}

fn artist_of(item: &Item) -> String {
    norm_key(item).split('|').next().unwrap_or("").to_string()
}

/// Weighted shuffle (Efraimidis-Spirakis): weight 0.6 + score, so a loved track is about 2.5x as likely as a
/// disliked one to come early, while every track still gets its turn.
fn shuffle<R: Rng>(rng: &mut R, v: Vec<Cand>) -> Vec<Cand> {
    let mut keyed: Vec<(f64, Cand)> = v.into_iter().map(|c| (rng.gen::<f64>().max(1e-12).powf(1.0 / (0.6 + c.score)), c)).collect();
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    keyed.into_iter().map(|(_, c)| c).collect()
}

/// Builds the queue. `seen` holds keys already queued (video ids and norm keys) and is extended.
pub fn weave<R: Rng>(rng: &mut R, sources: Vec<Vec<Cand>>, seen: &mut HashSet<String>, cap: usize) -> Vec<Item> {
    // Dedupe across and within sources (first source wins).
    let mut lists: Vec<Vec<Cand>> = Vec::new();
    for src in sources {
        let mut keep = Vec::new();
        for c in src {
            let vid = c.item.video_id.clone().unwrap_or_default();
            let nk = norm_key(&c.item);
            if vid.is_empty() || seen.contains(&vid) || (nk.len() > 2 && seen.contains(&nk)) {
                continue;
            }
            seen.insert(vid);
            if nk.len() > 2 {
                seen.insert(nk);
            }
            keep.push(c);
        }
        if !keep.is_empty() {
            lists.push(shuffle(rng, keep));
        }
    }
    // Smooth weighted round-robin: a source's share grows with the square root of its size,
    // so a big Downloads folder does not drown out a short Favourites list.
    let weights: Vec<f64> = lists.iter().map(|l| (l.len() as f64).sqrt()).collect();
    let mut current = vec![0.0; lists.len()];
    let mut heads = vec![0usize; lists.len()];
    let mut out: Vec<Item> = Vec::new();
    let mut last_artist = String::new();
    let total: usize = lists.iter().map(Vec::len).sum();
    while out.len() < total.min(cap) {
        let live: Vec<usize> = (0..lists.len()).filter(|&i| heads[i] < lists[i].len()).collect();
        if live.is_empty() {
            break;
        }
        let wsum: f64 = live.iter().map(|&i| weights[i]).sum();
        for &i in &live {
            current[i] += weights[i];
        }
        let mut order = live.clone();
        order.sort_by(|&a, &b| current[b].total_cmp(&current[a]));
        // Take from the most "owed" source whose next tracks include one by a different artist.
        let mut picked = None;
        'outer: for &si in &order {
            let l = &lists[si];
            for j in heads[si]..l.len().min(heads[si] + 6) {
                if last_artist.is_empty() || artist_of(&l[j].item) != last_artist {
                    picked = Some((si, j));
                    break 'outer;
                }
            }
        }
        let (si, j) = picked.unwrap_or((order[0], heads[order[0]]));
        current[si] -= wsum;
        let l = &mut lists[si];
        l.swap(heads[si], j);
        let c = &l[heads[si]];
        heads[si] += 1;
        last_artist = artist_of(&c.item);
        out.push(c.item.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::innertube::Ref;
    use rand::SeedableRng;

    fn it(id: &str, artist: &str, title: &str) -> Cand {
        Cand {
            item: Item { kind: "song".into(), title: title.into(), video_id: Some(id.into()), artists: vec![Ref { name: artist.into(), ..Default::default() }], ..Default::default() },
            score: 0.4,
        }
    }

    #[test]
    fn dedupes_by_id_and_artist_title() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        let a = vec![it("v1", "Ebi", "Khalij"), it("v2", "Moein", "Ghesmat")];
        let b = vec![it("v1", "Ebi", "Khalij"), it("local:9", "Ebi", "Khalij (Live)"), it("v3", "Googoosh", "Pol")];
        let out = weave(&mut rng, vec![a, b], &mut HashSet::new(), 100);
        let ids: Vec<_> = out.iter().map(|i| i.video_id.clone().unwrap()).collect();
        assert_eq!(out.len(), 3, "{ids:?}");
        assert!(!ids.contains(&"local:9".to_string()));
    }

    #[test]
    fn no_same_artist_back_to_back_when_avoidable() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let a: Vec<Cand> = (0..10).map(|i| it(&format!("a{i}"), "Ebi", &format!("Song {i}"))).collect();
        let b: Vec<Cand> = (0..10).map(|i| it(&format!("b{i}"), &format!("Artist {i}"), &format!("Track {i}"))).collect();
        let out = weave(&mut rng, vec![a, b], &mut HashSet::new(), 100);
        assert_eq!(out.len(), 20);
        let artists: Vec<_> = out.iter().map(artist_of).collect();
        let repeats = artists.windows(2).filter(|w| w[0] == w[1]).count();
        assert_eq!(repeats, 0, "{artists:?}");
    }

    #[test]
    fn mixes_all_sources_early() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        let big: Vec<Cand> = (0..100).map(|i| it(&format!("d{i}"), &format!("D{i}"), "x")).collect();
        let small: Vec<Cand> = (0..5).map(|i| it(&format!("f{i}"), &format!("F{i}"), "y")).collect();
        let out = weave(&mut rng, vec![big, small], &mut HashSet::new(), 30);
        assert_eq!(out.len(), 30);
        assert!(out[..12].iter().any(|i| i.video_id.as_deref().unwrap().starts_with('f')));
    }

    #[test]
    fn seen_keys_are_skipped_for_later_batches() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(5);
        let mut seen = HashSet::new();
        let first = weave(&mut rng, vec![vec![it("v1", "A", "One")]], &mut seen, 10);
        let second = weave(&mut rng, vec![vec![it("v1", "A", "One"), it("v2", "B", "Two")]], &mut seen, 10);
        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].video_id.as_deref(), Some("v2"));
    }

    #[test]
    fn higher_scores_tend_to_come_first() {
        let mut early_loved = 0;
        for seed in 0..200 {
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
            let mut v: Vec<Cand> = (0..10).map(|i| it(&format!("n{i}"), &format!("N{i}"), "t")).collect();
            v[9].score = 1.0;
            for c in v.iter_mut().take(9) {
                c.score = 0.1;
            }
            let out = weave(&mut rng, vec![v], &mut HashSet::new(), 10);
            if out[..3].iter().any(|i| i.video_id.as_deref() == Some("n9")) {
                early_loved += 1;
            }
        }
        assert!(early_loved > 80, "{early_loved}"); // uniform would be ~60 of 200
    }
}
