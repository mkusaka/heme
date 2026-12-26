//! Alternation plan selection (Teddy, Aho-Corasick, first-byte CSR, spans, pairs, quads).
use crate::*;

pub fn build_regex_teddy(
    needles: &[Vec<u8>],
    fold: bool,
    non_empty: usize,
) -> Option<heme_regex::Teddy> {
    if !(2..=64).contains(&non_empty) {
        return None;
    }
    if non_empty == needles.len() {
        return heme_regex::Teddy::from_vecs(needles, fold);
    }
    let mut filtered = Vec::with_capacity(non_empty);
    for i in 0..needles.len() {
        if !needles[i].is_empty() {
            filtered.push(needles[i].clone());
        }
    }
    heme_regex::Teddy::from_vecs(&filtered, fold)
}

/// Builds the wide Aho–Corasick automaton from `needles` in alternation order, or `None`
/// when a needle is not valid UTF-8 (never for a pattern-derived needle).
pub fn build_wide(needles: &[Vec<u8>], fold: bool) -> Option<heme_regex::AhoCorasick> {
    let mut strs = Vec::with_capacity(needles.len());
    for i in 0..needles.len() {
        let n = &needles[i][..];
        match to_str(n) {
            Ok(sv) => {
                strs.push(sv.clone());
            }
            Err(_) => {
                return None;
            }
        }
    }
    heme_regex::aho_build_fold(&strs, fold)
}

pub fn build_first_byte_csr(needles: &[Vec<u8>], fold: bool) -> (Vec<u32>, Vec<u32>) {
    let mut counts = vec![0; 256];
    let mut total: usize = 0;
    for i in 0..needles.len() {
        let h = &needles[i][..];
        if h.is_empty() {
            continue;
        }
        let b0: u8 = if fold { ascii_lower(h[0]) } else { h[0] };
        counts[b0 as usize] += 1;
        total += 1;
        if fold {
            let b1 = unfold_byte(b0);
            if b1 != b0 {
                counts[b1 as usize] += 1;
                total += 1;
            }
        }
    }
    let mut offs = Vec::with_capacity(257);
    let mut sum: u32 = 0;
    for b in 0..256 {
        offs.push(sum);
        sum += counts[b];
    }
    offs.push(sum);
    let mut cur = offs.clone();
    let mut idxs = vec![0; total];
    for i in 0..needles.len() {
        let h = &needles[i][..];
        if h.is_empty() {
            continue;
        }
        let b0: u8 = if fold { ascii_lower(h[0]) } else { h[0] };
        let p0 = cur[b0 as usize] as usize;
        idxs[p0] = i as u32;
        cur[b0 as usize] += 1;
        if fold {
            let b1 = unfold_byte(b0);
            if b1 != b0 {
                let p1 = cur[b1 as usize] as usize;
                idxs[p1] = i as u32;
                cur[b1 as usize] += 1;
            }
        }
    }
    // Keep ascending pattern index order inside each first-byte bucket for leftmost-first tie-breaking.
    (offs, idxs)
}

pub fn add_small(vals: &mut [u8; 5], n: &mut usize, v: u8) -> bool {
    for k in 0..*n {
        if vals[k] == v {
            return true;
        }
    }
    if *n >= 5 {
        return false;
    }
    vals[*n] = v;
    *n += 1;
    true
}

pub fn small_col_set(needles: &[Vec<u8>], col: usize, fold: bool) -> Option<[u8; 5]> {
    let mut vals: [u8; 5] = [0; 5];
    let mut n: usize = 0;
    for i in 0..needles.len() {
        let h = &needles[i][..];
        if h.is_empty() {
            continue;
        }
        if col >= h.len() {
            return None;
        }
        let v1: u8 = if fold { ascii_lower(h[col]) } else { h[col] };
        if !add_small(&mut vals, &mut n, v1) {
            return None;
        }
        if fold {
            let v2 = unfold_byte(v1);
            if v2 != v1 && !add_small(&mut vals, &mut n, v2) {
                return None;
            }
        }
    }
    if n == 0 {
        return None;
    }
    for k in n..5 {
        vals[k] = vals[0];
    }
    Some(vals)
}

pub fn small_set_weight(sa: &[u8; 5]) -> usize {
    let mut sw: usize = 0;
    for k in 0..5 {
        let dup = 'scan: {
            for j in 0..k {
                if sa[j] == sa[k] {
                    break 'scan true;
                }
            }
            false
        };
        if !dup {
            sw += heme_regex::BYTE_FREQ[sa[k] as usize] as usize;
        }
    }
    sw
}

