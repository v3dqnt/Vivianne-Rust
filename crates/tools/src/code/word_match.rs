//! Keyword ranking (BM25) for `code_search`. Each piece of code is counted once, when it is indexed; a search then only
//! looks its words up.

use super::semantic_index::tokens;

/// How often each word occurs in one piece of code: a hash of the word and its count, sorted by the hash. Two words
/// that share a 32-bit hash count as one, which at worst ranks a piece a little too high.
#[derive(Debug, Clone, Default)]
pub struct Counts {
    words: Box<[(u32, u16)]>,
    len: u32,
}

/// FNV-1a.
fn hash(word: &str) -> u32 {
    word.bytes().fold(0x811c_9dc5, |h, byte| {
        (h ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

impl Counts {
    /// Whether nothing was counted yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[must_use]
    pub fn of(path: &str, text: &str) -> Self {
        let mut all: Vec<u32> = tokens(path)
            .iter()
            .chain(&tokens(text))
            .map(|word| hash(word))
            .collect();
        all.sort_unstable();
        let words = all
            .chunk_by(|a, b| a == b)
            .map(|same| (same[0], u16::try_from(same.len()).unwrap_or(u16::MAX)))
            .collect();
        Self {
            words,
            len: u32::try_from(all.len()).unwrap_or(u32::MAX),
        }
    }

    fn count(&self, word: u32) -> f32 {
        self.words
            .binary_search_by_key(&word, |(hash, _)| *hash)
            .map_or(0.0, |at| f32::from(self.words[at].1))
    }
}

/// How well each of `docs` matches the words of `query`.
// The counts are thousands at most, far inside what an `f32` holds exactly.
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn scores(query: &[String], docs: &[&Counts]) -> Vec<f32> {
    const K1: f32 = 1.2;
    const B: f32 = 0.75;
    let n = docs.len().max(1) as f32;
    let average = (docs.iter().map(|d| u64::from(d.len)).sum::<u64>() as f32 / n).max(1.0);
    let mut out = vec![0.0; docs.len()];
    for word in query {
        let word = hash(word);
        let found: Vec<(usize, f32)> = docs
            .iter()
            .enumerate()
            .map(|(at, doc)| (at, doc.count(word)))
            .filter(|(_, count)| *count > 0.0)
            .collect();
        let with = found.len() as f32;
        let rare = ((n - with + 0.5) / (with + 0.5) + 1.0).ln();
        for (at, count) in found {
            let len = docs[at].len as f32;
            out[at] += rare * count * (K1 + 1.0) / (count + K1 * (1.0 - B + B * len / average));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Counts, scores, tokens};

    #[test]
    fn the_rare_matching_word_wins_and_what_matches_nothing_scores_nothing() {
        let docs = [
            Counts::of("a.rs", "fn parse_config(path) { read path }"),
            Counts::of("b.rs", "fn read_file(path) { read path path }"),
            Counts::of("c.rs", "fn other() {}"),
        ];
        let docs: Vec<&Counts> = docs.iter().collect();
        let found = scores(&tokens("parse config path"), &docs);
        assert!(found[0] > found[1] && found[1] > 0.0);
        assert!(found[2].abs() < f32::EPSILON);
        assert!(scores(&[], &docs).iter().all(|s| s.abs() < f32::EPSILON));
    }
}
