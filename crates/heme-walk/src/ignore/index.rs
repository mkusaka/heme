//! `pkg/walk/ignore/index.blood`.
use crate::*;

pub(crate) fn is_path_lit_range(pat: &[u8], lo: u64, hi: u64) -> bool {
let mut i: u64 = lo;
while i < hi {
let b: u8 = pat[i as usize];
if b == 42 || b == 63 || b == 91 || b == 92 || b == 123 {
return false;
}
i = i.wrapping_add(1);
}
true
}

#[inline]
pub(crate) fn lit_mask32(pat: &[u8], lo: u64, hi: u64) -> u32 {
let mut m: u32 = 0;
for i in lo..hi {
let b: u8 = pat[i as usize];
if b != 47 && b != 92 {
m = m | 1u32.wrapping_shl((b & 31) as u32);
}
}
m
}

pub(crate) fn classify_single_seg(pat: &str, gs: u64, bucket: Bucket, klo: u16, klen: u16, eff_anchored: bool) -> RulePlan {
let n: u64 = pat.len() as u64;
let mut runs: u64 = 0;
let mut r1_lo: u64 = 0;
let mut r1_hi: u64 = 0;
let mut r2_lo: u64 = 0;
let mut r2_hi: u64 = 0;
let mut i: u64 = gs;
while i < n {
let b: u8 = pat.as_bytes()[i as usize];
if b == 63 || b == b'[' || b == b'\\' || b == b'{' {
return RulePlan { bucket, match_kind: MK_LEAF_GLOB, eff_anchored, has_first_hint: false, hint: 0, key_off: klo, key_len: klen, p_off: gs as u16, p_len: n.wrapping_sub(gs) as u16, s_off: 0, s_len: 0 };
}
if b == 42 {
let lo: u64 = i;
while i < n && pat.as_bytes()[i as usize] == 42 {
i = i.wrapping_add(1);
}
runs = runs.wrapping_add(1);
if runs == 1 {
r1_lo = lo;
r1_hi = i;
} else if runs == 2 {
r2_lo = lo;
r2_hi = i;
} else {
return RulePlan { bucket, match_kind: MK_LEAF_GLOB, eff_anchored, has_first_hint: false, hint: 0, key_off: klo, key_len: klen, p_off: gs as u16, p_len: n.wrapping_sub(gs) as u16, s_off: 0, s_len: 0 };
}
} else {
i = i.wrapping_add(1);
}
}
if runs == 1 {
let plen: u64 = r1_lo.wrapping_sub(gs);
let slen: u64 = n.wrapping_sub(r1_hi);
if plen == 0 && slen == 0 {
return RulePlan { bucket, match_kind: MK_ALWAYS, eff_anchored, has_first_hint: false, hint: 0, key_off: klo, key_len: klen, p_off: 0, p_len: 0, s_off: 0, s_len: 0 };
}
if plen == 0 {
if matches!(bucket, Bucket::Ext) && r1_hi.wrapping_add(1) == klo as u64 && pat.as_bytes()[r1_hi as usize] == b'.' {
return RulePlan { bucket, match_kind: MK_ALWAYS, eff_anchored, has_first_hint: false, hint: 0, key_off: klo, key_len: klen, p_off: 0, p_len: 0, s_off: 0, s_len: 0 };
}
return RulePlan { bucket, match_kind: MK_LEAF_SUFFIX, eff_anchored, has_first_hint: false, hint: pat.as_bytes()[n.wrapping_sub(1) as usize], key_off: klo, key_len: klen, p_off: 0, p_len: 0, s_off: r1_hi as u16, s_len: slen as u16 };
}
if slen == 0 {
return RulePlan { bucket, match_kind: MK_LEAF_PREFIX, eff_anchored, has_first_hint: true, hint: pat.as_bytes()[gs as usize], key_off: klo, key_len: klen, p_off: gs as u16, p_len: plen as u16, s_off: 0, s_len: 0 };
}
let aklo: u16 = if matches!(bucket, Bucket::General) {
pat.as_bytes()[n.wrapping_sub(1) as usize] as u16
} else {
klo
};
return RulePlan { bucket, match_kind: MK_LEAF_AFFIX, eff_anchored, has_first_hint: true, hint: pat.as_bytes()[gs as usize], key_off: aklo, key_len: klen, p_off: gs as u16, p_len: plen as u16, s_off: r1_hi as u16, s_len: slen as u16 };
}
if runs == 2 && r1_lo == gs && r2_hi == n && r2_lo > r1_hi {
let mk32: u32 = if matches!(bucket, Bucket::General) {
lit_mask32(pat.as_bytes(), r1_hi, r2_lo)
} else {
0
};
return RulePlan { bucket, match_kind: MK_LEAF_CONTAINS, eff_anchored, has_first_hint: false, hint: pat.as_bytes()[r2_lo.wrapping_sub(1) as usize], key_off: if matches!(bucket, Bucket::General) {
(mk32 & 0xffff) as u16
} else {
klo
}, key_len: if matches!(bucket, Bucket::General) {
(mk32 >> 16u32) as u16
} else {
klen
}, p_off: r1_hi as u16, p_len: r2_lo.wrapping_sub(r1_hi) as u16, s_off: 0, s_len: 0 };
}
RulePlan { bucket, match_kind: MK_LEAF_GLOB, eff_anchored, has_first_hint: false, hint: 0, key_off: klo, key_len: klen, p_off: gs as u16, p_len: n.wrapping_sub(gs) as u16, s_off: 0, s_len: 0 }
}