pub fn best_set_range(
    needles: &[Vec<u8>],
    min_len: usize,
    fold: bool,
    skip_sc: Option<usize>,
) -> Option<SetRange> {
    if min_len < 2 {
        return None;
    }
    let cap: usize = if min_len < 8 { min_len } else { 8 };
    let mut best: Option<SetRange> = None;
    let mut best_score: Option<usize> = None;
    let mut col_spans: [Option<AltSpan>; 8] = [None; 8];
    for c in 0..cap {
        col_spans[c] = alt_span_col(needles, c, fold, 1);
    }
    for sc in 0..cap {
        if let Some(sk) = skip_sc
            && sc == sk
        {
            continue;
        }
        let sa = match small_col_set(needles, sc, fold) {
            Some(v) => v,
            None => {
                continue;
            }
        };
        let sw = small_set_weight(&sa);
        for rc in 0..cap {
            if rc == sc {
                continue;
            }
            let sp = match col_spans[rc] {
                Some(v) => v,
                None => {
                    continue;
                }
            };
            let score = sw * sp.weight;
            if sp.fold_mask != 0 || !improves(score, best_score) {
                continue;
            }
            best_score = Some(score);
            let mut has2 = false;
            let mut rc2: usize = 0;
            let mut lo2: u8 = 0;
            let mut sp2: u8 = 0;
            let mut w2: Option<usize> = None;
            for r2 in 0..cap {
                if r2 == sc || r2 == rc {
                    continue;
                }
                if let Some(s2) = col_spans[r2]
                    && s2.fold_mask == 0
                    && improves(s2.weight, w2)
                {
                    has2 = true;
                    rc2 = r2;
                    lo2 = s2.lo;
                    sp2 = s2.span;
                    w2 = Some(s2.weight);
                }
            }
            let mut mx: usize = if sc > rc { sc } else { rc };
            if has2 && rc2 > mx {
                mx = rc2;
            }
            best = Some(SetRange {
                set_col: sc,
                rng_col: rc,
                has_rng2: has2,
                rng2_col: rc2,
                max_col: mx,
                sa,
                lo: sp.lo,
                span: sp.span,
                lo2,
                span2: sp2,
            });
        }
    }
    if let Some(bs) = best_score
        && bs <= 1_500_000
    {
        best
    } else {
        None
    }
}

pub fn alt_span_col(
    needles: &[Vec<u8>],
    col: usize,
    fold: bool,
    min_distinct: usize,
) -> Option<AltSpan> {
    let mut all_alpha = fold;
    if fold {
        for i in 0..needles.len() {
            let h = &needles[i][..];
            if col >= h.len() || !is_ascii_alpha(h[col]) {
                all_alpha = false;
                break;
            }
        }
    }
    let fm: u8 = if all_alpha { 32 } else { 0 };
    let mut vals: Vec<u8> = Vec::new();
    for i in 0..needles.len() {
        let h = &needles[i][..];
        if col >= h.len() {
            return None;
        }
        let raw = h[col];
        if all_alpha {
            push_unique(&mut vals, ascii_lower(raw));
        } else if fold {
            let v = ascii_lower(raw);
            push_unique(&mut vals, v);
            push_unique(&mut vals, unfold_byte(v));
        } else {
            push_unique(&mut vals, raw);
        }
    }
    if vals.len() < min_distinct {
        return None;
    }
    let mut lo: usize = 127;
    let mut hi: usize = 0;
    for i in 0..vals.len() {
        let b = vals[i] as usize;
        if b < lo {
            lo = b;
        }
        if b > hi {
            hi = b;
        }
    }
    if hi >= 128 || hi - lo > 32 {
        return None;
    }
    let mut extra: usize = 0;
    let mut total: usize = 0;
    for b in lo..hi + 1 {
        let f: usize = if all_alpha {
            freq_fold(b as u8)
        } else {
            heme_regex::BYTE_FREQ[b] as usize
        };
        total += f;
        if !in_set(&vals[..], b as u8) {
            extra += f;
        }
    }
    if extra > 2000 {
        None
    } else {
        Some(AltSpan {
            lo: lo as u8,
            span: (hi - lo) as u8,
            fold_mask: fm,
            weight: total,
        })
    }
}

