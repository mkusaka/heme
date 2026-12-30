//! `pkg/regex/pike/compile.blood`.
use crate::*;

/// Mutable builder accumulator for backwards Thompson lowering into `PikeOp`.
#[derive(Clone, Debug)]
pub(crate) struct PikeBuild {
pub(crate) ops: Vec<PikeOp>,
pub(crate) byte_sets: Vec<ByteMask256>,
pub(crate) raw_not_sets: Vec<Set>,
pub(crate) max_ops: u64,
pub(crate) over: bool,
pub(crate) raw_ill: bool,
pub(crate) strict_not: bool,
}

pub(crate) fn pike_add(b: &mut PikeBuild, op: PikeOp) -> u32 {
let id: u64 = b.ops.len() as u64;
if id >= b.max_ops {
b.over = true;
0
} else {
b.ops.push(op);
id as u32
}
}

pub(crate) fn pike_intern_byte_set(b: &mut PikeBuild, m: ByteMask256) -> u32 {
for i in 0..b.byte_sets.len() as u64 {
let e: ByteMask256 = b.byte_sets[i as usize];
if e.w0 == m.w0 && e.w1 == m.w1 && e.w2 == m.w2 && e.w3 == m.w3 {
return i as u32;
}
}
let id: u64 = b.byte_sets.len() as u64;
b.byte_sets.push(m);
id as u32
}

pub(crate) fn pike_emit_byte_range(b: &mut PikeBuild, lo: u8, hi_incl: u8, to: u32) -> u32 {
let mut m: ByteMask256 = byte_mask256_empty();
byte_mask256_set_range(&mut m, lo, hi_incl);
let sid: u32 = pike_intern_byte_set(b, m);
pike_add(b, PikeOp::ByteSym { set_id: sid, to })
}

pub(crate) fn pike_chain_alts(b: &mut PikeBuild, arms: &Vec<u32>, to: u32) -> u32 {
let n: u64 = arms.len() as u64;
if n == 0 {
let sid: u32 = pike_intern_byte_set(b, byte_mask256_empty());
return pike_add(b, PikeOp::ByteSym { set_id: sid, to });
}
let mut p: u32 = arms[(n - 1) as usize];
for k in 0..n - 1 {
p = pike_add(b, PikeOp::Fork { first: arms[(n - 2 - k) as usize], second: p });
}
p
}

/// Lower fixed-width UTF-8 scalar range `lo..=hi` (`total_w` in `2..=4`, `rem` bytes remaining)
/// back-to-front into a compact shared-suffix DAG of `PikeOp.ByteSym` instructions.
pub(crate) fn pike_lower_utf8_fixed(b: &mut PikeBuild, rem: u64, total_w: u64, lo: u64, hi: u64, to: u32) -> u32 {
if b.over {
return to;
}
if rem == 1 {
let tag: u8 = if total_w == 2 {
0xC0
} else if total_w == 3 {
0xE0
} else {
0xF0
};
return pike_emit_byte_range(b, tag | lo as u8, tag | hi as u8, to);
}
let mut arms: Vec<u32> = Vec::new();
let mut cur_lo: u64 = lo;
let mut cur_hi: u64 = hi;
let mut tail_arm: Option<u32> = None;
if (cur_lo & 63) != 0 {
let hi1: u64 = if (cur_lo | 63) < cur_hi {
cur_lo | 63
} else {
cur_hi
};
let sub_to: u32 = pike_emit_byte_range(b, 0x80 | (cur_lo & 63) as u8, 0x80 | (hi1 & 63) as u8, to);
arms.push(pike_lower_utf8_fixed(b, rem - 1, total_w, cur_lo >> 6, cur_lo >> 6, sub_to));
cur_lo = hi1 + 1;
}
if cur_lo <= cur_hi && (cur_hi & 63) != 63 {
let base_hi: u64 = cur_hi & (!63);
let lo2: u64 = if base_hi > cur_lo {
base_hi
} else {
cur_lo
};
let sub_to: u32 = pike_emit_byte_range(b, 0x80 | (lo2 & 63) as u8, 0x80 | (cur_hi & 63) as u8, to);
tail_arm = Some(pike_lower_utf8_fixed(b, rem - 1, total_w, cur_hi >> 6, cur_hi >> 6, sub_to));
if lo2 == 0 {
cur_lo = 1;
cur_hi = 0;
} else {
cur_hi = lo2 - 1;
}
}
if cur_lo <= cur_hi {
let mid_to: u32 = pike_emit_byte_range(b, 0x80, 0xBF, to);
arms.push(pike_lower_utf8_fixed(b, rem - 1, total_w, cur_lo >> 6, cur_hi >> 6, mid_to));
}
if let Some(ta) = tail_arm {
arms.push(ta);
}
pike_chain_alts(b, &arms, to)
}

