//! Literal facts shared by Pike, Teddy, PatternInfo and the PCRE planner. All input
//! is resolved Part/Set data; no scanner needs to reinterpret inline flags or escapes.
use crate::*;

pub(crate) const LITERAL_LIMIT: usize = 64;

/// One exact ASCII literal byte extracted from a `Set`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ExactByte {
    pub(crate) ok: bool,
    pub(crate) b: u8,
    pub(crate) fold: bool,
}

/// Exact single ASCII byte, or exact ASCII uppercase/lowercase letter pair `{c, c + 32}`.
/// A Unicode folding that adds a third scalar (e.g. `ſ` or Kelvin `K`) has 3+ ranges and is
/// rejected here, keeping `(x | 32u8) == b` exact under both ASCII and full Unicode tables.
pub(crate) fn exact_ascii(s: &Set) -> ExactByte {
    let n = s.ranges.len();
    if n == 1 {
        let r = s.ranges[0];
        if r.lo < 128 && r.hi == r.lo + 1 {
            return ExactByte {
                ok: true,
                b: r.lo as u8,
                fold: false,
            };
        }
    } else if n == 2 {
        let r0 = s.ranges[0];
        let r1 = s.ranges[1];
        if r0.hi == r0.lo + 1
            && r1.hi == r1.lo + 1
            && r0.lo >= 65
            && r0.lo <= 90
            && r1.lo == r0.lo + 32
        {
            return ExactByte {
                ok: true,
                b: r1.lo as u8,
                fold: true,
            };
        }
    }
    ExactByte {
        ok: false,
        b: 0,
        fold: false,
    }
}

/// Raw high bytes are virtual code points, never UTF-8 literals.
pub(crate) fn literal_scalar(s: &Set) -> Option<usize> {
    if s.ranges.len() != 1 {
        return None;
    }
    let r = s.ranges[0];
    if r.hi != r.lo + 1 || r.lo >= PAT_SCALARS || (r.lo >= 55296 && r.lo < 57344) {
        return None;
    }
    Some(r.lo)
}

/// A zero width denotes a class that cannot be represented by a single literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FixedScalar {
    pub(crate) scalar: usize,
    pub(crate) width: usize,
    pub(crate) fold: bool,
}

pub(crate) fn fixed_scalar(s: &Set) -> FixedScalar {
    if let Some(c) = literal_scalar(s) {
        return FixedScalar {
            scalar: c,
            width: utf8_width(c),
            fold: false,
        };
    }
    let ascii = exact_ascii(s);
    if ascii.ok {
        return FixedScalar {
            scalar: ascii.b as usize,
            width: 1,
            fold: ascii.fold,
        };
    }
    FixedScalar {
        scalar: 0,
        width: 0,
        fold: false,
    }
}

/// The only non-ASCII orbits with exactly two ASCII case twins. The third
/// probe matches the leading UTF-8 byte; the verifier checks the scalar.
pub(crate) fn literal_twin(s: &Set) -> SkipKind {
    if s.ranges.len() != 3 {
        return SkipKind::None;
    }
    let upper = s.ranges[0];
    let lower = s.ranges[1];
    let wide = s.ranges[2];
    if upper.hi != upper.lo + 1 || lower.hi != lower.lo + 1 || wide.hi != wide.lo + 1 {
        return SkipKind::None;
    }
    if upper.lo == 'S' as usize && lower.lo == 's' as usize && wide.lo == 383 {
        return SkipKind::Byte3 {
            a: b'S',
            b: b's',
            c: 0xc5,
        };
    }
    if upper.lo == 'K' as usize && lower.lo == 'k' as usize && wide.lo == 8490 {
        return SkipKind::Byte3 {
            a: b'K',
            b: b'k',
            c: 0xe2,
        };
    }
    SkipKind::None
}

/// Only exact scalars make literal bytes. Never substitute U+FFFD for a raw byte or surrogate.
pub(crate) fn literal_push_scalar(c: usize, dst: &mut Vec<u8>) {
    if c >= PAT_SCALARS {
        return;
    }
    let mut bytes: [u8; 4] = [0; 4];
    let width = encode_utf8_at(&mut bytes, 0, c as u32).unwrap_or(0);
    for i in 0..width {
        dst.push(bytes[i]);
    }
}

pub(crate) fn literal_push(bytes: &mut Vec<u8>, fmask: &mut usize, fs: FixedScalar) {
    if fs.fold {
        *fmask |= 1 << bytes.len();
    }
    literal_push_scalar(fs.scalar, bytes);
}