pub fn col_can_or32(needles: &[Vec<u8>], col: usize) -> bool {
    for i in 0..needles.len() {
        let h = &needles[i][..];
        if h.is_empty() {
            continue;
        }
        if col >= h.len() || h[col] >= 128 || ((h[col] & 32) == 0 && !is_ascii_alpha(h[col])) {
            return false;
        }
    }
    true
}

pub fn collect_pairs(
    needles: &[Vec<u8>],
    c0: usize,
    c1: usize,
    fm0: u8,
    fm1: u8,
    pa: &mut [u8; 8],
    pb: &mut [u8; 8],
    score: &mut usize,
) -> bool {
    let mut n: usize = 0;
    *score = 0;
    for i in 0..needles.len() {
        let h = &needles[i][..];
        if h.is_empty() {
            continue;
        }
        let va = h[c0] | fm0;
        let vb = h[c1] | fm1;
        let dup = 'scan: {
            for k in 0..n {
                if pa[k] == va && pb[k] == vb {
                    break 'scan true;
                }
            }
            false
        };
        if !dup {
            if n >= 8 {
                return false;
            }
            pa[n] = va;
            pb[n] = vb;
            n += 1;
            let fa: usize = if fm0 != 0 {
                freq_fold(va)
            } else {
                heme_regex::BYTE_FREQ[va as usize] as usize
            };
            let fb: usize = if fm1 != 0 {
                freq_fold(vb)
            } else {
                heme_regex::BYTE_FREQ[vb as usize] as usize
            };
            *score += fa * fb;
        }
    }
    if n == 0 {
        return false;
    }
    for k in n..8 {
        pa[k] = pa[0];
        pb[k] = pb[0];
    }
    true
}

