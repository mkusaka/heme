//! `pkg/regex/teddy/extract.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Regex AST multi-literal prefix extractor -> Teddy prefilter
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub(crate) struct TeddyExtract {
pub(crate) teddy: Option<Teddy>,
pub(crate) full: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct TeddyLit {
pub(crate) bytes: Vec<u8>,
pub(crate) stopped: bool,
pub(crate) extra: bool,
pub(crate) any_fold: bool,
pub(crate) any_exact_alpha: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct TeddyAcc {
pub(crate) lits: Vec<TeddyLit>,
pub(crate) aborted: bool,
pub(crate) has_choice: bool,
pub(crate) used_twin: bool,
}

pub(crate) fn teddy_lit_clone(src: &TeddyLit) -> TeddyLit {
let mut b: Vec<u8> = Vec::new();
for i in 0..src.bytes.len() as u64 {
b.push(src.bytes[i as usize]);
}
TeddyLit { bytes: b, stopped: src.stopped, extra: src.extra, any_fold: src.any_fold, any_exact_alpha: src.any_exact_alpha }
}

pub(crate) fn teddy_mark_extra(acc: &mut TeddyAcc, stop: bool) {
let n: u64 = acc.lits.len() as u64;
for i in 0..n {
let mut lit: TeddyLit = teddy_lit_clone(&acc.lits[i as usize]);
lit.extra = true;
if stop {
lit.stopped = true;
}
acc.lits[i as usize] = lit;
}
}

pub(crate) fn teddy_all_stopped(acc: &TeddyAcc) -> bool {
for i in 0..acc.lits.len() as u64 {
if !acc.lits[i as usize].stopped {
return false;
}
}
true
}

pub(crate) fn teddy_walk(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, acc: &mut TeddyAcc, depth: u64) {
if acc.aborted {
return;
}
if depth > PAT_DEPTH {
teddy_mark_extra(acc, true);
return;
}
match &parts[id as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => teddy_mark_extra(acc, true),
Part::Nothing => {},
Part::AtStart => teddy_mark_extra(acc, false),
Part::AtEnd => teddy_mark_extra(acc, false),
Part::LineStart(_) => teddy_mark_extra(acc, false),
Part::LineEnd(_) => teddy_mark_extra(acc, false),
Part::Not { set: _, unicode: _ } => teddy_mark_extra(acc, false),
Part::WordBound { set: _, kind: _ } => teddy_mark_extra(acc, false),
Part::Capture { body, .. } => teddy_walk(parts, sets, *body, acc, depth + 1),
Part::Sym(set) => {
let s = &sets[*set as usize];
if s.ranges.is_empty() {
acc.aborted = true;
return;
}
let atom = fixed_scalar(s);
if atom.width == 0 {
let tw: SkipKind = literal_twin(s);
if let SkipKind::Byte3 { b: low_b, .. } = tw {
let cur_n: u64 = acc.lits.len() as u64;
let mut open_cnt: u64 = 0;
for i in 0..cur_n {
let it = &acc.lits[i as usize];
if !it.stopped && it.bytes.len() as u64 + 3 <= TEDDY_MAX_AST_LIT_LEN && !(cur_n == 1 && !acc.has_choice && it.bytes.len() >= 4) {
open_cnt = open_cnt + 1;
}
}
if open_cnt > 0 && (cur_n - open_cnt) + open_cnt * 2 <= TEDDY_MAX_LITERALS {
let mut next_lits: Vec<TeddyLit> = Vec::new();
let is_s: bool = low_b == b's';
for i in 0..cur_n {
let orig: TeddyLit = teddy_lit_clone(&acc.lits[i as usize]);
if orig.stopped || orig.bytes.len() as u64 + 3 > TEDDY_MAX_AST_LIT_LEN || (cur_n == 1 && !acc.has_choice && orig.bytes.len() >= 4) {
let mut kept: TeddyLit = orig;
kept.stopped = true;
kept.extra = true;
next_lits.push(kept);
} else {
let mut la: TeddyLit = teddy_lit_clone(&orig);
la.bytes.push(low_b);
la.any_fold = true;
next_lits.push(la);
let mut lw: TeddyLit = orig;
if is_s {
lw.bytes.push(0xc5);
lw.bytes.push(0xbf);
} else {
lw.bytes.push(0xe2);
lw.bytes.push(0x84);
lw.bytes.push(0xaa);
}
lw.any_fold = true;
next_lits.push(lw);
}
}
acc.lits = next_lits;
acc.used_twin = true;
return;
}
}
let sn: u64 = s.ranges.len() as u64;
if sn >= 2 && sn <= 3 {
let u_ok: bool = 'find_6: { for ri in 0..sn {
let rg: Chars = s.ranges[ri as usize];
if rg.hi != rg.lo + 1 || rg.lo < 128 || rg.lo >= PAT_SCALARS || (rg.lo >= 55296 && rg.lo < 57344) {
break 'find_6 false;
}
}
true
 };
if u_ok {
let cur_n: u64 = acc.lits.len() as u64;
let mut open_cnt: u64 = 0;
for i in 0..cur_n {
let it = &acc.lits[i as usize];
if !it.stopped && it.bytes.len() as u64 + 4 <= TEDDY_MAX_AST_LIT_LEN {
open_cnt = open_cnt + 1;
}
}
if open_cnt > 0 && (cur_n - open_cnt) + open_cnt * sn <= TEDDY_MAX_LITERALS {
let mut next_lits: Vec<TeddyLit> = Vec::new();
for i in 0..cur_n {
let orig: TeddyLit = teddy_lit_clone(&acc.lits[i as usize]);
if orig.stopped || orig.bytes.len() as u64 + 4 > TEDDY_MAX_AST_LIT_LEN {
let mut kept: TeddyLit = orig;
kept.stopped = true;
kept.extra = true;
next_lits.push(kept);
} else {
for ri in 0..sn {
let enc: Str = rt::text::from_scalar(s.ranges[ri as usize].lo as u32);
let eb = enc.as_bytes();
let mut lit: TeddyLit = teddy_lit_clone(&orig);
for k in 0..eb.len() as u64 {
lit.bytes.push(eb[k as usize]);
}
next_lits.push(lit);
}
}
}
acc.lits = next_lits;
return;
}
}
}
let mut cls_bytes: [u8; 6] = [0u8; 6];
let mut cls_n: u64 = 0;
let mut cls_ok: bool = true;
for ri in 0..s.ranges.len() as u64 {
let rg: Chars = s.ranges[ri as usize];
if rg.hi > 128 || rg.hi - rg.lo > 6 - cls_n {
cls_ok = false;
break;
}
let mut c: u64 = rg.lo;
while c < rg.hi {
cls_bytes[cls_n as usize] = c as u8;
cls_n = cls_n + 1;
c = c + 1;
}
}
if cls_ok && cls_n >= 2 {
let cur_n: u64 = acc.lits.len() as u64;
let mut open_cnt: u64 = 0;
for i in 0..cur_n {
let it = &acc.lits[i as usize];
if !it.stopped && it.bytes.len() as u64 + 1 <= TEDDY_MAX_AST_LIT_LEN {
open_cnt = open_cnt + 1;
}
}
if open_cnt > 0 && (cur_n - open_cnt) + open_cnt * cls_n <= 16 {
let mut next_lits: Vec<TeddyLit> = Vec::new();
for i in 0..cur_n {
let orig: TeddyLit = teddy_lit_clone(&acc.lits[i as usize]);
if orig.stopped || orig.bytes.len() as u64 + 1 > TEDDY_MAX_AST_LIT_LEN {
let mut kept: TeddyLit = orig;
kept.stopped = true;
kept.extra = true;
next_lits.push(kept);
} else {
for k in 0..cls_n {
let cb: u8 = cls_bytes[k as usize];
let is_alpha: bool = (cb >= b'A' && cb <= b'Z') || (cb >= b'a' && cb <= b'z');
let mut lit: TeddyLit = teddy_lit_clone(&orig);
lit.bytes.push(cb);
if is_alpha {
lit.any_exact_alpha = true;
}
next_lits.push(lit);
}
}
}
acc.lits = next_lits;
return;
}
}
teddy_mark_extra(acc, true);
return;
}
if !atom.fold {
let enc: Str = rt::text::from_scalar(atom.scalar as u32);
let eb = enc.as_bytes();
let is_alpha: bool = (atom.scalar >= 65 && atom.scalar <= 90) || (atom.scalar >= 97 && atom.scalar <= 122);
let n: u64 = acc.lits.len() as u64;
for i in 0..n {
let mut lit: TeddyLit = teddy_lit_clone(&acc.lits[i as usize]);
if !lit.stopped {
if (lit.bytes.len() as u64 + eb.len() as u64) <= TEDDY_MAX_AST_LIT_LEN {
for k in 0..eb.len() as u64 {
lit.bytes.push(eb[k as usize]);
}
if is_alpha {
lit.any_exact_alpha = true;
}
} else {
lit.stopped = true;
lit.extra = true;
}
} else {
lit.extra = true;
}
acc.lits[i as usize] = lit;
}
} else {
let b_low: u8 = atom.scalar as u8;
let n: u64 = acc.lits.len() as u64;
for i in 0..n {
let mut lit: TeddyLit = teddy_lit_clone(&acc.lits[i as usize]);
if !lit.stopped {
if lit.bytes.len() as u64 + 1 <= TEDDY_MAX_AST_LIT_LEN {
lit.bytes.push(b_low);
lit.any_fold = true;
} else {
lit.stopped = true;
lit.extra = true;
}
} else {
lit.extra = true;
}
acc.lits[i as usize] = lit;
}
}
},
Part::Series(kids) => {
for k in 0..kids.len() as u64 {
if teddy_all_stopped(acc) {
if pf_bounds(parts, sets, kids[k as usize], depth + 1).dead {
acc.aborted = true;
return;
}
teddy_mark_extra(acc, true);
} else {
teddy_walk(parts, sets, kids[k as usize], acc, depth + 1);
if acc.aborted {
return;
}
}
}
},
Part::Choice(kids) => {
if kids.is_empty() {
return;
}
if kids.len() == 1 {
teddy_walk(parts, sets, kids[0], acc, depth + 1);
return;
}
if teddy_all_stopped(acc) {
if pf_bounds(parts, sets, id, depth).dead {
acc.aborted = true;
return;
}
teddy_mark_extra(acc, true);
return;
}
acc.has_choice = true;
let mut next_lits: Vec<TeddyLit> = Vec::new();
let cur_n: u64 = acc.lits.len() as u64;
for i in 0..cur_n {
let orig: TeddyLit = teddy_lit_clone(&acc.lits[i as usize]);
if orig.stopped {
let mut kept: TeddyLit = orig;
kept.extra = true;
next_lits.push(kept);
if next_lits.len() as u64 > TEDDY_MAX_LITERALS {
acc.aborted = true;
return;
}
} else {
for k in 0..kids.len() as u64 {
let mut sub: TeddyAcc = TeddyAcc { lits: vec![teddy_lit_clone(&orig)], aborted: false, has_choice: true, used_twin: acc.used_twin };
teddy_walk(parts, sets, kids[k as usize], &mut sub, depth + 1);
if sub.aborted {
acc.aborted = true;
return;
}
if sub.used_twin {
acc.used_twin = true;
}
for j in 0..sub.lits.len() as u64 {
next_lits.push(teddy_lit_clone(&sub.lits[j as usize]));
if next_lits.len() as u64 > TEDDY_MAX_LITERALS {
acc.aborted = true;
return;
}
}
}
}
}
acc.lits = next_lits;
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if pf_bounds(parts, sets, id, depth).dead {
acc.aborted = true;
return;
}
if *max == 0 {
return;
}
if *min == 0 {
teddy_mark_extra(acc, true);
return;
}
let take: u64 = if *min <= TEDDY_MAX_REPEAT_UNROLL {
*min
} else {
TEDDY_MAX_REPEAT_UNROLL
};
for _r in 0..take {
if teddy_all_stopped(acc) {
break;
}
teddy_walk(parts, sets, *body, acc, depth + 1);
if acc.aborted {
return;
}
}
if *max > *min || *min > take {
teddy_mark_extra(acc, true);
}
},
}
}

