//! Literal search under Unicode simple case folding, for needles outside ASCII.

use crate::pattern::Span;
use heme_regex::simple_folds;

/// A needle compared scalar by scalar, so CAFÉ finds café and K finds the Kelvin sign. A byte that
/// spells no scalar matches only itself.
pub(crate) struct Wide {
    needle: Box<[u8]>,
    /// Every scalar that folds to another one, sorted, with the scalar it folds to.
    folds: Box<[(u32, u32)]>,
}

/// The scalar at `at` and its length, or `None` when the bytes there are not well-formed UTF-8.
fn scalar_at(text: &[u8], at: usize) -> Option<(u32, usize)> {
    let rest = &text[at..];
    if rest[0] < 128 {
        return Some((u32::from(rest[0]), 1));
    }
    let len = match rest[0] {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let c = std::str::from_utf8(rest.get(..len)?).ok()?.chars().next()?;
    Some((u32::from(c), len))
}

impl Wide {
    pub(crate) fn new(needle: &[u8]) -> Wide {
        let mut folds: Vec<_> = simple_folds()
            .iter()
            .map(|f| (f.plain as u32, f.folded as u32))
            .collect();
        folds.sort_unstable();
        Wide {
            needle: needle.into(),
            folds: folds.into(),
        }
    }

    fn fold(&self, c: u32) -> u32 {
        if c < 128 {
            return u32::from((c as u8).to_ascii_lowercase());
        }
        match self.folds.binary_search_by_key(&c, |f| f.0) {
            Ok(i) => self.folds[i].1,
            Err(_) => c,
        }
    }

    /// The end of the match that starts exactly at `at`.
    fn match_at(&self, text: &[u8], at: usize) -> Option<usize> {
        let (mut hi, mut i) = (at, 0);
        while i < self.needle.len() {
            if hi >= text.len() {
                return None;
            }
            match (scalar_at(&self.needle, i), scalar_at(text, hi)) {
                (Some((want, want_len)), Some((have, have_len))) => {
                    if self.fold(have) != self.fold(want) {
                        return None;
                    }
                    hi += have_len;
                    i += want_len;
                }
                _ => {
                    if text[hi] != self.needle[i] {
                        return None;
                    }
                    hi += 1;
                    i += 1;
                }
            }
        }
        Some(hi)
    }

    /// The first match in `text`.
    pub(crate) fn find(&self, text: &[u8]) -> Option<Span> {
        let first = self.needle[0];
        let lower = first.to_ascii_lowercase();
        // Scalars outside ASCII fold to `k` (the Kelvin sign) and `s` (the long s), so a needle
        // that starts with one of them has no complete pair of bytes to look for.
        let two_cases = first < 128 && !matches!(lower, b'k' | b's');
        let mut at = 0;
        while at < text.len() {
            if two_cases {
                at += memchr::memchr2(lower, first.to_ascii_uppercase(), &text[at..])?;
            }
            if let Some(hi) = self.match_at(text, at) {
                return Some((at, hi));
            }
            at += 1;
        }
        None
    }
}
