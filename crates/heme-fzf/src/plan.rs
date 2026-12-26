//! How to go through the input for a query: a byte to skip to, and the term to look for first.
use crate::fuzzy::scan::Skip;
use crate::query::{Kind, Query, Term};
use crate::units::{frequency, has_other_case, unit};
use memchr::memmem;

/// Skipping to a byte with a higher frequency does not pay.
const RARE: u8 = 23;

/// What finds the candidates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lead {
    /// The only term of the query.
    Only,
    /// The only term of this group, which finds few lines. The other groups decide about them.
    Group {
        group: usize,
        /// Its score is final and does not have to be computed again.
        scored: bool,
    },
    /// All groups are applied to every line that has the skip byte.
    None,
}

pub struct Plan {
    pub query: Query,
    pub lead: Lead,
    pub skip: Option<Skip>,
    /// Nothing can match.
    pub impossible: bool,
}

/// What is known about the characters of the input, most of which nobody has to know.
struct Text<'a> {
    text: &'a [u8],
    ascii: Option<bool>,
    folds: Option<bool>,
}

impl Text<'_> {
    fn is_ascii(&mut self) -> bool {
        *self.ascii.get_or_insert_with(|| self.text.is_ascii())
    }
    /// Whether it has `ſ` or `K`, the characters that fold to ASCII.
    fn folds_to_ascii(&mut self) -> bool {
        let has = |s: &str| memmem::find(self.text, s.as_bytes()).is_some();
        !self.is_ascii()
            && *self
                .folds
                .get_or_insert_with(|| has("ſ") || has("\u{212a}"))
    }
}

/// The rarest byte so far.
#[derive(Clone, Copy, Default)]
struct Rarest(Option<(u8, Skip)>);

impl Rarest {
    fn offer(&mut self, rank: u8, skip: Skip) {
        if self.0.is_none_or(|(best, _)| rank < best) {
            self.0 = Some((rank, skip));
        }
    }
    fn rank(&self) -> u8 {
        self.0.map_or(u8::MAX, |(rank, _)| rank)
    }
    fn skip(&self) -> Option<Skip> {
        self.0.map(|(_, skip)| skip)
    }
}

fn is_edge(kind: Kind) -> bool {
    matches!(kind, Kind::Prefix | Kind::Suffix | Kind::Exact)
}

/// Bytes that a line cannot have, or not at its end.
fn is_ending(b: u8, separator: u8) -> bool {
    b == separator || separator == b'\n' && b == b'\r'
}

/// Offers the bytes of `term` that every match has. The first list is for bytes that also a
/// character outside ASCII can match, and the last one is for this term only.
fn offer(term: &Term, separator: u8, starts: bool, lists: [&mut Rarest; 3]) {
    let [sure, folding, own] = lists;
    let needle = &term.needle;
    let mut at = 0;
    while at < needle.len() {
        let (c, len) = unit(needle.text(), at);
        for k in at..at + len {
            let key = needle.keys[k];
            let skip = Skip {
                key,
                first: starts && k == 0,
            };
            if is_ending(key.byte, separator) {
                continue;
            }
            if c >= 0x80 {
                if !needle.folded || !has_other_case(c) {
                    sure.offer(frequency(key), skip);
                }
                continue;
            }
            match frequency(key) {
                rank if rank > RARE => {}
                rank if key.folds_wide() => folding.offer(rank, skip),
                rank => {
                    sure.offer(rank, skip);
                    own.offer(rank, skip);
                }
            }
        }
        at += len;
    }
}