pub(crate) fn classify_rule(pat: &str, anchored: bool) -> RulePlan {
let n: u64 = pat.len() as u64;
if n == 0 || n > MAX_FAST_PAT {
return RulePlan { bucket: Bucket::General, match_kind: MK_GLOB, eff_anchored: anchored, has_first_hint: false, hint: 0, key_off: 0, key_len: 0, p_off: 0, p_len: 0, s_off: 0, s_len: 0 };
}
if pat.as_bytes()[0] == 42 && n >= 3 && pat.as_bytes()[1] == b'.' {
let mut ok_ext: bool = true;
let mut j: u64 = 2;
while j < n {
let b: u8 = pat.as_bytes()[j as usize];
if b == 42 || b == b'.' || b == b'/' || b == 63 || b == b'[' || b == b'\\' || b == b'{' {
ok_ext = false;
break;
}
j = j.wrapping_add(1);
}
if ok_ext {
return RulePlan { bucket: Bucket::Ext, match_kind: MK_ALWAYS, eff_anchored: anchored, has_first_hint: false, hint: 0, key_off: 2, key_len: n.wrapping_sub(2) as u16, p_off: 0, p_len: 0, s_off: 0, s_len: 0 };
}
}
let gs: u64 = if anchored {
strip_globstar_prefix(pat)
} else {
0
};
let seg_lo: u64 = if anchored {
pat_leaf_start(pat, 0)
} else {
0
};
let single_seg: bool = seg_lo == gs;
let is_bare_gs: bool = n.wrapping_sub(gs) == 2 && pat.as_bytes()[gs as usize] == 42 && pat.as_bytes()[gs.wrapping_add(1) as usize] == 42;
let eff_anchored: bool = if single_seg && (gs > 0 || is_bare_gs) {
false
} else {
anchored
};
let mut bucket: Bucket = Bucket::General;
let mut klo: u16 = 0;
let mut klen: u16 = 0;
let mut all_lit: bool = seg_lo < n;
if seg_lo < n {
let mut tail_lo: u64 = seg_lo;
let mut i: u64 = seg_lo;
while i < n {
let b: u8 = pat.as_bytes()[i as usize];
if b == b'\\' {
all_lit = false;
i = if i.wrapping_add(1) < n {
i.wrapping_add(2)
} else {
n
};
tail_lo = i;
} else if b == b'[' {
all_lit = false;
i = skip_class(pat.as_bytes(), i, n);
tail_lo = i;
} else if b == 42 || b == 63 || b == b'{' {
all_lit = false;
i = i.wrapping_add(1);
tail_lo = i;
} else {
i = i.wrapping_add(1);
}
}
if all_lit {
bucket = Bucket::Exact;
klo = seg_lo as u16;
klen = n.wrapping_sub(seg_lo) as u16;
} else {
let mut dot: u64 = n;
while dot > tail_lo {
dot = dot.wrapping_sub(1);
if pat.as_bytes()[dot as usize] == b'.' {
if dot.wrapping_add(1) < n {
bucket = Bucket::Ext;
klo = dot.wrapping_add(1) as u16;
klen = n.wrapping_sub(dot).wrapping_sub(1) as u16;
}
break;
}
}
}
}
if single_seg {
if all_lit {
return RulePlan { bucket, match_kind: MK_ALWAYS, eff_anchored, has_first_hint: false, hint: 0, key_off: klo, key_len: klen, p_off: 0, p_len: 0, s_off: 0, s_len: 0 };
}
return classify_single_seg(pat, gs, bucket, klo, klen, eff_anchored);
}
if is_path_lit_range(pat.as_bytes(), 0, n) {
return RulePlan { bucket, match_kind: MK_PATH_LIT, eff_anchored, has_first_hint: true, hint: pat.as_bytes()[0], key_off: klo, key_len: klen, p_off: 0, p_len: n as u16, s_off: 0, s_len: 0 };
}
if n >= 4 && pat.as_bytes()[n.wrapping_sub(3) as usize] == b'/' && pat.as_bytes()[n.wrapping_sub(2) as usize] == 42 && pat.as_bytes()[n.wrapping_sub(1) as usize] == 42 {
if is_path_lit_range(pat.as_bytes(), 0, n.wrapping_sub(3)) {
return RulePlan { bucket, match_kind: MK_PATH_PREFIX, eff_anchored, has_first_hint: true, hint: pat.as_bytes()[0], key_off: klo, key_len: klen, p_off: 0, p_len: n.wrapping_sub(3) as u16, s_off: 0, s_len: 0 };
}
if gs > 0 && n >= gs.wrapping_add(4) && pat.as_bytes()[gs as usize] != b'/' && pat.as_bytes()[n.wrapping_sub(4) as usize] != b'/' && is_path_lit_range(pat.as_bytes(), gs, n.wrapping_sub(3)) {
let mk32: u32 = lit_mask32(pat.as_bytes(), gs, n.wrapping_sub(3));
return RulePlan { bucket: Bucket::General, match_kind: MK_PATH_CONTAINS, eff_anchored, has_first_hint: false, hint: pat.as_bytes()[n.wrapping_sub(4) as usize], key_off: (mk32 & 0xffff) as u16, key_len: (mk32 >> 16u32) as u16, p_off: gs as u16, p_len: n.wrapping_sub(3).wrapping_sub(gs) as u16, s_off: 0, s_len: 0 };
}
}
let fb: u8 = pat.as_bytes()[0];
let has_fb: bool = gs == 0 && fb != 42 && fb != 63 && fb != 91 && fb != 92 && fb != 123;
RulePlan { bucket, match_kind: MK_GLOB, eff_anchored, has_first_hint: has_fb, hint: if has_fb {
fb
} else {
0
}, key_off: klo, key_len: klen, p_off: 0, p_len: 0, s_off: 0, s_len: 0 }
}

