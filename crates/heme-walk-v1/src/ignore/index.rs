//! The classification of rules for the fast matchers, and the maps of rule keys.

use super::{Bucket, MAX_FAST_PAT, MatchKind, RuleMeta};
use crate::glob::class::{pat_leaf_start, skip_class};
use crate::glob::matching::strip_globstar_prefix;
use crate::walk::CaseMode;
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// From a key to the 1-based number of the last rule that has it.
pub(crate) type RuleMap = HashMap<Box<[u8]>, u32, BuildHasherDefault<KeyHasher>>;

/// A multiply-and-rotate hash, for short keys that are not under an attacker's control beyond the
/// ignore files of the tree itself.
#[derive(Default)]
pub(crate) struct KeyHasher(u64);

impl KeyHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for KeyHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (words, tail) = bytes.as_chunks::<8>();
        for word in words {
            self.add(u64::from_le_bytes(*word));
        }
        if !tail.is_empty() {
            let mut word = [0; 8];
            word[..tail.len()].copy_from_slice(tail);
            self.add(u64::from_le_bytes(word));
        }
    }

    #[inline]
    fn write_usize(&mut self, len: usize) {
        self.add(len as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        // The map takes its control bits from the top and its bucket from the bottom.
        self.0 ^ (self.0 >> 32)
    }
}

/// What a rule's pattern needs in order to match, computed once when it is added.
#[derive(Clone, Copy)]
pub(crate) struct RulePlan {
    pub(super) bucket: Bucket,
    pub(crate) match_kind: MatchKind,
    pub(super) eff_anchored: bool,
    pub(super) has_first_hint: bool,
    pub(super) hint: u8,
    pub(super) key_off: u16,
    pub(super) key_len: u16,
    pub(super) p_off: u16,
    pub(super) p_len: u16,
    pub(super) s_off: u16,
    pub(super) s_len: u16,
}

impl RuleMeta {
    /// The key of a rule in the `Exact` or `Ext` bucket.
    #[inline]
    pub(super) fn key<'p>(&self, pattern: &'p [u8]) -> &'p [u8] {
        if self.bucket == Bucket::General {
            return &[];
        }
        &pattern[self.key_off as usize..][..self.key_len as usize]
    }
}

pub(crate) fn is_path_lit_range(pat: &[u8], lo: usize, hi: usize) -> bool {
    !pat[lo..hi]
        .iter()
        .any(|b| matches!(b, b'*' | b'?' | b'[' | b'\\' | b'{'))
}

/// The set of the low five bits of the bytes, without the separators.
#[inline]
fn lit_mask32(lit: &[u8]) -> u32 {
    lit.iter()
        .filter(|b| !matches!(b, b'/' | b'\\'))
        .fold(0, |mask, b| mask | 1 << (b & 31))
}

/// Refines `plan` for a pattern of one segment that starts at `gs`.
fn classify_single_seg(pat: &[u8], gs: usize, plan: RulePlan) -> RulePlan {
    let n = pat.len();
    let glob = RulePlan {
        match_kind: MatchKind::LeafGlob,
        p_off: gs as u16,
        p_len: (n - gs) as u16,
        ..plan
    };
    let mut runs = [(0, 0); 2];
    let mut count = 0;
    let mut i = gs;
    while i < n {
        match pat[i] {
            b'?' | b'[' | b'\\' | b'{' => return glob,
            b'*' => {
                let lo = i;
                while i < n && pat[i] == b'*' {
                    i += 1;
                }
                if count == 2 {
                    return glob;
                }
                runs[count] = (lo, i);
                count += 1;
            }
            _ => i += 1,
        }
    }
    let [(r1_lo, r1_hi), (r2_lo, r2_hi)] = runs;
    let general = plan.bucket == Bucket::General;
    if count == 1 {
        let plen = r1_lo - gs;
        let slen = n - r1_hi;
        let always = RulePlan {
            match_kind: MatchKind::Always,
            ..plan
        };
        if plen == 0 && slen == 0 {
            return always;
        }
        if plen == 0 {
            if plan.bucket == Bucket::Ext
                && r1_hi + 1 == plan.key_off as usize
                && pat[r1_hi] == b'.'
            {
                return always;
            }
            return RulePlan {
                match_kind: MatchKind::LeafSuffix,
                hint: pat[n - 1],
                s_off: r1_hi as u16,
                s_len: slen as u16,
                ..plan
            };
        }
        let prefix = RulePlan {
            match_kind: MatchKind::LeafPrefix,
            has_first_hint: true,
            hint: pat[gs],
            p_off: gs as u16,
            p_len: plen as u16,
            ..plan
        };
        if slen == 0 {
            return prefix;
        }
        return RulePlan {
            match_kind: MatchKind::LeafAffix,
            // A general rule has no key, so the field holds its last byte.
            key_off: if general {
                u16::from(pat[n - 1])
            } else {
                plan.key_off
            },
            s_off: r1_hi as u16,
            s_len: slen as u16,
            ..prefix
        };
    }
    if count == 2 && r1_lo == gs && r2_hi == n && r2_lo > r1_hi {
        let mask = lit_mask32(&pat[r1_hi..r2_lo]);
        return RulePlan {
            match_kind: MatchKind::LeafContains,
            hint: pat[r2_lo - 1],
            key_off: if general { mask as u16 } else { plan.key_off },
            key_len: if general {
                (mask >> 16) as u16
            } else {
                plan.key_len
            },
            p_off: r1_hi as u16,
            p_len: (r2_lo - r1_hi) as u16,
            ..plan
        };
    }
    glob
}