impl Plan {
    pub fn new(mut query: Query, separator: u8, text: &[u8]) -> Plan {
        let mut text = Text {
            text,
            ascii: None,
            folds: None,
        };
        let (mut sure, mut folding) = (Rarest::default(), Rarest::default());
        let mut impossible = false;
        // The group that probably finds the fewest lines, with its price and its skip byte.
        let mut lead: Option<(i64, usize, Option<Skip>)> = None;
        let count = query.groups.len();
        for (g, group) in query.groups.iter().enumerate() {
            let hopeless = |t: &Term| !t.negate && t.needle.needs_wide;
            impossible |= group.iter().all(hopeless) && text.is_ascii();
            let [term] = &group[..] else { continue };
            if term.negate || count == 1 && term.needle.ascii && is_edge(term.kind) {
                continue;
            }
            let mut own = Rarest::default();
            offer(term, separator, g == 0, [&mut sure, &mut folding, &mut own]);
            let n = term.needle.len();
            let ends = |t: &Term| t.needle.text().iter().any(|b| is_ending(*b, separator));
            let fits = term.kind == Kind::Fuzzy
                || is_edge(term.kind) && n <= 64 && !(term.kind == Kind::Exact && ends(term));
            if count < 2 || !term.needle.ascii || !fits {
                continue;
            }
            let rank = if own.rank() <= RARE { own.rank() } else { 40 };
            let price = i64::from(rank)
                - if is_edge(term.kind) && n >= 2 { 20 } else { 0 }
                - n.min(8) as i64;
            if lead.is_none_or(|(best, ..)| price < best) {
                lead = Some((price, g, own.skip()));
            }
        }
        let mut plain = |t: &mut Term| {
            // Only a substring is searched without a look at the whole line.
            if t.kind == Kind::Exact && !t.plain {
                t.plain = !text.folds_to_ascii();
            }
            t.kind != Kind::Exact || t.plain
        };
        if let [group] = &mut query.groups[..]
            && let [term] = &mut group[..]
            && !term.negate
            && term.needle.ascii
        {
            let n = term.needle.len();
            let ends = term.needle.text().iter().any(|b| is_ending(*b, separator));
            let edge = is_edge(term.kind) && n <= 64 && !(term.kind == Kind::Exact && ends);
            if edge {
                plain(term);
            }
            if edge || term.kind == Kind::Fuzzy {
                let mut skip = sure;
                if !edge && folding.rank() < sure.rank() && !text.folds_to_ascii() {
                    skip = folding;
                }
                return Plan {
                    query,
                    lead: Lead::Only,
                    skip: skip.skip().filter(|_| !edge),
                    impossible,
                };
            }
        }
        let positive = |g: &&Vec<Term>| g.len() > 1 || !g[0].negate;
        let positive = query.groups.iter().filter(positive).count();
        let lead = lead.filter(|(_, g, _)| plain(&mut query.groups[*g][0]));
        let mut skip = sure;
        if folding.rank() < sure.rank() && !text.folds_to_ascii() {
            skip = folding;
        }
        let kind = |g: usize| query.groups[g][0].kind;
        let (lead, skip) = match lead {
            Some((_, group, own)) => {
                let scored = kind(group) != Kind::Fuzzy || positive <= 1;
                (Lead::Group { group, scored }, own)
            }
            None => (Lead::None, skip.skip()),
        };
        Plan {
            query,
            lead,
            skip,
            impossible,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::Case;

    fn plan(q: &str, text: &str) -> Plan {
        Plan::new(Query::parse(q, false, Case::Smart), b'\n', text.as_bytes())
    }

    fn byte(p: &Plan) -> Option<u8> {
        p.skip.map(|s| s.key.byte)
    }

    #[test]
    fn a_rare_byte_leads_to_the_candidates() {
        assert_eq!(byte(&plan("axe", "")), Some(b'x'));
        assert_eq!(byte(&plan("ante", "")), None);
        assert_eq!(byte(&plan("ask", "ask")), Some(b'k'));
        assert_eq!(byte(&plan("ask", "\u{212a}")), None);
        assert_eq!(byte(&plan("é", "é")), None);
        assert_eq!(byte(&plan("日", "日")), Some(0xe6));
    }

    #[test]
    fn the_cheapest_group_leads() {
        let lead = |q: &str| plan(q, "").lead;
        assert_eq!(lead("ant"), Lead::Only);
        let group = |group, scored| Lead::Group { group, scored };
        assert_eq!(lead("ant 'src"), group(1, true));
        assert_eq!(lead("ant xq"), group(1, false));
        assert_eq!(lead("ant !xq"), group(0, true));
        assert_eq!(lead("a | b"), Lead::None);
    }

    #[test]
    fn a_term_without_ascii_cannot_match_ascii() {
        assert!(plan("é", "e").impossible);
        assert!(!plan("ſ", "s").impossible);
        assert!(!plan("é | a", "e").impossible);
        assert!(!plan("!é", "e").impossible);
    }
}