/// Append `src` and its per-byte ASCII-fold mask onto `(dst, dst_fmask)`, stopping at `LITERAL_LIMIT`.
pub(crate) fn literal_append_masked(
    dst: &mut Vec<u8>,
    dst_fmask: &mut usize,
    src: &[u8],
    src_fmask: usize,
) {
    for i in 0..src.len() {
        let pos = dst.len();
        if pos >= LITERAL_LIMIT {
            break;
        }
        dst.push(src[i]);
        if ((src_fmask >> (i & 63)) & 1) != 0 {
            *dst_fmask |= 1 << pos;
        }
    }
}

/// Whether two masked literals have identical bytes and identical per-byte ASCII-fold masks.
#[inline]
pub(crate) fn literal_eq_masked(a: &[u8], af: usize, b: &[u8], bf: usize) -> bool {
    a.len() == b.len() && af == bf && a == b
}

/// A Pike lead may answer the entire match, so even a zero-width assertion prevents
/// a full hit. A UTF-8 probe is only a necessary condition, always verified by the VM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LiteralUse {
    Lead,
    Probe,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LiteralPrefix {
    pub(crate) bytes: Vec<u8>,
    pub(crate) fmask: usize,
    pub(crate) twin: SkipKind,
    pub(crate) extra: bool,
}

pub(crate) fn literal_prefix(
    parts: &[Part],
    sets: &[Set],
    id: usize,
    depth: usize,
    usage: LiteralUse,
) -> LiteralPrefix {
    let mut out = LiteralPrefix {
        bytes: Vec::new(),
        fmask: 0,
        twin: SkipKind::None,
        extra: false,
    };
    if !literal_walk(parts, sets, id, depth, usage, &mut out) {
        out.extra = true;
    }
    out
}

/// Return true only when the next sibling may extend this run. A positive lookahead
/// can supply a prefix, but never advances the cursor. No bytes cross a backreference.
pub(crate) fn literal_walk(
    parts: &[Part],
    sets: &[Set],
    id: usize,
    depth: usize,
    usage: LiteralUse,
    out: &mut LiteralPrefix,
) -> bool {
    let lead = matches!(usage, LiteralUse::Lead);
    if depth >= PCRE_MAX_AST_DEPTH || (lead && depth > PAT_DEPTH) {
        return false;
    }
    match &parts[id] {
        Part::Nothing => true,
        Part::AtStart
        | Part::AtEnd
        | Part::LineStart { .. }
        | Part::LineEnd { .. }
        | Part::StartSearch
        | Part::EndTextOptNl { .. }
        | Part::WordBound { .. }
        | Part::ResetStart
        | Part::Not { .. } => {
            out.extra = true;
            true
        }
        Part::Look { kind, body } => {
            out.extra = true;
            if matches!(*kind, PcreLookKind::PosAhead) && out.bytes.is_empty() {
                let _ = literal_walk(parts, sets, *body, depth + 1, usage, out);
                if !out.bytes.is_empty() {
                    return false;
                }
            }
            true
        }
        Part::Sym { set } => {
            let s = &sets[*set];
            let fs = fixed_scalar(s);
            if fs.width == 0 || (lead && fs.width != 1) {
                if lead && out.bytes.is_empty() {
                    out.twin = literal_twin(s);
                }
                if s.ranges.is_empty() {
                    out.bytes.clear();
                    out.fmask = 0;
                }
                return false;
            }
            if out.bytes.len() + fs.width > LITERAL_LIMIT {
                return false;
            }
            literal_push(&mut out.bytes, &mut out.fmask, fs);
            true
        }
        Part::Capture { body, .. } | Part::Atomic { body } => {
            literal_walk(parts, sets, *body, depth + 1, usage, out)
        }
        Part::Series { kids } => {
            for i in 0..kids.len() {
                if !literal_walk(parts, sets, kids[i], depth + 1, usage, out) {
                    return false;
                }
            }
            true
        }
        Part::Repeat { body, min, max, .. } => {
            if *min == 0 {
                return false;
            }
            let limit = if lead { LITERAL_LIMIT } else { 16 };
            let reps = if *min < limit { *min } else { limit };
            for _i in 0..reps {
                let before = out.bytes.len();
                if !literal_walk(parts, sets, *body, depth + 1, usage, out) {
                    return false;
                }
                if out.bytes.len() == before {
                    break;
                }
            }
            *min == *max && reps == *min
        }
        Part::Choice { kids } => {
            if kids.len() == 1 {
                return literal_walk(parts, sets, kids[0], depth + 1, usage, out);
            }
            // Pike hands choices to Teddy/Aho. PCRE can probe a common byte prefix
            // (possibly ending partway through a UTF-8 scalar) but cannot skip past it.
            if !lead && kids.len() > 1 && out.bytes.len() < LITERAL_LIMIT {
                literal_common(parts, sets, kids, depth + 1, out);
            }
            false
        }
        Part::Backref { .. } | Part::Grapheme => false,
    }
}