pub(crate) fn teddy_same_bytes(a: &[u8], b: &[u8], fold: bool) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
let ba: u8 = if fold {
a[i as usize].to_ascii_lowercase()
} else {
a[i as usize]
};
let bb: u8 = if fold {
b[i as usize].to_ascii_lowercase()
} else {
b[i as usize]
};
if ba != bb {
return false;
}
}
true
}

/// Extract a sound `2..=64` non-empty multi-literal `Teddy` prefilter from `parsed`, setting
/// `full = true` when those literals spell the exact entire pattern with no anchors or extra tail.
pub(crate) fn extract_teddy(parsed: &Parsed, wrap_word: bool, has_inner: bool) -> TeddyExtract {
if parsed.anchored {
return TeddyExtract { teddy: None, full: false };
}
let seed: TeddyLit = TeddyLit { bytes: Vec::new(), stopped: false, extra: false, any_fold: false, any_exact_alpha: false };
let mut acc: TeddyAcc = TeddyAcc { lits: vec![seed], aborted: false, has_choice: false, used_twin: false };
teddy_walk(&parsed.parts, &parsed.sets, parsed.root, &mut acc, 0);
let raw_n: u64 = acc.lits.len() as u64;
if acc.aborted || raw_n < TEDDY_MIN_LITERALS || raw_n > TEDDY_MAX_LITERALS || (acc.used_twin && !acc.has_choice && has_inner) {
return TeddyExtract { teddy: None, full: false };
}
let mut any_extra: bool = false;
let mut any_fold: bool = false;
let mut any_exact_alpha: bool = false;
for i in 0..raw_n {
let lit = &acc.lits[i as usize];
if lit.bytes.is_empty() {
return TeddyExtract { teddy: None, full: false };
}
if lit.extra {
any_extra = true;
}
if lit.any_fold {
any_fold = true;
}
if lit.any_exact_alpha {
any_exact_alpha = true;
}
}
let fold: bool = any_fold;
let fold_exact: bool = !any_fold || !any_exact_alpha;
let mut blob: Vec<u8> = Vec::new();
let mut off: Vec<u32> = Vec::new();
let mut len: Vec<u32> = Vec::new();
let mut uniq: u64 = 0;
let mut min_len: u64 = u64::MAX;
for i in 0..raw_n {
let lb = &acc.lits[i as usize].bytes;
let ls = &lb[..lb.len()];
let cur_blob = &blob[..blob.len()];
let dup: bool = 'find_28: { for j in 0..uniq {
let jo: u64 = off[j as usize] as u64;
let jl: u64 = len[j as usize] as u64;
if teddy_same_bytes(&cur_blob[jo as usize..(jo + jl) as usize], ls, fold) {
break 'find_28 true;
}
}
false
 };
if dup {
continue;
}
if (ls.len() as u64) < min_len {
min_len = ls.len() as u64;
}
off.push(blob.len() as u64 as u32);
len.push(ls.len() as u64 as u32);
for k in 0..ls.len() as u64 {
blob.push(if fold {
ls[k as usize].to_ascii_lowercase()
} else {
ls[k as usize]
});
}
uniq = uniq + 1;
}
if uniq < TEDDY_MIN_LITERALS || uniq > TEDDY_MAX_LITERALS {
return TeddyExtract { teddy: None, full: false };
}
let can_full: bool = !any_extra && fold_exact && !wrap_word && !parsed.anchored && !parsed.mixed_anchor && !parsed.has_multiline;
match teddy_build_flat(uniq, min_len, fold, blob, off, len) {
Some(td) => TeddyExtract { teddy: Some(td), full: can_full },
None => TeddyExtract { teddy: None, full: false },
}
}