pub fn best_pair_set(needles: &[Vec<u8>], min_len: usize, fold: bool) -> Option<PairSet> {
    if min_len < 2 {
        return None;
    }
    let cap: usize = if min_len < 8 { min_len } else { 8 };
    let mut best: Option<PairSet> = None;
    let mut best_score: Option<usize> = None;
    if !fold {
        let mut col_spans: [Option<AltSpan>; 8] = [None; 8];
        for c in 0..cap {
            col_spans[c] = alt_span_col(needles, c, false, 1);
        }
        for sc in 0..cap {
            let mut sa: [u8; 8] = [0; 8];
            let mut ns: usize = 0;
            let mut sw: usize = 0;
            let ok = 'scan: {
                for i in 0..needles.len() {
                    let h = &needles[i][..];
                    if h.is_empty() {
                        continue;
                    }
                    let v = h[sc];
                    let dup = 'scan2: {
                        for k in 0..ns {
                            if sa[k] == v {
                                break 'scan2 true;
                            }
                        }
                        false
                    };
                    if !dup {
                        if ns >= 8 {
                            break 'scan false;
                        }
                        sa[ns] = v;
                        ns += 1;
                        sw += heme_regex::BYTE_FREQ[v as usize] as usize;
                    }
                }
                true
            };
            if !ok || ns == 0 {
                continue;
            }
            for k in ns..8 {
                sa[k] = sa[0];
            }
            for rc in 0..cap {
                if rc == sc {
                    continue;
                }
                let sp = match col_spans[rc] {
                    Some(v) => v,
                    None => {
                        continue;
                    }
                };
                let score = sw * sp.weight;
                if sp.fold_mask != 0 || !improves(score, best_score) {
                    continue;
                }
                let mut pa: [u8; 8] = [0; 8];
                let mut pb: [u8; 8] = [0; 8];
                let mut ps_sc: usize = 0;
                let has_pair = collect_pairs(needles, sc, rc, 0, 0, &mut pa, &mut pb, &mut ps_sc);
                best_score = Some(score);
                best = Some(PairSet {
                    c0: sc,
                    c1: rc,
                    c2: 0,
                    c3: 0,
                    max_col: if sc > rc { sc } else { rc },
                    sa,
                    n_set: ns as u8,
                    lo: sp.lo,
                    span: sp.span,
                    has_fast: true,
                    pa,
                    pb,
                    pc: [0; 8],
                    pd: [0; 8],
                    fm0: 0,
                    fm1: 0,
                    has_pair,
                    has_trip: false,
                });
            }
        }
        if best.is_some()
            && let Some(bs) = best_score
            && bs <= 1_800_000
        {
            return best;
        }
    }
    let mut can_or: [bool; 8] = [false; 8];
    if fold {
        for c in 0..cap {
            can_or[c] = col_can_or32(needles, c);
        }
    }
    best = None;
    best_score = None;
    for c0 in 0..cap {
        let fm0: u8 = if fold {
            if can_or[c0] {
                32
            } else {
                continue;
            }
        } else {
            0
        };
        for c1 in c0 + 1..cap {
            let fm1: u8 = if fold {
                if can_or[c1] {
                    32
                } else {
                    continue;
                }
            } else {
                0
            };
            let mut pa: [u8; 8] = [0; 8];
            let mut pb: [u8; 8] = [0; 8];
            let mut sc: usize = 0;
            if collect_pairs(needles, c0, c1, fm0, fm1, &mut pa, &mut pb, &mut sc)
                && improves(sc, best_score)
            {
                best_score = Some(sc);
                best = Some(PairSet {
                    c0,
                    c1,
                    c2: 0,
                    c3: 0,
                    max_col: c1,
                    sa: [0; 8],
                    n_set: 0,
                    lo: 0,
                    span: 0,
                    has_fast: false,
                    pa,
                    pb,
                    pc: [0; 8],
                    pd: [0; 8],
                    fm0,
                    fm1,
                    has_pair: true,
                    has_trip: false,
                });
            }
        }
    }
    if let Some(ps) = best
        && cap >= 3
        && needles.len() <= 8
    {
        let mut ex: [usize; 2] = [0; 2];
        let mut ne: usize = 0;
        for c in 0..cap {
            if c != ps.c0 && c != ps.c1 && (!fold || can_or[c]) && ne < 2 {
                ex[ne] = c;
                ne += 1;
            }
        }
        if ne >= 1 {
            let c2 = ex[0];
            let c3: usize = if ne >= 2 { ex[1] } else { c2 };
            let fm = ps.fm0;
            let mut n: usize = 0;
            let mut qa: [u8; 8] = [0; 8];
            let mut qb: [u8; 8] = [0; 8];
            let mut qc: [u8; 8] = [0; 8];
            let mut qd: [u8; 8] = [0; 8];
            for i in 0..needles.len() {
                let h = &needles[i][..];
                if !h.is_empty() {
                    qa[n] = h[ps.c0] | fm;
                    qb[n] = h[ps.c1] | fm;
                    qc[n] = h[c2] | fm;
                    qd[n] = h[c3] | fm;
                    n += 1;
                }
            }
            for k in n..8 {
                qa[k] = qa[0];
                qb[k] = qb[0];
                qc[k] = qc[0];
                qd[k] = qd[0];
            }
            let mx: usize = if c3 > ps.max_col { c3 } else { ps.max_col };
            if n > 0 {
                return Some(PairSet {
                    c0: ps.c0,
                    c1: ps.c1,
                    c2,
                    c3,
                    max_col: mx,
                    sa: ps.sa,
                    n_set: 0,
                    lo: 0,
                    span: 0,
                    has_fast: false,
                    pa: qa,
                    pb: qb,
                    pc: qc,
                    pd: qd,
                    fm0: fm,
                    fm1: fm,
                    has_pair: true,
                    has_trip: true,
                });
            }
        }
    }
    best
}