pub(crate) fn literal_common(
    parts: &[Part],
    sets: &[Set],
    kids: &[usize],
    depth: usize,
    out: &mut LiteralPrefix,
) {
    let first = literal_prefix(parts, sets, kids[0], depth, LiteralUse::Probe);
    let mut common = first.bytes.len();
    for k in 1..kids.len() {
        if common == 0 {
            return;
        }
        let arm = literal_prefix(parts, sets, kids[k], depth, LiteralUse::Probe);
        let mut i: usize = 0;
        while i < common && i < arm.bytes.len() {
            if first.bytes[i] != arm.bytes[i] || (((first.fmask ^ arm.fmask) >> i) & 1) != 0 {
                break;
            }
            i += 1;
        }
        common = i;
    }
    literal_append_masked(
        &mut out.bytes,
        &mut out.fmask,
        &(&first.bytes[..])[..common],
        first.fmask,
    );
}

/// Byte frequency estimate (lower = rarer), summing case twins when ASCII-folded.
#[inline(always)]
pub(crate) fn entry_freq(b: u8, fold: bool) -> usize {
    let f = BYTE_FREQ[b as usize] as usize;
    if fold && b.is_ascii_lowercase() {
        f + BYTE_FREQ[(b - 32) as usize] as usize
    } else {
        f
    }
}

/// Both scanners first probe the rarest byte. The PCRE verifier also favors spaced
/// probes; the Pike folded scanner prefers a different byte regardless of distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LiteralProbes {
    pub(crate) o1: usize,
    pub(crate) c1: u8,
    pub(crate) m1: u8,
    pub(crate) o2: usize,
    pub(crate) c2: u8,
    pub(crate) m2: u8,
    pub(crate) has_nl: bool,
    pub(crate) has_cr: bool,
    pub(crate) score: usize,
}

pub(crate) fn literal_probes(bytes: &[u8], fmask: usize, usage: LiteralUse) -> LiteralProbes {
    let n = bytes.len();
    let mut has_nl = false;
    let mut has_cr = false;
    let mut o1: usize = 0;
    let mut best_f1 = usize::MAX;
    for i in 0..n {
        let b = bytes[i];
        if b == b'\n' {
            has_nl = true;
        }
        if b == b'\r' {
            has_cr = true;
        }
        let fi = ((fmask >> (i & 63)) & 1) != 0;
        let fr = entry_freq(b, fi);
        if fr < best_f1 {
            best_f1 = fr;
            o1 = i;
        }
    }
    let mut o2: usize = if n > 1 {
        if o1 == 0 { n - 1 } else { 0 }
    } else {
        0
    };
    let mut best_f2 = usize::MAX;
    let b1: u8 = if n > 0 { bytes[o1] } else { 0 };
    let f1_bit = ((fmask >> (o1 & 63)) & 1) != 0;
    for i in 0..n {
        if i == o1 {
            continue;
        }
        let bi = bytes[i];
        let fi = ((fmask >> (i & 63)) & 1) != 0;
        if bi == b1 && (matches!(usage, LiteralUse::Lead) || fi == f1_bit) {
            continue;
        }
        let fr = entry_freq(bi, fi);
        let gap: usize = i.abs_diff(o1);
        let adj = if matches!(usage, LiteralUse::Lead) {
            fr
        } else {
            (fr * 4) / (if gap < 4 { gap } else { 4 })
        };
        if adj < best_f2 {
            best_f2 = adj;
            o2 = i;
        }
    }
    let c1: u8 = if n > 0 { bytes[o1] } else { 0 };
    let m1: u8 = if f1_bit { 32 } else { 0 };
    let c2: u8 = if n > 0 { bytes[o2] } else { 0 };
    let f2_bit = ((fmask >> (o2 & 63)) & 1) != 0;
    let m2: u8 = if f2_bit { 32 } else { 0 };
    let freq2: usize = if n >= 2 {
        entry_freq(c2, f2_bit)
    } else {
        best_f1
    };
    let score: usize = if n == 0 {
        usize::MAX
    } else if n == 1 {
        best_f1 * 16 + 100
    } else {
        let lcap: usize = if n > 12 { 12 } else { n };
        (best_f1 * freq2) / (lcap * 100) + best_f1 / lcap
    };
    LiteralProbes {
        o1,
        c1,
        m1,
        o2,
        c2,
        m2,
        has_nl,
        has_cr,
        score,
    }
}