pub(crate) fn classify_rule(pat: &[u8], anchored: bool) -> RulePlan {
    let n = pat.len();
    let mut plan = RulePlan {
        bucket: Bucket::General,
        match_kind: MatchKind::Glob,
        eff_anchored: anchored,
        has_first_hint: false,
        hint: 0,
        key_off: 0,
        key_len: 0,
        p_off: 0,
        p_len: 0,
        s_off: 0,
        s_len: 0,
    };
    if n == 0 || n > MAX_FAST_PAT {
        return plan;
    }
    if n >= 3
        && pat.starts_with(b"*.")
        && !pat[2..]
            .iter()
            .any(|b| matches!(b, b'*' | b'.' | b'/' | b'?' | b'[' | b'\\' | b'{'))
    {
        return RulePlan {
            bucket: Bucket::Ext,
            match_kind: MatchKind::Always,
            key_off: 2,
            key_len: (n - 2) as u16,
            ..plan
        };
    }
    let (gs, seg_lo) = if anchored {
        (strip_globstar_prefix(pat), pat_leaf_start(pat, 0))
    } else {
        (0, 0)
    };
    let single_seg = seg_lo == gs;
    if single_seg && (gs > 0 || &pat[gs..] == b"**") {
        plan.eff_anchored = false;
    }

    let mut all_lit = seg_lo < n;
    if seg_lo < n {
        let mut tail_lo = seg_lo;
        let mut i = seg_lo;
        while i < n {
            i = match pat[i] {
                b'\\' => (i + 2).min(n),
                b'[' => skip_class(pat, i, n),
                b'*' | b'?' | b'{' => i + 1,
                _ => {
                    i += 1;
                    continue;
                }
            };
            all_lit = false;
            tail_lo = i;
        }
        let key_off = if all_lit {
            plan.bucket = Bucket::Exact;
            Some(seg_lo)
        } else {
            let dot = pat[tail_lo..].iter().rposition(|&b| b == b'.');
            let ext = dot.map(|dot| tail_lo + dot + 1).filter(|&ext| ext < n);
            if ext.is_some() {
                plan.bucket = Bucket::Ext;
            }
            ext
        };
        if let Some(key_off) = key_off {
            plan.key_off = key_off as u16;
            plan.key_len = (n - key_off) as u16;
        }
    }

    if single_seg {
        if all_lit {
            plan.match_kind = MatchKind::Always;
            return plan;
        }
        return classify_single_seg(pat, gs, plan);
    }
    if is_path_lit_range(pat, 0, n) {
        return RulePlan {
            match_kind: MatchKind::PathLit,
            has_first_hint: true,
            hint: pat[0],
            p_len: n as u16,
            ..plan
        };
    }
    if n >= 4 && pat.ends_with(b"/**") {
        let lit = n - 3;
        if is_path_lit_range(pat, 0, lit) {
            return RulePlan {
                match_kind: MatchKind::PathPrefix,
                has_first_hint: true,
                hint: pat[0],
                p_len: lit as u16,
                ..plan
            };
        }
        if gs > 0
            && n >= gs + 4
            && pat[gs] != b'/'
            && pat[lit - 1] != b'/'
            && is_path_lit_range(pat, gs, lit)
        {
            let mask = lit_mask32(&pat[gs..lit]);
            return RulePlan {
                bucket: Bucket::General,
                match_kind: MatchKind::PathContains,
                hint: pat[lit - 1],
                key_off: mask as u16,
                key_len: (mask >> 16) as u16,
                p_off: gs as u16,
                p_len: (lit - gs) as u16,
                ..plan
            };
        }
    }
    let first = pat[0];
    if gs == 0 && !matches!(first, b'*' | b'?' | b'[' | b'\\' | b'{') {
        plan.has_first_hint = true;
        plan.hint = first;
    }
    plan
}

/// `key` as the maps hold it.
#[inline]
fn folded(key: &[u8], case_mode: CaseMode) -> Cow<'_, [u8]> {
    if case_mode.is_fold() && key.iter().any(u8::is_ascii_uppercase) {
        Cow::Owned(key.to_ascii_lowercase())
    } else {
        Cow::Borrowed(key)
    }
}

/// Makes `head` the last rule with `key` and returns the previous one, or 0.
pub(super) fn bucket_push_fold(
    map: &mut RuleMap,
    key: &[u8],
    case_mode: CaseMode,
    head: u32,
) -> u32 {
    let key = folded(key, case_mode);
    if let Some(slot) = map.get_mut(key.as_ref()) {
        return std::mem::replace(slot, head);
    }
    map.insert(key.into(), head);
    0
}

/// The inverse of `bucket_push_fold`.
pub(super) fn bucket_pop_fold(map: &mut RuleMap, key: &[u8], case_mode: CaseMode, prev: u32) {
    let key = folded(key, case_mode);
    if prev == 0 {
        map.remove(key.as_ref());
    } else if let Some(slot) = map.get_mut(key.as_ref()) {
        *slot = prev;
    }
}

/// The last rule with `key`, or `None`.
#[inline]
pub(super) fn lookup_bucket(map: &RuleMap, key: &[u8], case_mode: CaseMode) -> Option<u32> {
    if case_mode.is_fold() && key.iter().any(u8::is_ascii_uppercase) {
        // A file name fits the buffer; a longer key can only come from a caller's own path.
        let mut buf = [0; 256];
        if let Some(low) = buf.get_mut(..key.len()) {
            low.copy_from_slice(key);
            low.make_ascii_lowercase();
            return map.get(&*low).copied();
        }
        return map.get(key.to_ascii_lowercase().as_slice()).copied();
    }
    map.get(key).copied()
}