pub fn best_small_pair(
    needles: &[Vec<u8>],
    min_len: usize,
    fold: bool,
    non_empty: usize,
    prefer_diff: bool,
) -> Option<SmallPair> {
    if min_len < 2 || !(2..=3).contains(&non_empty) {
        return None;
    }
    let mut idx: [usize; 3] = [0; 3];
    let mut k: usize = 0;
    for i in 0..needles.len() {
        if !needles[i].is_empty() && k < 3 {
            idx[k] = i;
            k += 1;
        }
    }
    let two = k == 2;
    let h0 = &needles[idx[0]][..];
    let h1 = &needles[idx[1]][..];
    let h2 = if two { h0 } else { &needles[idx[2]][..] };
    let cap: usize = if min_len < 16 { min_len } else { 16 };
    let mut best: Option<SmallPair> = None;
    let mut best_score: Option<usize> = None;
    let mut can_or: [bool; 16] = [false; 16];
    if fold {
        for c in 0..cap {
            can_or[c] = col_can_or32(needles, c);
        }
    }
    for c0 in 0..cap {
        let fm0: u8 = if fold {
            if can_or[c0] {
                32
            } else {
                continue;
            }
        } else {
            0
        };
        for c1 in c0 + 1..cap {
            let fm1: u8 = if fold {
                if can_or[c1] {
                    32
                } else {
                    continue;
                }
            } else {
                0
            };
            if prefer_diff
                && h0[c0] == h1[c0]
                && (two || h0[c0] == h2[c0])
                && h0[c1] == h1[c1]
                && (two || h0[c1] == h2[c1])
            {
                continue;
            }
            let mut pa: [u8; 8] = [0; 8];
            let mut pb: [u8; 8] = [0; 8];
            let mut sc: usize = 0;
            if collect_pairs(needles, c0, c1, fm0, fm1, &mut pa, &mut pb, &mut sc)
                && improves(sc, best_score)
            {
                best_score = Some(sc);
                best = Some(SmallPair {
                    c0,
                    c1,
                    c2: 0,
                    a0: h0[c0] | fm0,
                    b0: h0[c1] | fm1,
                    d0: 0,
                    a1: h1[c0] | fm0,
                    b1: h1[c1] | fm1,
                    d1: 0,
                    a2: h2[c0] | fm0,
                    b2: h2[c1] | fm1,
                    d2: 0,
                    fm0,
                    fm1,
                    two,
                    has_c2: false,
                });
            }
        }
    }
    if let Some(sp) = best
        && cap >= 3
    {
        let mut best_c2: Option<usize> = None;
        let mut best_w2: Option<usize> = None;
        for c in 0..cap {
            if c == sp.c0 || c == sp.c1 {
                continue;
            }
            if fold && !can_or[c] {
                continue;
            }
            let f0: usize = if fold {
                freq_fold(h0[c])
            } else {
                heme_regex::BYTE_FREQ[h0[c] as usize] as usize
            };
            let f1: usize = if fold {
                freq_fold(h1[c])
            } else {
                heme_regex::BYTE_FREQ[h1[c] as usize] as usize
            };
            let f2: usize = if two {
                0
            } else if fold {
                freq_fold(h2[c])
            } else {
                heme_regex::BYTE_FREQ[h2[c] as usize] as usize
            };
            let w = f0 + f1 + f2;
            if improves(w, best_w2) {
                best_w2 = Some(w);
                best_c2 = Some(c);
            }
        }
        if let Some(c2) = best_c2 {
            let fm2: u8 = if fold { 32 } else { 0 };
            return Some(SmallPair {
                c0: sp.c0,
                c1: sp.c1,
                c2,
                a0: sp.a0,
                b0: sp.b0,
                d0: h0[c2] | fm2,
                a1: sp.a1,
                b1: sp.b1,
                d1: h1[c2] | fm2,
                a2: sp.a2,
                b2: sp.b2,
                d2: h2[c2] | fm2,
                fm0: sp.fm0,
                fm1: sp.fm1,
                two,
                has_c2: true,
            });
        }
    }
    best
}

/// Computes the sum of `BYTE_FREQ` over the distinct bytes among `(b0, b1, b2, b3)`.
pub fn quad_col_freq(b0: u8, b1: u8, b2: u8, b3: u8) -> usize {
    let mut s = heme_regex::BYTE_FREQ[b0 as usize] as usize;
    if b1 != b0 {
        s += heme_regex::BYTE_FREQ[b1 as usize] as usize;
    }
    if b2 != b0 && b2 != b1 {
        s += heme_regex::BYTE_FREQ[b2 as usize] as usize;
    }
    if b3 != b0 && b3 != b1 && b3 != b2 {
        s += heme_regex::BYTE_FREQ[b3 as usize] as usize;
    }
    s
}