pub(crate) fn pike_push_utf8_span(b: &mut PikeBuild, arms: &mut Vec<u32>, lo: u64, hi_excl: u64, to: u32) {
if lo >= hi_excl {
return;
}
if lo < 2048 {
let end2: u64 = if hi_excl < 2048 {
hi_excl
} else {
2048
};
arms.push(pike_lower_utf8_fixed(b, 2, 2, lo, end2 - 1, to));
}
let lo3: u64 = if lo > 2048 {
lo
} else {
2048
};
let hi3: u64 = if hi_excl < 65536 {
hi_excl
} else {
65536
};
if lo3 < hi3 {
if lo3 < 55296 {
let pre_hi: u64 = if hi3 < 55296 {
hi3
} else {
55296
};
if lo3 < pre_hi {
arms.push(pike_lower_utf8_fixed(b, 3, 3, lo3, pre_hi - 1, to));
}
}
if hi3 > 57344 {
let post_lo: u64 = if lo3 > 57344 {
lo3
} else {
57344
};
if post_lo < hi3 {
arms.push(pike_lower_utf8_fixed(b, 3, 3, post_lo, hi3 - 1, to));
}
}
}
if hi_excl > 65536 {
let lo4: u64 = if lo > 65536 {
lo
} else {
65536
};
let hi4: u64 = if hi_excl < PAT_SCALARS {
hi_excl
} else {
PAT_SCALARS
};
if lo4 < hi4 {
arms.push(pike_lower_utf8_fixed(b, 4, 4, lo4, hi4 - 1, to));
}
}
}

/// Split the one-byte members from the scalars that require UTF-8 lowering.
pub(crate) fn pike_byte_mask(s: &Set) -> (ByteMask256, bool) {
let mut one_b: ByteMask256 = byte_mask256_empty();
let mut wide = false;
for i in 0..s.ranges.len() as u64 {
let r: Chars = s.ranges[i as usize];
if r.hi > 128 && r.lo < PAT_SCALARS {
wide = true;
}
if r.lo < 128 {
let ahi: u64 = if r.hi < 128 {
r.hi
} else {
128
};
if r.lo < ahi {
byte_mask256_set_range(&mut one_b, r.lo as u8, (ahi - 1) as u8);
}
}
if r.hi > PAT_RAW_BASE {
let rlo: u64 = if r.lo > PAT_RAW_BASE {
r.lo
} else {
PAT_RAW_BASE
};
let rhi: u64 = if r.hi < PAT_RAW_END {
r.hi
} else {
PAT_RAW_END
};
if rlo < rhi {
byte_mask256_set_range(&mut one_b, (rlo - PAT_RAW_BASE + 128) as u8, (rhi - PAT_RAW_BASE + 127) as u8);
}
}
}
(one_b, wide)
}