/// Pushes `pattern[klo..khi]` as a bucket key, folded when the stack is case-insensitive: the
/// rule keeps its exact pattern bytes, only the lookup key is normalized.
pub(crate) fn bucket_push_fold(m: &mut Map<Str, u64>, pattern: &str, klo: u64, khi: u64, case_mode: CaseMode, head: u64) -> u64 {
if !matches!(case_mode, CaseMode::Insensitive) {
if klo == 0 && khi == pattern.len() as u64 {
return bucket_push(m, pattern, head);
}
return bucket_push(m, &pattern[klo as usize..khi as usize], head);
}
if klo == 0 && khi == pattern.len() as u64 {
return bucket_push(m, &lower_ascii_str(pattern), head);
}
let sub: Str = Str::from(&pattern[klo as usize..khi as usize]);
bucket_push(m, &lower_ascii_str(&sub), head)
}

/// Removes the folded bucket key for `pattern[klo..khi]` (the inverse of `bucket_push_fold`).
pub(crate) fn bucket_pop_fold(m: &mut Map<Str, u64>, pattern: &str, klo: u64, khi: u64, case_mode: CaseMode, prev: u64) {
if !matches!(case_mode, CaseMode::Insensitive) {
if klo == 0 && khi == pattern.len() as u64 {
bucket_pop(m, pattern, prev);
} else {
bucket_pop(m, &pattern[klo as usize..khi as usize], prev);
}
return;
}
if klo == 0 && khi == pattern.len() as u64 {
bucket_pop(m, &lower_ascii_str(pattern), prev);
} else {
let sub: Str = Str::from(&pattern[klo as usize..khi as usize]);
bucket_pop(m, &lower_ascii_str(&sub), prev);
}
}

pub(crate) fn bucket_push(m: &mut Map<Str, u64>, key: &str, head: u64) -> u64 {
let slot: u64 = m.ensure_str(key, 0);
let prev: u64 = m.values_view()[slot as usize];
m.with_value_mut(slot, |v| {
*v = head;
});
prev
}

pub(crate) fn bucket_pop(m: &mut Map<Str, u64>, key: &str, prev: u64) {
if prev == 0 {
let _ = m.remove(key);
} else if let Some(slot) = m.index_of_str_opt(key) {
m.with_value_mut(slot, |v| {
*v = prev;
});
}
}