/// Builds a 4-branch exact `SmallQuad` choosing the pair `(c0, c1)` with lowest combined frequency
/// product (with `c0` the rarer single column), plus an optional 3rd filter column `c2`.
pub fn best_small_quad(needles: &[Vec<u8>], min_len: usize, non_empty: usize) -> Option<SmallQuad> {
    if min_len < 2 || non_empty != 4 {
        return None;
    }
    let mut idx: [usize; 4] = [0; 4];
    let mut k: usize = 0;
    for i in 0..needles.len() {
        if !needles[i].is_empty() {
            if k >= 4 {
                return None;
            }
            idx[k] = i;
            k += 1;
        }
    }
    if k != 4 {
        return None;
    }
    let h0 = &needles[idx[0]][..];
    let h1 = &needles[idx[1]][..];
    let h2 = &needles[idx[2]][..];
    let h3 = &needles[idx[3]][..];
    if h0.len() < min_len || h1.len() < min_len || h2.len() < min_len || h3.len() < min_len {
        return None;
    }
    let cap: usize = if min_len < 16 { min_len } else { 16 };
    let mut best_c0: usize = 0;
    let mut best_c1: usize = 1;
    let mut best_sc = usize::MAX;
    let mut found = false;
    for c0 in 0..cap {
        let a0 = h0[c0];
        let a1 = h1[c0];
        let a2 = h2[c0];
        let a3 = h3[c0];
        let fa0 = heme_regex::BYTE_FREQ[a0 as usize] as usize;
        let fa1 = heme_regex::BYTE_FREQ[a1 as usize] as usize;
        let fa2 = heme_regex::BYTE_FREQ[a2 as usize] as usize;
        let fa3 = heme_regex::BYTE_FREQ[a3 as usize] as usize;
        for c1 in c0 + 1..cap {
            let b0 = h0[c1];
            let b1 = h1[c1];
            let b2 = h2[c1];
            let b3 = h3[c1];
            let mut sc = fa0 * heme_regex::BYTE_FREQ[b0 as usize] as usize;
            if a1 != a0 || b1 != b0 {
                sc += fa1 * heme_regex::BYTE_FREQ[b1 as usize] as usize;
            }
            if (a2 != a0 || b2 != b0) && (a2 != a1 || b2 != b1) {
                sc += fa2 * heme_regex::BYTE_FREQ[b2 as usize] as usize;
            }
            if (a3 != a0 || b3 != b0) && (a3 != a1 || b3 != b1) && (a3 != a2 || b3 != b2) {
                sc += fa3 * heme_regex::BYTE_FREQ[b3 as usize] as usize;
            }
            if !found || sc < best_sc {
                found = true;
                best_sc = sc;
                best_c0 = c0;
                best_c1 = c1;
            }
        }
    }
    if !found {
        return None;
    }
    let w0 = quad_col_freq(h0[best_c0], h1[best_c0], h2[best_c0], h3[best_c0]);
    let w1 = quad_col_freq(h0[best_c1], h1[best_c1], h2[best_c1], h3[best_c1]);
    let (fc0, fc1, fw0) = if w1 < w0 {
        (best_c1, best_c0, w1)
    } else {
        (best_c0, best_c1, w0)
    };
    let rare_c0 = fw0 <= 128;
    let mut has_c2 = false;
    let mut fc2: usize = 0;
    let mut best_w2 = usize::MAX;
    if cap >= 3 {
        for c in 0..cap {
            if c == fc0 || c == fc1 {
                continue;
            }
            let wc = quad_col_freq(h0[c], h1[c], h2[c], h3[c]);
            if !has_c2 || wc < best_w2 {
                has_c2 = true;
                fc2 = c;
                best_w2 = wc;
            }
        }
    }
    Some(SmallQuad {
        c0: fc0,
        c1: fc1,
        c2: fc2,
        a0: h0[fc0],
        b0: h0[fc1],
        d0: if has_c2 { h0[fc2] } else { 0 },
        a1: h1[fc0],
        b1: h1[fc1],
        d1: if has_c2 { h1[fc2] } else { 0 },
        a2: h2[fc0],
        b2: h2[fc1],
        d2: if has_c2 { h2[fc2] } else { 0 },
        a3: h3[fc0],
        b3: h3[fc1],
        d3: if has_c2 { h3[fc2] } else { 0 },
        has_c2,
        rare_c0,
    })
}

#[inline]
pub fn trigram_freq(h: &[u8], c: usize) -> usize {
    heme_regex::BYTE_FREQ[h[c] as usize] as usize
        * heme_regex::BYTE_FREQ[h[c + 1] as usize] as usize
        * heme_regex::BYTE_FREQ[h[c + 2] as usize] as usize
}

/// Picks the contiguous 3-byte window `col..col + 3` (within the first 16 bytes) minimizing the
/// sum of per-needle `BYTE_FREQ` trigram products across four exact needles (`min_len >= 3`).
pub fn best_quad_trigram_col(h0: &[u8], h1: &[u8], h2: &[u8], h3: &[u8], min_len: usize) -> usize {
    if min_len <= 3 {
        return 0;
    }
    let max_c = (if min_len > 16 { 16 } else { min_len }) - 3;
    let mut best_c: usize = 0;
    let mut best_sc = usize::MAX;
    for c in 0..=max_c {
        let sc =
            trigram_freq(h0, c) + trigram_freq(h1, c) + trigram_freq(h2, c) + trigram_freq(h3, c);
        if sc < best_sc {
            best_sc = sc;
            best_c = c;
        }
    }
    best_c
}