/// Lower one `Set` (combining ASCII, multi-byte UTF-8 scalars, and raw high bytes) to `PikeOp.ByteSym`.
pub(crate) fn pike_lower_raw_sym(b: &mut PikeBuild, s: &Set, to: u32) -> u32 {
let mut arms: Vec<u32> = Vec::new();
let (one_b, wide) = pike_byte_mask(s);
if (one_b.w0 | one_b.w1 | one_b.w2 | one_b.w3) != 0 {
let sid: u32 = pike_intern_byte_set(b, one_b);
arms.push(pike_add(b, PikeOp::ByteSym { set_id: sid, to }));
}
if !wide {
return pike_chain_alts(b, &arms, to);
}
if b.raw_ill {
let mut ill_b: ByteMask256 = byte_mask256_empty();
for i in 0..s.ranges.len() as u64 {
let r: Chars = s.ranges[i as usize];
if r.hi > 0xdc80 && r.lo <= 0xdcff {
let ilo: u64 = if r.lo > 0xdc80 {
r.lo
} else {
0xdc80
};
let ihi: u64 = if r.hi <= 0xdcff {
r.hi
} else {
0xdd00
};
if ilo < ihi {
byte_mask256_set_range(&mut ill_b, (ilo - 0xdc00) as u8, (ihi - 0xdc01) as u8);
}
}
}
if (ill_b.w2 | ill_b.w3) != 0 {
let sid: u32 = pike_intern_byte_set(b, ill_b);
arms.push(pike_add(b, PikeOp::IllByteSym { set_id: sid, to }));
}
}
for i in 0..s.ranges.len() as u64 {
let r: Chars = s.ranges[i as usize];
if r.hi > 128 && r.lo < PAT_SCALARS {
let u_lo: u64 = if r.lo > 128 {
r.lo
} else {
128
};
let u_hi: u64 = if r.hi < PAT_SCALARS {
r.hi
} else {
PAT_SCALARS
};
pike_push_utf8_span(b, &mut arms, u_lo, u_hi, to);
}
}
pike_chain_alts(b, &arms, to)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PikeMode {
Raw,
Class { count: u64, all: u64, word_mask: u64 },
}

pub(crate) fn pike_add_raw_not(b: &mut PikeBuild, s: &Set, reject_ill: bool, to: u32) -> u32 {
let nid: u32 = b.raw_not_sets.len() as u64 as u32;
b.raw_not_sets.push(Set { ranges: rt::clone_vec(&s.ranges) });
pike_add(b, PikeOp::RawNot { set_id: nid, reject_ill, to })
}

/// Compile literal bytes or a large scalar alphabet into a byte-stepping `PikeProg`.
pub(crate) fn pike_compile_raw_prog(parsed: &Parsed, wrap_word: bool, wrap_unicode: bool, raw_inner: InnerSkip, max_ops: u64) -> Result<PikeProg, Refused> {
if parsed.raw_bytes && !wrap_word {
if let Some(prog) = counted_program(parsed, &Vec::new()) {
return Ok(prog);
}
}
pike_compile_prog(parsed, PikeMode::Raw, &Vec::new(), wrap_word, wrap_unicode, raw_inner, &[], max_ops)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum EmptyWb {
Blocked,
Empty,
ByteWb,
}

/// Classifies whether part `i` can accept empty at an interior UTF-8 continuation byte, and
/// whether any such path visits an ASCII `\B`, `\b{start-half}`, or `\b{end-half}`.
pub(crate) fn pat_empty_wb(parts: &Vec<Part>, sets: &Vec<Set>, strict_not: bool, i: u64) -> EmptyWb {
match &parts[i as usize] {
Part::Nothing => EmptyWb::Empty,
Part::WordBound { set, kind } => {
if matches!(*kind, WordBoundKind::NotBoundary | WordBoundKind::StartHalf | WordBoundKind::EndHalf) && !wb_unicode(&sets[*set as usize]) {
EmptyWb::ByteWb
} else {
EmptyWb::Blocked
}
},
Part::Not { set, unicode } => {
if strict_not && *unicode && !sets[*set as usize].ranges.is_empty() {
EmptyWb::Blocked
} else {
EmptyWb::Empty
}
},
Part::Capture { body, .. } => pat_empty_wb(parts, sets, strict_not, *body),
Part::Series(kids) => {
let mut state = EmptyWb::Empty;
for k in 0..kids.len() as u64 {
match pat_empty_wb(parts, sets, strict_not, kids[k as usize]) {
EmptyWb::Blocked => return EmptyWb::Blocked,
EmptyWb::ByteWb => { state = EmptyWb::ByteWb; },
EmptyWb::Empty => {},
}
}
state
},
Part::Choice(kids) => {
let mut state = EmptyWb::Blocked;
for k in 0..kids.len() as u64 {
match pat_empty_wb(parts, sets, strict_not, kids[k as usize]) {
EmptyWb::ByteWb => return EmptyWb::ByteWb,
EmptyWb::Empty => { state = EmptyWb::Empty; },
EmptyWb::Blocked => {},
}
}
state
},
Part::Repeat { body, min, max, .. } => {
if *max == 0 {
return EmptyWb::Empty;
}
let inner = pat_empty_wb(parts, sets, strict_not, *body);
if matches!(inner, EmptyWb::ByteWb) {
EmptyWb::ByteWb
} else if *min == 0 {
EmptyWb::Empty
} else {
inner
}
},
Part::Sym(_) | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(_) | Part::Atomic(_) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => EmptyWb::Blocked,
}
}

pub(crate) fn pike_has_names(names: &Vec<Str>) -> bool {
for i in 0..names.len() as u64 {
if !names[i as usize].is_empty() {
return true;
}
}
false
}

pub(crate) fn pike_clone_names(names: &Vec<Str>) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
buf_reserve(&mut out, names.len() as u64);
for i in 0..names.len() as u64 {
out.push(names[i as usize].clone());
}
out
}

/// 1-based capture group index matching `name`, or `None` if absent or empty.
pub(crate) fn pike_name_index(names: &Vec<Str>, name: &str) -> Option<u64> {
if name.is_empty() {
return None;
}
for i in 0..names.len() as u64 {
if names[i as usize] == *name {
return Some(i + 1);
}
}
None
}

/// Lower `Part` node `id` back-to-front with continuation `to`. The parser bounds both
/// group nesting and repeat nesting before recursive tree walks.
pub(crate) fn pike_lower(b: &mut PikeBuild, parts: &Vec<Part>, sets: &Vec<Set>, id: u64, mode: PikeMode, masks: &Vec<u64>, to: u32) -> u32 {
if b.over {
return to;
}
match &parts[id as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => {
b.over = true;
to
},
Part::Nothing => to,
Part::Sym(set) => match mode {
PikeMode::Raw => pike_lower_raw_sym(b, &sets[*set as usize], to),
PikeMode::Class { .. } => pike_add(b, PikeOp::Sym { mask: masks[*set as usize], to }),
},
Part::AtStart => pike_add(b, PikeOp::Assert { kind: AssertKind::StartText, to }),
Part::AtEnd => pike_add(b, PikeOp::Assert { kind: AssertKind::EndText, to }),
Part::LineStart(crlf) => pike_add(b, PikeOp::Assert { kind: AssertKind::StartLine(*crlf), to }),
Part::LineEnd(crlf) => pike_add(b, PikeOp::Assert { kind: AssertKind::EndLine(*crlf), to }),
// Intentional: Unicode-mode `(?!X)` rejects ill-formed UTF-8 (see `pat_strict_not`).
Part::Not { set, unicode } => match mode {
PikeMode::Raw => {
let s = &sets[*set as usize];
let reject_ill: bool = b.strict_not && *unicode && !s.ranges.is_empty();
pike_add_raw_not(b, s, reject_ill, to)
},
PikeMode::Class { all, .. } => {
let m: u64 = masks[*set as usize] ^ all;
{ let op = PikeOp::Ahead { mask: m, inv: !(b.strict_not && *unicode) || m == all, to }; pike_add(b, op) }
},
},
Part::WordBound { set, kind } => {
let s = &sets[*set as usize];
let uni: bool = !s.ranges.is_empty() && s.ranges[s.ranges.len() - 1].hi > 128;
match mode {
PikeMode::Raw => {
// `\b{start-half}` and `\b{end-half}` are the one-sided relations `PrevNotWord` and
// `NextNotWord` already model (start and end of input count as non-word).
if matches!(*kind, WordBoundKind::StartHalf) {
pike_add(b, PikeOp::RawPrevNotWord { unicode: uni, to })
} else if matches!(*kind, WordBoundKind::EndHalf) {
pike_add(b, PikeOp::RawNextNotWord { unicode: uni, to })
} else {
pike_add(b, PikeOp::RawWordBound { unicode: uni, kind: *kind, to })
}
},
PikeMode::Class { .. } => {
// `PrevNotWord` / `NextNotWord` are the Unicode halves: they refuse a stray ill-formed
// byte on that side. Under `(?-u)` a raw byte is simply a non-word byte, so the plain
// class relation `WordBound` is the right one there (`rg` matches `1..4` in
// `b"\xfffoo\xff"`).
if matches!(*kind, WordBoundKind::StartHalf) && uni {
pike_add(b, PikeOp::PrevNotWord { mask: masks[*set as usize], inv: false, to })
} else if matches!(*kind, WordBoundKind::EndHalf) && uni {
pike_add(b, PikeOp::NextNotWord { mask: masks[*set as usize], inv: false, to })
} else {
pike_add(b, PikeOp::WordBound { mask: masks[*set as usize], kind: *kind, unicode: uni, to })
}
},
}
},
Part::Capture { idx, name: _, body } => {
let close_slot: u16 = (*idx * 2 + 1) as u16;
let open_slot: u16 = (*idx * 2) as u16;
let after: u32 = pike_add(b, PikeOp::Save { slot: close_slot, to });
let inner: u32 = pike_lower(b, parts, sets, *body, mode, masks, after);
pike_add(b, PikeOp::Save { slot: open_slot, to: inner })
},
Part::Series(kids) => {
let mut p: u32 = to;
for k in 0..kids.len() as u64 {
p = pike_lower(b, parts, sets, kids[(kids.len() as u64 - 1 - k) as usize], mode, masks, p);
}
p
},
Part::Choice(kids) => {
if kids.is_empty() {
return to;
}
let mut p: u32 = pike_lower(b, parts, sets, kids[kids.len() - 1], mode, masks, to);
for k in 0..kids.len() as u64 - 1 {
let first: u32 = pike_lower(b, parts, sets, kids[(kids.len() as u64 - 2 - k) as usize], mode, masks, to);
p = pike_add(b, PikeOp::Fork { first, second: p });
}
p
},
Part::Repeat { body, min, max, possessive: is_pos, lazy } => {
if *max == 0 {
return to;
}
let mut exit: u32 = to;
if *is_pos {
if let Part::Sym(set) = &parts[*body as usize] {
match mode {
PikeMode::Raw => {
exit = pike_add_raw_not(b, &sets[*set as usize], false, to);
},
PikeMode::Class { all, .. } => {
let pm: u64 = masks[*set as usize];
if pm != 0 {
exit = pike_add(b, PikeOp::Ahead { mask: pm ^ all, inv: true, to });
}
},
}
}
}
if *max == u64::MAX {
let head: u32 = pike_add(b, PikeOp::Loop { first: exit, second: exit, exit });
let inner: u32 = pike_lower(b, parts, sets, *body, mode, masks, head);
if !b.over && (head as u64) < b.ops.len() as u64 {
let op: PikeOp = if *lazy {
PikeOp::Loop { first: exit, second: inner, exit }
} else {
PikeOp::Loop { first: inner, second: exit, exit }
};
b.ops[head as u64 as usize] = op;
}
// The last required copy IS the loop body. A separate copy would let a
// nullable body run fresh Save instructions at the same byte and overwrite
// the last consuming capture: (a*)+ on "aa" must capture "aa".
// A nullable star enters through its own Fork (lowering e* as (e+)?, matching
// RE2 and Rust regex): the first empty pass reaches the unvisited back-edge
// and can exit, while a repeat empty pass at the same byte is pruned at head.
let mut q = if *min == 0 {
if pat_least(parts, *body) == 0 {
let entry: PikeOp = if *lazy {
PikeOp::Fork { first: exit, second: inner }
} else {
PikeOp::Fork { first: inner, second: exit }
};
pike_add(b, entry)
} else {
head
}
} else {
inner
};
for _k in 1..*min {
q = pike_lower(b, parts, sets, *body, mode, masks, q);
}
q
} else {
let mut p: u32 = to;
for _k in 0..*max - *min {
let step: u32 = pike_lower(b, parts, sets, *body, mode, masks, p);
let op: PikeOp = if *lazy {
PikeOp::Fork { first: exit, second: step }
} else {
PikeOp::Fork { first: step, second: exit }
};
p = pike_add(b, op);
}
let mut q: u32 = p;
for _k in 0..*min {
q = pike_lower(b, parts, sets, *body, mode, masks, q);
}
q
}
},
}
}

pub(crate) fn pike_compile_prog(parsed: &Parsed, mode: PikeMode, masks: &Vec<u64>, wrap_word: bool, wrap_uni: bool, raw_inner: InnerSkip, ascii: &[u8], max_ops: u64) -> Result<PikeProg, Refused> {
let (is_raw, eof_cls, all_mask): (bool, u64, u64) = match mode {
PikeMode::Raw => (true, 0, 0),
PikeMode::Class { count, all, .. } => (false, count, all),
};
let raw_ill: bool = is_raw && parsed.raw_ill;
let mut b: PikeBuild = PikeBuild { ops: Vec::new(), byte_sets: Vec::new(), raw_not_sets: Vec::new(), max_ops, over: false, raw_ill, strict_not: pat_strict_not(parsed) };
let fin: u32 = pike_add(&mut b, PikeOp::Match);
let after_end: u32 = if wrap_word {
let op: PikeOp = match mode {
PikeMode::Raw => PikeOp::RawNextNotWord { unicode: wrap_uni, to: fin },
PikeMode::Class { word_mask, .. } => PikeOp::NextNotWord { mask: word_mask, inv: !wrap_uni, to: fin },
};
pike_add(&mut b, op)
} else {
fin
};
let body: u32 = pike_lower(&mut b, &parsed.parts, &parsed.sets, parsed.root, mode, masks, after_end);
let start: u32 = if wrap_word {
let op: PikeOp = match mode {
PikeMode::Raw => PikeOp::RawPrevNotWord { unicode: wrap_uni, to: body },
PikeMode::Class { word_mask, .. } => PikeOp::PrevNotWord { mask: word_mask, inv: !wrap_uni, to: body },
};
pike_add(&mut b, op)
} else {
body
};
if b.over {
return Err(Refused { from: 0, to: parsed.text_len, why: rt::text(&[&"the pattern exceeds the ", &max_ops, &" Pike instruction budget"]) });
}
let has_names = pike_has_names(&parsed.capture_names);
let lex: LeadExtract = if !parsed.anchored {
extract_lead(parsed, wrap_word)
} else {
LeadExtract { lead: LeadSkip::None, lit: Str::new() }
};
let skip: SkipKind = if !parsed.anchored {
extract_ast_skip(parsed)
} else {
SkipKind::None
};
let (inner, rev_inner) = resolve_inner(parsed, is_raw, masks, eof_cls, ascii, lex.lead, raw_inner);
// Keep raw_inner so a stronger LeadSkip that dropped it stays preferred over twin-only Teddy.
let suppress_twin: bool = !matches!(inner, InnerSkip::None) || !matches!(raw_inner, InnerSkip::None);
let tex: TeddyExtract = extract_teddy(parsed, wrap_word, suppress_twin);
let min_b: u64 = pf_bounds_mode(&parsed.parts, &parsed.sets, parsed.root, 0, parsed.raw_ill).min;
// ASCII `word: true` wraps nullable bodies in byte-level half-word boundaries; Unicode wrap blocks it.
let byte_empty_wb = !(wrap_word && wrap_uni) && parsed.builtin && !parsed.raw_ill && !parsed.anchored && (match pat_empty_wb(&parsed.parts, &parsed.sets, b.strict_not, parsed.root) {
EmptyWb::ByteWb => true,
EmptyWb::Empty => wrap_word,
EmptyWb::Blocked => false,
});
Ok(PikeProg { ops: b.ops, byte_sets: b.byte_sets, raw_not_sets: b.raw_not_sets, raw_bytes: is_raw, byte_mode: parsed.byte_mode || (is_raw && parsed.raw_bytes) || byte_empty_wb, byte_empty_wb, min_bytes: min_b, start, eof_cls, all_mask, anchored: parsed.anchored, captures: parsed.captures, names: pike_clone_names(&parsed.capture_names), has_names, lead: lex.lead, lead_lit: lex.lit, skip, inner, rev_inner, teddy: tex.teddy, teddy_full: tex.full, raw_ill, run: None, longest: false, accel_pc: 0xffff_ffff, accel_kind: 0, accel_len: 0, accel_sole_line: false, accel_lit: [0u8; 16] })
}

/// Compile `parsed` into a `PikeProg` reusing an already-computed alphabet partition.
pub(crate) fn pike_compile_prog_with_cap(parsed: &Parsed, masks: &Vec<u64>, count: u64, word_mask: u64, wrap_word: bool, wrap_uni: bool, raw_inner: InnerSkip, ascii: &[u8], max_ops: u64) -> Result<PikeProg, Refused> {
let all: u64 = if count + 1 >= 64 {
u64::MAX
} else {
(1u64 << (count + 1)) - 1
};
pike_compile_prog(parsed, PikeMode::Class { count, all, word_mask }, masks, wrap_word, wrap_uni, raw_inner, ascii, max_ops)
}
