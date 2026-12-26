//! Pattern and regex engine compilation, multiline eligibility, and option cloning for `bgrep`.
use crate::*;

/// The matcher one query needs: a single literal, multiple fixed literals, or a compiled Unicode
/// regex DFA paired with an optional flat ASCII fast-path DFA.
#[derive(Clone, Debug)]
pub enum Engine {
    Literal {
        needle: Vec<u8>,
        fold: bool,
        fold_needle: Option<FoldNeedle>,
        probe: Option<LitScanProbe>,
        has_nl: bool,
    },
    Literals {
        plan: AltPlan,
        fold_needles: Vec<FoldNeedle>,
        has_empty: bool,
        probe: Option<LitScanProbe>,
        has_nl: bool,
        sk_teddy: Option<heme_regex::Teddy>,
    },
    Regex {
        matcher: heme_regex::Matcher,
        ascii_matcher: Option<heme_regex::Matcher>,
        anchor: Option<AnchorWindow>,
        lit_anchor: Option<LitAnchor>,
        hints: Vec<Vec<u8>>,
        hint_plan: Option<AltPlan>,
        req_lits: Vec<Vec<u8>>,
        req_fold: bool,
        hint_fold: bool,
        slice: LineSlice,
        fold: bool,
        has_lazy: bool,
        whole_buf_ok: bool,
        non_ascii_req: bool,
        dot_pair: Option<DotPair>,
        class_pair: Option<ClassPair>,
        anchored_matcher: Option<heme_regex::Matcher>,
        anchored_skip: usize,
        suffix_check: Option<SuffixCheck>,
        alt_req_plan: Option<AltPlan>,
        min_one: bool,
    },
    Pcre {
        matcher: heme_regex::PcreMatcher,
        fold: bool,
    },
}

/// A Unicode fold needle exists only while Unicode mode is on: under `--no-unicode` the literal
/// keeps its ASCII twin walk (`fold`), never the `ſ`/`K` one.
pub fn make_literal_engine(needle: Vec<u8>, fold: bool, no_unicode: bool) -> Engine {
    let fold_needle: Option<FoldNeedle> = if fold && !no_unicode && needs_uni_fold(&needle[..]) {
        build_fold_needle(&needle[..])
    } else {
        None
    };
    let nv = &needle[..];
    let probe: Option<LitScanProbe> = Some(make_lit_probe(nv, fold));
    let has_nl = find_byte(nv, 0, nv.len(), NL) < nv.len();
    Engine::Literal {
        needle,
        fold,
        fold_needle,
        probe,
        has_nl,
    }
}

pub fn make_literals_engine(
    needles: &[Vec<u8>],
    fold: bool,
    has_empty: bool,
    no_unicode: bool,
) -> Engine {
    let fold_needles = if fold && !no_unicode && any_needs_uni_fold(needles) {
        build_fold_needles(needles)
    } else {
        Vec::new()
    };
    let probe: Option<LitScanProbe> = if needles.len() == 1 {
        Some(make_lit_probe(&needles[0][..], fold))
    } else {
        None
    };
    let has_nl = if needles.len() == 1 {
        let n = &needles[0][..];
        find_byte(n, 0, n.len(), NL) < n.len()
    } else {
        false
    };
    let sk_teddy: Option<heme_regex::Teddy> = if fold
        && !no_unicode
        && needles.len() >= 2
        && all_needles_ascii(needles)
        && any_needs_uni_fold(needles)
    {
        build_sk_teddy(needles)
    } else {
        None
    };
    Engine::Literals {
        plan: AltPlan::build(needles, fold),
        fold_needles,
        has_empty,
        probe,
        has_nl,
        sk_teddy,
    }
}

/// Compact inline byte-range precheck (up to 6 fixed-offset ASCII ranges, narrowest first) run
/// before the anchored flat DFA in `drive_regex_prefix_anchored`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuffixCheck {
    pub exact: bool,
    pub min_len: u8,
    pub n: u8,
    pub offs: [u8; 6],
    pub los: [u8; 6],
    pub his: [u8; 6],
}

pub fn count_sk_bytes(nv: &[u8]) -> usize {
    let mut sk: usize = 0;
    for j in 0..nv.len() {
        let b = nv[j] | 32;
        if b == b's' || b == b'k' {
            sk += 1;
        }
    }
    sk
}

/// Expands pure-ASCII `-i` alternation needles across `s`/`S`/`ſ` and `k`/`K`/`K` in arm order
/// when the expanded set fits within Teddy's 64-literal budget.
pub fn build_sk_teddy(needles: &[Vec<u8>]) -> Option<heme_regex::Teddy> {
    let mut total: usize = 0;
    for i in 0..needles.len() {
        let nv = &needles[i][..];
        if nv.is_empty() {
            return None;
        }
        let sk = count_sk_bytes(nv);
        if sk > 6 || total + (1 << sk) > 64 {
            return None;
        }
        total += 1 << sk;
    }
    if total < 2 {
        return None;
    }
    let mut expanded = Vec::with_capacity(total);
    for i in 0..needles.len() {
        let nv = &needles[i][..];
        let sk = count_sk_bytes(nv);
        for mask in 0..(1 << sk) {
            let mut out = Vec::with_capacity(nv.len() + sk * 2);
            let mut bit: usize = 1;
            for j in 0..nv.len() {
                let b = nv[j];
                let lb = b | 32;
                if lb == b's' {
                    if (mask & bit) != 0 {
                        out.push(0xC5);
                        out.push(0xBF);
                    } else {
                        out.push(b's');
                    }
                    bit <<= 1;
                } else if lb == b'k' {
                    if (mask & bit) != 0 {
                        out.push(0xE2);
                        out.push(0x84);
                        out.push(0xAA);
                    } else {
                        out.push(b'k');
                    }
                    bit <<= 1;
                } else {
                    out.push(b);
                }
            }
            expanded.push(out);
        }
    }
    heme_regex::Teddy::from_vecs(&expanded, true)
}

pub fn is_quant_byte(b: u8) -> bool {
    b == b'?' || b == b'*' || b == b'+' || b == b'{'
}

pub fn is_class_range_special(b: u8) -> bool {
    b == b'\\' || b == b'[' || b == b']' || b == b'-' || b == b'&' || b == b'~'
}

/// Returns the index after the `[...]` class at `open`, tracking leading `]`, `[:...:]`, and nested depth.
pub fn skip_char_class(pat: &str, open: usize) -> Option<usize> {
    let mut i = open + 1;
    if i < pat.len() && pat.as_bytes()[i] == b'^' {
        i += 1;
    }
    let mut depth: usize = 1;
    let mut first = true;
    while i < pat.len() {
        let c = pat.as_bytes()[i];
        if c == b'\\' {
            i += if i + 1 < pat.len() { 2 } else { 1 };
            first = false;
            continue;
        }
        if c == b']' && !first {
            depth -= 1;
            i += 1;
            if depth == 0 {
                return Some(i);
            }
            first = false;
            continue;
        }
        if c == b'[' {
            if i + 1 < pat.len() && pat.as_bytes()[i + 1] == b':' {
                let mut j = i + 2;
                if j < pat.len() && pat.as_bytes()[j] == b'^' {
                    j += 1;
                }
                while j < pat.len() {
                    let b = pat.as_bytes()[j];
                    if b == b':' || b == b']' || b == b'[' || b == b'\n' {
                        break;
                    }
                    j += 1;
                }
                if j + 1 < pat.len() && pat.as_bytes()[j] == b':' && pat.as_bytes()[j + 1] == b']' {
                    i = j + 2;
                    first = false;
                    continue;
                }
            }
            depth += 1;
            first = true;
            i += 1;
            if i < pat.len() && pat.as_bytes()[i] == b'^' {
                i += 1;
            }
            continue;
        }
        first = false;
        i += 1;
    }
    None
}

/// Bit 0: unescaped top-level `|` at depth 0; bit 1: any `(?...)` other than `(?:...)` (`3u8` on malformed nesting).
pub fn q_scan_flags(q: &str) -> u8 {
    let mut i: usize = 0;
    let mut depth: usize = 0;
    let mut flags: u8 = 0;
    while i < q.len() {
        let c = q.as_bytes()[i];
        if c == b'\\' {
            i += if i + 1 < q.len() { 2 } else { 1 };
            continue;
        }
        if c == b'[' {
            let Some(nx) = skip_char_class(q, i) else {
                return 3;
            };
            i = nx;
            continue;
        }
        if c == b'(' {
            if i + 1 < q.len()
                && q.as_bytes()[i + 1] == b'?'
                && (i + 2 >= q.len() || q.as_bytes()[i + 2] != b':')
            {
                flags |= 2;
            }
            depth += 1;
        } else if c == b')' {
            if depth == 0 {
                return 3;
            }
            depth -= 1;
        } else if c == b'|' && depth == 0 {
            flags |= 1;
        }
        i += 1;
    }
    if depth != 0 { 3 } else { flags }
}

/// Extracts up to 6 leading fixed-offset ASCII byte ranges (narrowest first) from `body`.
pub fn try_build_suffix_check(body: &str, ascii_digits: bool) -> Option<SuffixCheck> {
    let mut sc = SuffixCheck {
        exact: false,
        min_len: 0,
        n: 0,
        offs: [0; 6],
        los: [0; 6],
        his: [0; 6],
    };
    let mut i: usize = 0;
    let mut pos: usize = 0;
    while i < body.len() && pos < 32 {
        let c = body.as_bytes()[i];
        let lo: u8;
        let hi: u8;
        if c == b'\\' && i + 1 < body.len() {
            let ec = body.as_bytes()[i + 1];
            if ec == b'd' && ascii_digits {
                lo = b'0';
                hi = b'9';
                i += 2;
            } else if is_regex_meta(ec) {
                lo = ec;
                hi = ec;
                i += 2;
            } else {
                break;
            }
        } else if c == b'[' && i + 2 < body.len() && body.as_bytes()[i + 1] != b'^' {
            let a = body.as_bytes()[i + 1];
            if !(32..127).contains(&a) || a == b'\\' || a == b'[' || a == b']' {
                break;
            }
            if body.as_bytes()[i + 2] == b']' {
                lo = a;
                hi = a;
                i += 3;
            } else if i + 4 < body.len()
                && body.as_bytes()[i + 2] == b'-'
                && body.as_bytes()[i + 4] == b']'
            {
                let b = body.as_bytes()[i + 3];
                if b >= a && b < 127 && !is_class_range_special(a) && !is_class_range_special(b) {
                    lo = a;
                    hi = b;
                    i += 5;
                } else {
                    break;
                }
            } else {
                break;
            }
        } else if (32..127).contains(&c) && !is_regex_meta(c) {
            lo = c;
            hi = c;
            i += 1;
        } else {
            break;
        }
        let mut min_rep: usize = 1;
        let mut is_var = false;
        if i < body.len() {
            let qc = body.as_bytes()[i];
            if qc == b'?' || qc == b'*' {
                break;
            }
            if qc == b'+' {
                is_var = true;
                i += 1;
                if i < body.len() && body.as_bytes()[i] == b'?' {
                    i += 1;
                }
                if i < body.len() && is_quant_byte(body.as_bytes()[i]) {
                    return None;
                }
            } else if qc == b'{' {
                let mut k = i + 1;
                let mut mv: usize = 0;
                let mut saw = false;
                while k < body.len() && body.as_bytes()[k] >= b'0' && body.as_bytes()[k] <= b'9' {
                    saw = true;
                    if mv <= 32 {
                        mv = mv * 10 + (body.as_bytes()[k] - b'0') as usize;
                    }
                    k += 1;
                }
                if !saw || mv == 0 || mv > 32 {
                    break;
                }
                if k < body.len() && body.as_bytes()[k] == b',' {
                    is_var = true;
                    k += 1;
                    while k < body.len() && body.as_bytes()[k] >= b'0' && body.as_bytes()[k] <= b'9'
                    {
                        k += 1;
                    }
                }
                if k >= body.len() || body.as_bytes()[k] != b'}' {
                    break;
                }
                min_rep = mv;
                i = k + 1;
                if i < body.len() && body.as_bytes()[i] == b'?' {
                    i += 1;
                }
                if i < body.len() && is_quant_byte(body.as_bytes()[i]) {
                    return None;
                }
            }
        }
        let span = hi - lo;
        for _r in 0..min_rep {
            if pos >= 32 {
                break;
            }
            let cnt = sc.n as usize;
            let mut ins = cnt;
            while ins > 0 && (sc.his[ins - 1] - sc.los[ins - 1]) > span {
                ins -= 1;
            }
            if ins < 6 {
                let mut j: usize = if cnt < 6 { cnt } else { 5 };
                while j > ins {
                    sc.offs[j] = sc.offs[j - 1];
                    sc.los[j] = sc.los[j - 1];
                    sc.his[j] = sc.his[j - 1];
                    j -= 1;
                }
                sc.offs[ins] = pos as u8;
                sc.los[ins] = lo;
                sc.his[ins] = hi;
                if cnt < 6 {
                    sc.n = (cnt + 1) as u8;
                }
            }
            pos += 1;
        }
        if is_var {
            break;
        }
    }
    if sc.n == 0 {
        None
    } else {
        sc.min_len = pos as u8;
        sc.exact = i == body.len() && sc.n as usize == pos;
        Some(sc)
    }
}

pub fn non_ascii_skip_sound(required: bool, matcher: &heme_regex::Matcher) -> bool {
    if !required {
        return false;
    }
    let mut asc = Vec::with_capacity(128);
    for b in 0..128usize {
        asc.push(b as u8);
    }
    !heme_regex::is_match_bytes(matcher, &asc[..])
}

/// Parses a pattern for the engine: the pinned Unicode tables by default, and the runtime byte
/// mode under `--no-unicode`, where `.` and negated classes step single bytes, `\xFF` names the
/// raw byte, and `\w`, `\d`, `\s`, `\b` and `(?i)` cover ASCII only (an inline `(?u)` re-enables
/// Unicode).
pub fn parse_engine(
    text: &str,
    no_unicode: bool,
) -> Result<heme_regex::Parsed, heme_regex::Refused> {
    if no_unicode {
        heme_regex::parse_runtime_bytes(text)
    } else {
        heme_regex::parse_runtime(text)
    }
}

/// Returns `(min_freq, second_min_freq)` for `lit` under `regex.BYTE_FREQ` (lower is rarer).
pub fn lit_min_freqs(lit: &[u8], fold: bool) -> (usize, usize) {
    let mut m1 = usize::MAX;
    let mut m2 = usize::MAX;
    for i in 0..lit.len() {
        let b = lit[i];
        let f: usize = if fold {
            freq_fold(b)
        } else {
            heme_regex::BYTE_FREQ[b as usize] as usize
        };
        if f < m1 {
            m2 = m1;
            m1 = f;
        } else if f < m2 {
            m2 = f;
        }
    }
    (m1, m2)
}

/// Whether `cand` is strictly rarer than `cur` by rarest byte, second-rarest byte, then length.
pub fn lit_is_rarer(cand: &[u8], cand_fold: bool, cur: &[u8], cur_fold: bool) -> bool {
    let (c1, c2) = lit_min_freqs(cand, cand_fold);
    let (r1, r2) = lit_min_freqs(cur, cur_fold);
    if c1 != r1 {
        return c1 < r1;
    }
    if c2 != r2 {
        return c2 < r2;
    }
    cand.len() > cur.len()
}

/// Order-independent equality of two literal arm sets.
pub fn alts_equal(a: &[Vec<u8>], b: &[Vec<u8>]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        let av = &a[i][..];
        let found = 'scan: {
            for j in 0..b.len() {
                let bv = &b[j][..];
                if av == bv {
                    break 'scan true;
                }
            }
            false
        };
        if !found {
            return false;
        }
    }
    for i in 0..b.len() {
        let bv = &b[i][..];
        let found = 'scan2: {
            for j in 0..a.len() {
                let av = &a[j][..];
                if av == bv {
                    break 'scan2 true;
                }
            }
            false
        };
        if !found {
            return false;
        }
    }
    true
}

/// Whether every candidate arm starts with at least one non-empty hint.
pub fn alts_share_hint_prefix(cands: &[Vec<u8>], hints: &[Vec<u8>]) -> bool {
    for i in 0..cands.len() {
        let cv = &cands[i][..];
        let ok = 'scan: {
            for j in 0..hints.len() {
                let hv = &hints[j][..];
                if !hv.is_empty() && cv.len() >= hv.len() && &cv[..hv.len()] == hv {
                    break 'scan true;
                }
            }
            false
        };
        if !ok {
            return false;
        }
    }
    true
}

/// Picks the best required-literal alternation set (`2..=8` arms) for a regex hint plan:
/// disjoint from the hint prefix first, then fewer arms, then the rarer worst arm.
pub fn pick_alt_req_plan(sets: &[Vec<String>], hints: &[Vec<u8>]) -> Option<AltPlan> {
    let mut best_plan: Option<AltPlan> = None;
    let mut best_disjoint = false;
    let mut best_n: usize = 0;
    let mut best_f: usize = 0;
    let mut have = false;
    for i in 0..sets.len() {
        let set = sets[i].clone();
        let n = set.len();
        if !(2..=8).contains(&n) {
            continue;
        }
        let mut bs = Vec::with_capacity(n);
        for a in &set {
            bs.push(a.as_bytes().to_vec());
        }
        let mut worst_f: usize = 0;
        for k in 0..bs.len() {
            let bv = &bs[k][..];
            let (f1, _f2) = lit_min_freqs(bv, false);
            if f1 > worst_f {
                worst_f = f1;
            }
        }
        if any_has_nl(&bs) || alts_equal(&bs[..], hints) {
            continue;
        }
        let disjoint = !alts_share_hint_prefix(&bs[..], hints);
        let beats = if !have {
            true
        } else if disjoint != best_disjoint {
            disjoint
        } else if n != best_n {
            n < best_n
        } else if worst_f != best_f {
            worst_f < best_f
        } else {
            false
        };
        if beats {
            let ap = AltPlan::build(&bs, false);
            if !ap.each {
                best_plan = Some(ap);
                best_disjoint = disjoint;
                best_n = n;
                best_f = worst_f;
                have = true;
            }
        }
    }
    best_plan
}

pub fn compile_regex_engine(
    q: &str,
    fold: bool,
    word: bool,
    opts: &Options,
) -> Result<Engine, heme_regex::Refused> {
    let no_unicode = query_no_unicode(opts);
    // `--null-data` searches one NUL record as a single haystack, so `^`/`$` are record anchors:
    // the line-shaped `^lit`/`lit$`/`-x` shortcuts (which accept a record-inner newline as a
    // boundary) must stay off or `^bbb` would match inside `aaa\nbbb`.
    let line_anchors = !opts.null_data;
    let parsed = parse_engine(q, no_unicode)?;
    let info = parsed.info();
    let has_lazy = info.has_lazy;
    let mixed_or_multi = info.mixed_anchor || info.has_multiline;
    let wq = if word {
        format!("(?:{q})")
    } else {
        q.to_string()
    };
    let text = if fold { format!("(?i){wq}") } else { wq };
    // For boolean presence, lazy quantifiers recognize the same language as greedy; clearing
    // `has_lazy` lets `pkg/regex` build the flat DFA while keeping lazy ops in `prog` for PikeVM.
    let matcher = if word {
        heme_regex::Matcher::compile(
            &text,
            heme_regex::CompileOptions {
                unicode: !no_unicode,
                word: true,
                budget: heme_regex::BudgetMode::Runtime,
                ..heme_regex::CompileOptions::default()
            },
        )?
    } else if !mixed_or_multi && has_lazy {
        let mut p = if !fold {
            parsed.clone()
        } else {
            parse_engine(&text, no_unicode)?
        };
        p.clear_lazy();
        match heme_regex::Matcher::from_parsed(
            &p,
            heme_regex::CompileOptions {
                budget: heme_regex::BudgetMode::Runtime,
                ..heme_regex::CompileOptions::default()
            },
        ) {
            Ok(v) => v,
            Err(heme_regex::Refused { .. }) => heme_regex::Matcher::from_parsed(
                &parse_engine(&text, no_unicode)?,
                heme_regex::CompileOptions {
                    budget: heme_regex::BudgetMode::Runtime,
                    ..heme_regex::CompileOptions::default()
                },
            )?,
        }
    } else if !fold {
        heme_regex::Matcher::from_parsed(
            &parsed,
            heme_regex::CompileOptions {
                budget: heme_regex::BudgetMode::Runtime,
                ..heme_regex::CompileOptions::default()
            },
        )?
    } else {
        heme_regex::Matcher::from_parsed(
            &parse_engine(&text, no_unicode)?,
            heme_regex::CompileOptions {
                budget: heme_regex::BudgetMode::Runtime,
                ..heme_regex::CompileOptions::default()
            },
        )?
    };
    let mut ascii_matcher: Option<heme_regex::Matcher> = if !no_unicode
        && !mixed_or_multi
        && !matcher.has_fast_wide_class()
        && !matcher.uses_pike()
        && info.allows_ascii_fast
    {
        (|| -> Result<Option<heme_regex::Matcher>, heme_regex::Refused> {
            let am = compile_ascii_matcher(&text, word, has_lazy)?;
            if am.uses_pike() {
                Ok(None)
            } else {
                Ok(Some(am))
            }
        })()
        .unwrap_or(None)
    } else {
        None
    };
    // Derive required literals and non-ASCII facts from the folded tree when `fold` is active.
    let folded_info;
    let eff_info = if fold {
        folded_info = parse_engine(&text, no_unicode)?.info();
        &folded_info
    } else {
        &info
    };
    let mut req_lits = Vec::with_capacity(eff_info.required_literals.len());
    let mut req_fold = false;
    for rl in &eff_info.required_literals {
        req_lits.push(rl.text.as_bytes().to_vec());
        if rl.fold {
            req_fold = true;
        }
    }
    let mut hints = Vec::with_capacity(info.lead_literals.len());
    for h in &info.lead_literals {
        hints.push(h.as_bytes().to_vec());
    }
    let mut hint_fold = fold;
    let mut used_req_as_hints = false;
    if hints.is_empty() && !req_lits.is_empty() && !any_has_nl(&req_lits) {
        // Use sound inner/folded required literals (e.g. `_SUSPEND`, `(?i)\bTODO(`) as a
        // full-line SIMD prefilter whenever no leading literal was available.
        let mut min_req = req_lits[0].len();
        for rl in &req_lits {
            if rl.len() < min_req {
                min_req = rl.len();
            }
        }
        if min_req >= 2 {
            for rl in &req_lits {
                hints.push(rl.to_vec());
            }
            hint_fold = req_fold;
            used_req_as_hints = true;
        }
    } else if hints.len() == 1
        && req_lits.len() == 1
        && !any_has_nl(&req_lits)
        && req_lits[0].len() >= 2
        && (!req_fold || hint_fold)
        && lit_is_rarer(&req_lits[0][..], req_fold, &hints[0][..], hint_fold)
    {
        hints.clear();
        hints.push(req_lits[0].clone());
        hint_fold = req_fold;
        used_req_as_hints = true;
    }
    let hint_plan: Option<AltPlan> =
        if hints.len() >= 2 && hints.len() <= 256 && !any_has_nl(&hints) {
            Some(AltPlan::build(&hints, hint_fold))
        } else {
            None
        };
    let slice = if used_req_as_hints {
        LineSlice::FullLine
    } else if info.anchored_start {
        LineSlice::Anchored
    } else if mixed_or_multi
        || word
        || q.contains("\\b")
        || q.contains("\\B")
        || q.contains("\\<")
        || q.contains("\\>")
    {
        LineSlice::FullLine
    } else {
        LineSlice::Tail
    };
    let short_hint = hints.is_empty() || (hints.len() == 1 && hints[0].len() == 1);
    let whole_ok = !word
        && !opts.word
        && !opts.line_regexp
        && !opts.crlf
        && !info.anchored_start
        && !matcher.is_anchored();
    let dot_pair: Option<DotPair> = if !no_unicode
        && !opts.multiline
        && !opts.null_data
        && !info.can_match_newline
        && !mixed_or_multi
        && !info.has_lookaround
        && !matches!(matcher.prefilter(), heme_regex::Prefilter::Pair { .. })
        && short_hint
    {
        try_build_dot_pair(q, fold).map(|dp| DotPair {
            whole: dp.whole && whole_ok,
            ..dp
        })
    } else {
        None
    };
    let class_pair: Option<ClassPair> = if (!no_unicode || !fold)
        && !opts.multiline
        && !opts.null_data
        && !info.can_match_newline
        && !mixed_or_multi
        && !info.has_lookaround
        && dot_pair.is_none()
        && !matches!(matcher.prefilter(), heme_regex::Prefilter::Pair { .. })
        && short_hint
    {
        try_build_class_pair(q, fold).map(|cp| ClassPair {
            whole: cp.whole && whole_ok,
            ..cp
        })
    } else {
        None
    };
    if ascii_matcher.is_none()
        && matcher.has_fast_wide_class()
        && dot_pair.is_none()
        && class_pair.is_none()
        && !no_unicode
        && !mixed_or_multi
        && !matcher.uses_pike()
        && info.allows_ascii_fast
        && !matches!(matcher.prefilter(), heme_regex::Prefilter::Pair { .. })
        && short_hint
    {
        let pair_am: Option<heme_regex::Matcher> =
            (|| -> Result<Option<heme_regex::Matcher>, heme_regex::Refused> {
                let am = compile_ascii_matcher(&text, word, has_lazy)?;
                if !am.uses_pike() && matches!(am.prefilter(), heme_regex::Prefilter::Pair { .. }) {
                    Ok(Some(am))
                } else {
                    Ok(None)
                }
            })()
            .unwrap_or(None);
        ascii_matcher = pair_am;
    }
    let anchor: Option<AnchorWindow> =
        if !line_anchors || info.anchored_start || mixed_or_multi || word {
            None
        } else {
            try_build_anchor_window(q, fold)
        };
    let lit_anchor: Option<LitAnchor> = if !line_anchors || info.mixed_anchor {
        None
    } else {
        try_build_lit_anchor(q, fold)
    };
    let non_empty = !heme_regex::is_match_bytes(&matcher, b"");
    let min_one = non_empty
        && !q.contains("\\b")
        && !q.contains("\\B")
        && !q.contains("\\<")
        && !q.contains("\\>");
    let whole_buf_ok = !info.can_match_newline
        && !info.anchored_start
        && !mixed_or_multi
        && !word
        && (matcher.has_flat_dfa() || matcher.teddy_is_full())
        && parsed.allows_whole_buf()
        && non_empty;
    // `(?i)` folds `ſ` to `s`/`S` and `K` to `k`/`K`, so the fact must be read from
    // the folded tree the matcher runs; the unfolded one would skip the ASCII file that matches.
    let required_non_ascii = if no_unicode {
        false
    } else {
        eff_info.required_non_ascii_atom
    };
    let non_ascii_req = whole_buf_ok && non_ascii_skip_sound(required_non_ascii, &matcher);
    let anchored_ok = hints.len() == 1
        && matches!(slice, LineSlice::Tail)
        && !matcher.is_anchored()
        && !info.anchored_start
        && !info.can_match_newline
        && !mixed_or_multi
        && !word
        && !opts.line_regexp
        && !has_lazy
        && !opts.crlf
        && !fold
        && !hint_fold
        && hints[0].len() >= 2
        && is_ascii(&hints[0][..])
        && !q.contains("^")
        && !q.contains("$")
        && !q.contains("\\z")
        && !q.contains("\\Z")
        && !q.contains("\\A")
        && !q.contains("\\G")
        && !q.contains("\\b")
        && !q.contains("\\B")
        && (q_scan_flags(q) & 2) == 0;
    let mut anchored_skip: usize = 0;
    let mut suffix_check: Option<SuffixCheck> = None;
    let alt_req_plan: Option<AltPlan> = if !hints.is_empty()
        && !mixed_or_multi
        && !fold
        && !hint_fold
        && !opts.fixed
        && opts.patterns.len() <= 1
        && !opts.multiline
        && !opts.null_data
        && !opts.line_regexp
        && !opts.crlf
    {
        pick_alt_req_plan(&parsed.required_literal_sets(), &hints)
    } else {
        None
    };
    let anchored_matcher: Option<heme_regex::Matcher> = if anchored_ok {
        let hv = &hints[0][..];
        let hlen = hv.len();
        let no_top_alt = (q_scan_flags(q) & 1) == 0;
        let mut plain_pref = q.len() > hlen && no_top_alt;
        if plain_pref {
            let mut k: usize = 0;
            while k < hlen {
                let qb = q.as_bytes()[k];
                if qb != hv[k] || !is_plain_ascii_regex_byte(qb) {
                    plain_pref = false;
                    break;
                }
                k += 1;
            }
            if plain_pref {
                let nx = q.as_bytes()[hlen];
                if nx == b'?' || nx == b'*' || nx == b'+' || nx == b'{' || nx == b'|' {
                    plain_pref = false;
                }
            }
        }
        let body_a = if plain_pref {
            q[hlen..].to_string()
        } else {
            q.to_string()
        };
        let aq = format!("^(?:{body_a})");
        let compiled: Option<heme_regex::Matcher> =
            (|| -> Result<Option<heme_regex::Matcher>, heme_regex::Refused> {
                Ok(Some(heme_regex::Matcher::from_parsed(
                    &parse_engine(&aq, no_unicode)?,
                    heme_regex::CompileOptions {
                        budget: heme_regex::BudgetMode::Runtime,
                        ..heme_regex::CompileOptions::default()
                    },
                )?))
            })()
            .unwrap_or(None);
        match &compiled {
            Some(am) => {
                if am.is_anchored() && am.has_flat_dfa() {
                    if plain_pref {
                        anchored_skip = hlen;
                        suffix_check = try_build_suffix_check(&body_a, no_unicode);
                    }
                    Some(am.clone())
                } else {
                    None
                }
            }
            None => None,
        }
    } else {
        None
    };
    Ok(Engine::Regex {
        matcher,
        ascii_matcher,
        anchor,
        lit_anchor,
        hints,
        hint_plan,
        req_lits,
        req_fold,
        hint_fold,
        slice,
        fold,
        has_lazy,
        whole_buf_ok,
        non_ascii_req,
        dot_pair,
        class_pair,
        anchored_matcher,
        anchored_skip,
        suffix_check,
        alt_req_plan,
        min_one,
    })
}

pub fn pattern_routes_to_pcre(pat: &str, engine: RegexEngine) -> bool {
    match engine {
        RegexEngine::Default => false,
        RegexEngine::Auto => heme_regex::needs_pcre(pat),
        RegexEngine::Pcre2 => heme_regex::pcre_only_semantics(pat),
    }
}

pub fn any_routes_to_pcre(patterns: &[String], engine: RegexEngine) -> bool {
    for p in patterns {
        if pattern_routes_to_pcre(p, engine) {
            return true;
        }
    }
    false
}

/// The first literal `\n` and `\r` (0x0D) `pat` spells, which line mode and `--crlf` refuse the way
/// `rg` does. A fixed string is scanned as bytes; a parsed pattern asks its own tree, and the
/// PCRE-only syntax `pkg/regex` refuses to parse falls back to its PCRE text scanner.
pub fn pcre_breaks_line(
    pat: &str,
    fixed: bool,
    engine: RegexEngine,
) -> Result<(Option<usize>, Option<usize>), heme_regex::Refused> {
    let plain = fixed || !needs_regex(pat);
    if plain {
        let nl = find_byte(pat.as_bytes(), 0, pat.len(), NL);
        let cr = find_byte(pat.as_bytes(), 0, pat.len(), 13);
        return Ok((
            if nl < pat.len() { Some(nl) } else { None },
            if cr < pat.len() { Some(cr) } else { None },
        ));
    }
    if pattern_routes_to_pcre(pat, engine) {
        return Ok((
            heme_regex::pcre_literal_nl_at(pat),
            heme_regex::pcre_literal_cr_at(pat),
        ));
    }
    if matches!(engine, RegexEngine::Default) {
        let info = heme_regex::analyze_runtime(pat)?;
        return Ok((info.literal_newline_at, info.literal_cr_at));
    }
    let info = match heme_regex::analyze_runtime(pat) {
        Ok(v) => v,
        Err(heme_regex::Refused { .. }) => {
            return Ok((
                heme_regex::pcre_literal_nl_at(pat),
                heme_regex::pcre_literal_cr_at(pat),
            ));
        }
    };
    Ok((info.literal_newline_at, info.literal_cr_at))
}

pub fn reject_pattern_newline(
    pat: &str,
    fixed: bool,
    crlf: bool,
    engine: RegexEngine,
) -> Result<(), heme_regex::Refused> {
    let (nl_at, cr_at) = pcre_breaks_line(pat, fixed, engine)?;
    if let Some(at) = nl_at {
        return Err(heme_regex::Refused {
            from: at,
            to: at + 1,
            why: "the literal \"\\n\" is not allowed in a pattern".to_string(),
        });
    }
    if crlf && let Some(at) = cr_at {
        return Err(heme_regex::Refused {
            from: at,
            to: at + 1,
            why: "the literal \"\\r\" is not allowed in a pattern".to_string(),
        });
    }
    Ok(())
}

/// The first byte `pat` spells as a literal NUL: raw bytes for a fixed string, else the span the
/// parser remembered (a class of NUL alone is a literal, `[a\x00]` and `[\x00-\x01]` are not).
pub fn pattern_nul_at(pat: &str, fixed: bool) -> Result<Option<usize>, heme_regex::Refused> {
    if fixed || !needs_regex(pat) {
        let at = find_byte(pat.as_bytes(), 0, pat.len(), 0);
        return Ok(if at < pat.len() { Some(at) } else { None });
    }
    Ok(heme_regex::analyze_runtime(pat)?.literal_nul_at)
}

/// Refuses a pattern that names a NUL while NUL terminates every record (`--null-data`), the way
/// `rg` refuses "the literal \"\\0\" is not allowed in a regex". A pattern `pkg/regex` refuses for
/// another reason is left to the compiler's own fallback.
pub fn reject_pattern_nul(patterns: &[String], opts: &Options) -> Result<(), heme_regex::Refused> {
    for p in patterns {
        let at_opt: Option<usize> = pattern_nul_at(p, opts.fixed).unwrap_or_default();
        if let Some(at) = at_opt {
            return Err(heme_regex::Refused {
                from: at,
                to: at + 1,
                why: "the literal \"\\0\" is not allowed in a regex".to_string(),
            });
        }
    }
    Ok(())
}

pub fn pcre_enabled(opts: &Options) -> bool {
    matches!(opts.engine, RegexEngine::Pcre2) || matches!(opts.engine, RegexEngine::Auto)
}

/// Whether the query turns Unicode mode off (`--no-unicode` and its `--no-pcre2-unicode` alias
/// both write `opts.no_unicode`). Literal fold needles, the default regex engine and PCRE2 all
/// read this one fact, so a query can never be ASCII in one path and Unicode-folded in another.
pub fn query_no_unicode(opts: &Options) -> bool {
    opts.no_unicode
}

pub fn any_needs_pcre(patterns: &[String]) -> bool {
    for p in patterns {
        if heme_regex::needs_pcre(p) {
            return true;
        }
    }
    false
}

/// With implicit line anchors, only whole-haystack assertions remain AtStart/AtEnd.
pub fn pattern_has_text_anchor(pat: &str, opts: &Options) -> bool {
    if !(pat.contains("\\A") || pat.contains("\\z") || pat.contains("(?")) {
        return false;
    }
    let Some(parsed) = parse_engine(&format!("(?m){pat}"), query_no_unicode(opts)).ok() else {
        return false;
    };
    parsed.has_text_anchor()
}

pub fn has_text_anchor(opts: &Options) -> bool {
    if opts.fixed {
        return false;
    }
    if opts.patterns.is_empty() {
        return pattern_has_text_anchor(&opts.query, opts);
    }
    for pat in &opts.patterns {
        if pattern_has_text_anchor(pat, opts) {
            return true;
        }
    }
    false
}

pub fn auto_uses_pcre(pat: &str, opts: &Options) -> bool {
    (!opts.fixed && heme_regex::needs_pcre(pat))
        || (opts.null_data && pattern_nul_at(pat, opts.fixed).unwrap_or(None).is_some())
}

/// ripgrep's slow line search emits only context after `-m`. Use the selected dialect:
/// even a literal compiled from a PCRE2 query follows that rule.
pub fn opts_extends_after_matches(opts: &Options) -> bool {
    opts.multiline || opts.multiline_requested || line_extends_after_matches(opts)
}

pub fn line_extends_after_matches(opts: &Options) -> bool {
    if matches!(opts.engine, RegexEngine::Pcre2) {
        return false;
    }
    if matches!(opts.engine, RegexEngine::Auto) {
        if opts.patterns.is_empty() && auto_uses_pcre(&opts.query, opts) {
            return false;
        }
        for pat in &opts.patterns {
            if auto_uses_pcre(pat, opts) {
                return false;
            }
        }
    }
    opts.null_data || !has_text_anchor(opts)
}

/// Whether `pat` contains an unescaped `^`, `$`, or `.` outside `[...]` character classes
/// (which requires CRLF-aware line anchors / dot semantics under `-U --crlf`).
pub fn pattern_has_crlf_meta(pat: &str) -> bool {
    let mut cls_depth: usize = 0;
    let mut cls_first = false;
    let mut i: usize = 0;
    while i < pat.len() {
        let c = pat.as_bytes()[i];
        if cls_depth > 0 {
            if c == b'\\' && i + 1 < pat.len() {
                i += 2;
                cls_first = false;
                continue;
            }
            if c == b']' && !cls_first {
                cls_depth -= 1;
                cls_first = false;
                i += 1;
                continue;
            }
            if c == b'[' && i + 1 < pat.len() {
                let nb = pat.as_bytes()[i + 1];
                if nb == b':' || nb == b'.' || nb == b'=' {
                    let mut j = i + 2;
                    while j + 1 < pat.len()
                        && !(pat.as_bytes()[j] == nb && pat.as_bytes()[j + 1] == b']')
                    {
                        j += 1;
                    }
                    if j + 1 < pat.len() {
                        i = j + 2;
                        cls_first = false;
                        continue;
                    }
                }
                cls_depth += 1;
                cls_first = true;
                i += 1;
                if i < pat.len() && pat.as_bytes()[i] == b'^' {
                    i += 1;
                }
                continue;
            }
            cls_first = false;
            i += 1;
            continue;
        }
        if c == b'\\' {
            i += if i + 1 < pat.len() { 2 } else { 1 };
            continue;
        }
        if c == b'[' {
            cls_depth = 1;
            cls_first = true;
            i += 1;
            if i < pat.len() && pat.as_bytes()[i] == b'^' {
                i += 1;
            }
            continue;
        }
        if c == b'^' || c == b'$' || c == b'.' {
            return true;
        }
        i += 1;
    }
    false
}

pub fn any_has_crlf_meta(patterns: &[String]) -> bool {
    for p in patterns {
        if pattern_has_crlf_meta(p) {
            return true;
        }
    }
    false
}

/// Whether `-U` (`opts.multiline`) with `patterns` cannot match `\n` (nor `\r` under `--crlf`)
/// and uses no line/text boundary anchors, so `rg` runs its standard streaming line searcher.
pub fn patterns_allow_line_mode(patterns: &[String], opts: &Options) -> bool {
    if matches!(opts.engine, RegexEngine::Pcre2) || opts.line_regexp {
        return false;
    }
    if opts.fixed {
        for p in patterns {
            if find_byte(p.as_bytes(), 0, p.len(), NL) < p.len() {
                return false;
            }
            if opts.crlf && (p.is_empty() || find_byte(p.as_bytes(), 0, p.len(), 13) < p.len()) {
                return false;
            }
        }
        return true;
    }
    if any_needs_pcre(patterns) {
        return false;
    }
    let prefix = if opts.multiline_dotall {
        "(?ms)".to_string()
    } else {
        "(?m)".to_string()
    };
    let body = if patterns.len() == 1 {
        patterns[0].clone()
    } else {
        combine_regex(patterns)
    };
    let full = if opts.ignore_case {
        format!("(?i){prefix}{body}")
    } else {
        format!("{prefix}{body}")
    };
    match heme_regex::parse_runtime(&full).ok() {
        Some(parsed) => {
            if !opts.crlf || !any_has_crlf_meta(patterns) {
                return parsed.allows_line_mode(opts.crlf);
            }
            let popts = heme_regex::PcreOptions {
                case_insensitive: opts.ignore_case,
                multi_line: true,
                dot_all: opts.multiline_dotall,
                crlf: true,
                need_captures: false,
            };
            match heme_regex::compile_pcre_with(&body, popts).ok() {
                Some(pm) => pm.allows_line_mode(true),
                None => false,
            }
        }
        None => false,
    }
}

pub fn multiline_can_use_line_mode(opts: &Options) -> bool {
    if !opts.multiline {
        return false;
    }
    if matches!(opts.mode, Mode::Files) {
        return true;
    }
    if opts.patterns.is_empty() && !opts.pattern_files.is_empty() {
        return true;
    }
    if !opts.patterns.is_empty() {
        patterns_allow_line_mode(&opts.patterns[..], opts)
    } else {
        let one: Vec<String> = vec![opts.query.clone()];
        patterns_allow_line_mode(&one[..], opts)
    }
}

/// One answer for `-U`: when the pattern cannot cross a line, `rg` runs its standard streaming line
/// searcher, so `multiline` is cleared once at the entry point and no later stage re-asks it.
pub fn normalize_multiline(opts: &mut Options) {
    // Records span newlines, but `-U` still determines how the `-m` tail is searched.
    if opts.null_data {
        if opts.multiline {
            opts.multiline_requested = true;
            // PCRE2 multiline counts individual matches even within a single record.
            if matches!(opts.mode, Mode::Count) && !line_extends_after_matches(opts) {
                opts.mode = Mode::CountMatches;
            }
        }
        opts.multiline = false;
        opts.multiline_dotall = false;
        return;
    }
    if opts.multiline && multiline_can_use_line_mode(opts) {
        opts.multiline = false;
        opts.multiline_dotall = false;
    }
}

/// A full copy of `opts`: `Options` owns vectors and option strings, so copies are explicit.
pub fn copy_options(opts: &Options) -> Options {
    let mut o = Options::new();
    o.mode = opts.mode;
    o.json = opts.json;
    o.hidden = opts.hidden;
    o.no_ignore = opts.no_ignore;
    o.no_ignore_vcs = opts.no_ignore_vcs;
    o.no_ignore_parent = opts.no_ignore_parent;
    o.no_require_git = opts.no_require_git;
    o.follow = opts.follow;
    o.vimgrep = opts.vimgrep;
    o.stats = opts.stats;
    o.passthru = opts.passthru;
    o.crlf = opts.crlf;
    o.ignore_case = opts.ignore_case;
    o.fixed = opts.fixed;
    o.no_messages = opts.no_messages;
    o.quiet = opts.quiet;
    o.invert = opts.invert;
    o.word = opts.word;
    o.line_regexp = opts.line_regexp;
    o.only_matching = opts.only_matching;
    o.text = opts.text;
    o.binary = opts.binary;
    o.search_zip = opts.search_zip;
    o.encoding = opts.encoding;
    o.cache = opts.cache;
    o.mmap = opts.mmap;
    o.walk_mmap = opts.walk_mmap;
    o.multiline = opts.multiline;
    o.multiline_requested = opts.multiline_requested;
    o.multiline_dotall = opts.multiline_dotall;
    o.engine = opts.engine;
    o.include_zero = opts.include_zero;
    o.max_columns_preview = opts.max_columns_preview;
    o.trim = opts.trim;
    o.with_filename = opts.with_filename;
    o.line_number = opts.line_number;
    o.heading = opts.heading;
    o.null_sep = opts.null_sep;
    o.column = opts.column;
    o.byte_offset = opts.byte_offset;
    o.explicit_filename = opts.explicit_filename;
    o.explicit_line_number = opts.explicit_line_number;
    o.explicit_heading = opts.explicit_heading;
    o.explicit_column = opts.explicit_column;
    o.implicit_root = opts.implicit_root;
    o.pattern_from_positional = opts.pattern_from_positional;
    o.sort_mode = opts.sort_mode;
    o.buffer = opts.buffer;
    o.color = opts.color;
    o.before = opts.before;
    o.after = opts.after;
    o.threads = opts.threads;
    o.limit = opts.limit;
    o.max_depth = opts.max_depth;
    o.max_filesize = opts.max_filesize;
    o.max_columns = opts.max_columns;
    o.case_mode = opts.case_mode;
    o.field_sep = clone_field_sep(&opts.field_sep);
    o.path_separator = opts.path_separator;
    o.context_separator = opts.context_separator.as_ref().map(|s| s.to_string());
    o.glob_case_insensitive = opts.glob_case_insensitive;
    o.no_glob_case_insensitive = opts.no_glob_case_insensitive;
    o.no_unicode = opts.no_unicode;
    o.no_ignore_dot = opts.no_ignore_dot;
    o.no_ignore_global = opts.no_ignore_global;
    o.no_ignore_exclude = opts.no_ignore_exclude;
    o.no_ignore_files = opts.no_ignore_files;
    o.ignore_file_case_insensitive = opts.ignore_file_case_insensitive;
    o.one_file_system = opts.one_file_system;
    o.null_data = opts.null_data;
    o.hyperlink = opts.hyperlink;
    o.field_context_sep = clone_field_sep(&opts.field_context_sep);
    o.query = opts.query.clone();
    o.replace = opts.replace.as_ref().map(|t| t.to_string());
    let mut pats = Vec::with_capacity(opts.patterns.len());
    for p in &opts.patterns {
        pats.push(p.to_string());
    }
    o.patterns = pats;
    let mut pfs = Vec::with_capacity(opts.pattern_files.len());
    for pf in &opts.pattern_files {
        pfs.push(pf.to_string());
    }
    o.pattern_files = pfs;
    o.raw_pattern_files = opts.raw_pattern_files.clone();
    // The walk filters travel with the copy: a time sort collects through `--files` mode, so
    // positive `-g`, `-t`, `--ignore-file`, `--colors` and the roots must all survive it.
    o.globs = clone_globs(&opts.globs);
    o.types = clone_type_filter(&opts.types);
    o.ignore_files = opts.ignore_files.clone();
    o.raw_ignore_files = opts.raw_ignore_files.clone();
    o.colors = opts.colors;
    o.roots = opts.roots.clone();
    o
}

pub fn compile_pcre_engine_with_fold(
    raw: &str,
    fold: bool,
    opts: &Options,
) -> Result<Engine, heme_regex::Refused> {
    let mut shaped = if opts.word {
        format!("(?<!\\w)(?:{raw})(?!\\w)")
    } else {
        raw.to_string()
    };
    // `--no-unicode` (and its `--no-pcre2-unicode` alias) scopes the whole PCRE2 pattern,
    // word boundaries included, to ASCII.
    if opts.no_unicode {
        shaped = format!("(?-u){shaped}");
    }
    let popts = heme_regex::PcreOptions {
        case_insensitive: fold,
        multi_line: opts.multiline || opts.crlf,
        dot_all: opts.multiline && opts.multiline_dotall,
        crlf: opts.crlf,
        need_captures: opts.replace.is_some(),
    };
    let matcher = heme_regex::compile_pcre_with(&shaped, popts)?;
    Ok(Engine::Pcre { matcher, fold })
}

pub fn compile_pcre_engine(raw: &str, opts: &Options) -> Result<Engine, heme_regex::Refused> {
    compile_pcre_engine_with_fold(raw, opts.ignore_case, opts)
}

/// Compiles `q` through `Engine.Regex`, falling back to `PcreMatcher` whenever `q` is valid in
/// the active dialect (`allow_pcre`, `opts.fixed`, or `regex.parse_runtime(q)` passes) and only
/// exceeded `PAT_CLASSES = 64` or `Pike`'s 16,384-op table budget.
pub fn compile_regex_or_fallback(
    q: &str,
    pcre_pat: &str,
    fold: bool,
    opts: &Options,
) -> Result<Engine, heme_regex::Refused> {
    Ok(match compile_regex_engine(q, fold, opts.word, opts) {
        Ok(v) => v,
        Err(heme_regex::Refused { from, to, why }) => {
            if !opts.fixed && !pcre_enabled(opts) {
                let _ = match parse_engine(q, query_no_unicode(opts)) {
                    Ok(v) => v,
                    Err(heme_regex::Refused {
                        from: sf,
                        to: st,
                        why: sw,
                    }) => {
                        return Err(heme_regex::Refused {
                            from: sf,
                            to: st,
                            why: sw,
                        });
                    }
                };
            }
            let _ = (from, to, why);
            compile_pcre_engine_with_fold(pcre_pat, fold, opts)?
        }
    })
}

pub fn compile_multiline_patterns(
    patterns: &[String],
    opts: &Options,
) -> Result<Engine, heme_regex::Refused> {
    // `--null-data` searches each NUL-terminated record as its own haystack, so `(?m)` anchors must
    // apply to the record's inner newlines even when a pattern cannot itself cross one.
    if !opts.null_data && patterns_allow_line_mode(patterns, opts) {
        return compile_line_patterns(patterns, &opts_without_multiline(opts), false);
    }
    let allow_pcre = pcre_enabled(opts);
    if (!opts.fixed && any_routes_to_pcre(patterns, opts.engine))
        || (matches!(opts.engine, RegexEngine::Pcre2) && opts.word)
    {
        let pat = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
        return compile_pcre_engine(&pat, opts);
    }
    // `--null-data` makes NUL the record terminator, so a pattern naming it can never match a
    // record: only rg's default engine refuses it. PCRE2 keeps its own byte patterns, and
    // `--auto-hybrid-regex` hands the pattern to PCRE2 instead of refusing it.
    if opts.null_data && matches!(opts.engine, RegexEngine::Default) {
        reject_pattern_nul(patterns, opts)?;
    }
    if opts.fixed
        && patterns.len() == 1
        && !patterns[0].is_empty()
        && !opts.word
        && !opts.line_regexp
        && opts.replace.is_none()
    {
        return Ok(make_literal_engine(
            patterns[0].as_bytes().to_vec(),
            opts.ignore_case,
            query_no_unicode(opts),
        ));
    }
    let body = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
    if opts.crlf && (opts.line_regexp || (!opts.fixed && pattern_has_crlf_meta(&body))) {
        if !opts.fixed && !allow_pcre {
            let _ = parse_engine(&body, query_no_unicode(opts))?;
        }
        return compile_pcre_engine(&body, opts);
    }
    let prefix = if opts.multiline_dotall {
        "(?ms)".to_string()
    } else {
        "(?m)".to_string()
    };
    let q = format!("{prefix}{body}");
    compile_regex_or_fallback(&q, &body, opts.ignore_case, opts)
}

pub fn compile_ascii_matcher(
    text: &str,
    word: bool,
    has_lazy: bool,
) -> Result<heme_regex::Matcher, heme_regex::Refused> {
    if word {
        heme_regex::Matcher::compile_with_unicode(
            text,
            &heme_regex::ascii(),
            heme_regex::CompileOptions {
                word: true,
                budget: heme_regex::BudgetMode::Runtime,
                ..heme_regex::CompileOptions::default()
            },
        )
    } else if has_lazy {
        let mut ap = heme_regex::parse_runtime_with_unicode(text, &heme_regex::ascii())?;
        ap.clear_lazy();
        heme_regex::Matcher::from_parsed(
            &ap,
            heme_regex::CompileOptions {
                budget: heme_regex::BudgetMode::Runtime,
                ..heme_regex::CompileOptions::default()
            },
        )
    } else {
        heme_regex::Matcher::compile_with_unicode(
            text,
            &heme_regex::ascii(),
            heme_regex::CompileOptions {
                budget: heme_regex::BudgetMode::Runtime,
                ..heme_regex::CompileOptions::default()
            },
        )
    }
}

pub fn assemble_patterns(patterns: &[String], line_regexp: bool, fixed: bool) -> String {
    if line_regexp {
        wrap_line_regexp(patterns, fixed)
    } else if fixed {
        let mut esc = Vec::with_capacity(patterns.len());
        for p in patterns {
            esc.push(escape_regex(p));
        }
        if esc.len() == 1 {
            esc[0].clone()
        } else {
            combine_regex(&esc[..])
        }
    } else if patterns.len() == 1 {
        patterns[0].clone()
    } else {
        combine_regex(patterns)
    }
}

pub fn compile_patterns(
    patterns: &[String],
    opts: &Options,
) -> Result<Engine, heme_regex::Refused> {
    if opts.multiline {
        return compile_multiline_patterns(patterns, opts);
    }
    compile_line_patterns(patterns, opts, true)
}

pub fn compile_line_patterns(
    patterns: &[String],
    opts: &Options,
    check_nl: bool,
) -> Result<Engine, heme_regex::Refused> {
    let allow_pcre = pcre_enabled(opts);
    if check_nl && !opts.null_data {
        for p in patterns {
            reject_pattern_newline(p, opts.fixed, opts.crlf, opts.engine)?;
        }
    }
    if (!opts.fixed && any_routes_to_pcre(patterns, opts.engine))
        || (matches!(opts.engine, RegexEngine::Pcre2) && opts.word)
    {
        let pat = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
        return compile_pcre_engine(&pat, opts);
    }
    // The line-shaped searcher reaches `--null-data` records too, so the literal-NUL refusal
    // runs here as well (PCRE2 and `--auto-hybrid-regex` keep their own byte patterns).
    if opts.null_data && matches!(opts.engine, RegexEngine::Default) {
        reject_pattern_nul(patterns, opts)?;
    }
    if opts.crlf && (opts.line_regexp || (!opts.fixed && any_has_crlf_meta(patterns))) {
        if !opts.fixed && !allow_pcre {
            for p in patterns {
                let _ = parse_engine(p, query_no_unicode(opts))?;
            }
        }
        let pat = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
        return compile_pcre_engine(&pat, opts);
    }
    if opts.line_regexp {
        let pat = wrap_line_regexp(patterns, opts.fixed);
        return compile_regex_or_fallback(&pat, &pat, opts.ignore_case, opts);
    }
    if patterns.len() == 1 {
        let raw_q = &patterns[0];
        if raw_q.is_empty() && opts.word {
            return compile_regex_engine("", opts.ignore_case, true, opts);
        }
        let byte_word = opts.word && query_no_unicode(opts);
        if (opts.fixed || !needs_regex(raw_q)) && !byte_word {
            return Ok(make_literal_engine(
                raw_q.as_bytes().to_vec(),
                opts.ignore_case,
                query_no_unicode(opts),
            ));
        }
        if opts.fixed {
            // `-F` under byte-mode `-w` still reaches here, so skip inline `(?i)` hoisting and
            // literal-alternation rewriting: escape the literal before the regex engine sees it
            // so `a.b` stays three bytes, `a[0` compiles instead of exiting 2, and `(?i)ABC`
            // stays case-sensitive unless `-i` is set.
            let esc_q = escape_regex(raw_q);
            return compile_regex_or_fallback(&esc_q, &esc_q, opts.ignore_case, opts);
        }
        let hoist = raw_q.len() > 4 && raw_q.starts_with("(?i)");
        let q = if hoist {
            raw_q[4..].to_string()
        } else {
            raw_q.to_string()
        };
        let fold = opts.ignore_case || hoist;
        if opts.replace.is_none() {
            let (ilo, ihi) = strip_outer_parens_range(&q);
            let inner = &q[ilo..ihi];
            let hoist_in = inner.len() > 4 && inner.starts_with("(?i)");
            let cand_q = if hoist_in {
                q[ilo + 4..ihi].to_string()
            } else {
                q[ilo..ihi].to_string()
            };
            let cand_fold = fold || hoist_in;
            if alternatives_literal(&cand_q) && !byte_word {
                // The tree splits `a|b|c` into its arms; a plain list always parses, and a refusal
                // only falls back to the regex engine below.
                let alts = (|| -> Result<Vec<String>, heme_regex::Refused> {
                    Ok(heme_regex::analyze_runtime(&cand_q)?.literal_alts)
                })()
                .unwrap_or_default();
                let mut needles = Vec::with_capacity(alts.len());
                for a in &alts {
                    needles.push(a.as_bytes().to_vec());
                }
                if needles.len() == 1 && !any_has_nl(&needles) {
                    return Ok(make_literal_engine(
                        needles[0].clone(),
                        cand_fold,
                        query_no_unicode(opts),
                    ));
                }
                if needles.len() >= 2 && needles.len() <= 512 && !any_has_nl(&needles) {
                    return Ok(make_literals_engine(
                        &needles,
                        cand_fold,
                        false,
                        query_no_unicode(opts),
                    ));
                }
            }
        }
        let pat = q.clone();
        return compile_regex_or_fallback(&pat, &pat, fold, opts);
    }
    let all_literal = opts.fixed
        || ('scan: {
            for p in patterns {
                if needs_regex(p) {
                    break 'scan false;
                }
            }
            true
        });
    let any_empty = 'scan2: {
        for p in patterns {
            if p.is_empty() {
                break 'scan2 true;
            }
        }
        false
    };
    // Under `--null-data` a literal newline is a legal record byte, but the multi-literal scanner
    // searches a record line by line; such patterns keep the escaped-regex path that walks the
    // whole record.
    let record_newline = opts.null_data
        && ('scan3: {
            for p in patterns {
                if p.contains("\n") {
                    break 'scan3 true;
                }
            }
            false
        });
    let byte_word = opts.word && query_no_unicode(opts);
    if all_literal && !record_newline && !(opts.word && any_empty) && !byte_word {
        if opts.replace.is_some() {
            let mut esc = Vec::with_capacity(patterns.len());
            for p in patterns {
                esc.push(if opts.fixed {
                    escape_regex(p)
                } else {
                    p.to_string()
                });
            }
            let comb_esc = combine_regex(&esc[..]);
            let reg_opt: Option<Engine> = (|| -> Result<Option<Engine>, heme_regex::Refused> {
                Ok(Some(compile_regex_or_fallback(
                    &comb_esc,
                    &comb_esc,
                    opts.ignore_case,
                    opts,
                )?))
            })()
            .unwrap_or(None);
            if let Some(reg) = &reg_opt {
                return Ok(reg.clone());
            }
        }
        let mut needles: Vec<Vec<u8>> = Vec::new();
        let has_empty = 'scan4: {
            for p in patterns {
                if p.is_empty() {
                    break 'scan4 true;
                } else {
                    let b = p.as_bytes().to_vec();
                    if find_byte(&b[..], 0, b.len(), NL) == b.len() {
                        needles.push(b);
                    }
                }
            }
            false
        };
        if !has_empty && needles.len() == 1 {
            return Ok(make_literal_engine(
                needles[0].clone(),
                opts.ignore_case,
                query_no_unicode(opts),
            ));
        }
        return Ok(make_literals_engine(
            &needles,
            opts.ignore_case,
            has_empty,
            query_no_unicode(opts),
        ));
    }
    if opts.fixed {
        let mut esc = Vec::with_capacity(patterns.len());
        for p in patterns {
            esc.push(escape_regex(p));
        }
        let comb_fix = combine_regex(&esc[..]);
        return compile_regex_or_fallback(&comb_fix, &comb_fix, opts.ignore_case, opts);
    }
    let comb = combine_regex(patterns);
    compile_regex_or_fallback(&comb, &comb, opts.ignore_case, opts)
}

pub fn opts_without_multiline(opts: &Options) -> Options {
    let mut o = copy_options(opts);
    o.multiline = false;
    o.multiline_dotall = false;
    o
}

/// The patterns the engine compiles. Under `--null-data` every record is searched as its own
/// haystack, so `^`/`$`/`-x` anchor at the record's edges through single-line mode (the default),
/// and an explicit pattern `\n` still matches inside it. An explicit `-U`/`--multiline-dotall`
/// is left alone, so it compiles the multi-line engine it asks for.
pub fn engine_opts(opts: &Options) -> Options {
    if !opts.null_data {
        return copy_options(opts);
    }
    let mut o = copy_options(opts);
    // The record is the haystack: `multiline` stays whatever the user asked for, so `-U` still
    // crosses the record's newlines (`^` after one, `.` over one with `--multiline-dotall`). The
    // record-at-a-time searcher itself does not depend on it: `normalize_multiline` settles that
    // after the engine is built.
    o.multiline = opts.multiline || opts.multiline_requested;
    o.crlf = false;
    o
}

impl Engine {
    pub fn new(opts: &Options) -> Result<Engine, heme_regex::Refused> {
        if matches!(opts.mode, Mode::Files) {
            return Ok(Engine::Literal {
                needle: Vec::new(),
                fold: false,
                fold_needle: None,
                probe: None,
                has_nl: false,
            });
        }
        let o = engine_opts(opts);
        // `--no-unicode -w` stays on the default engine: `Matcher.compile(..., unicode: false, word: true, budget: .Runtime)` wraps the
        // pattern in ASCII boundaries and keeps `\xff` a raw byte, where PCRE2 would judge the input
        // as UTF-8 (rg searches bytes here).
        if o.patterns.is_empty() && !o.pattern_files.is_empty() {
            return Ok(make_literals_engine(
                &Vec::new(),
                o.ignore_case,
                false,
                query_no_unicode(&o),
            ));
        }
        if !o.patterns.is_empty() {
            compile_patterns(&o.patterns[..], &o)
        } else {
            let one: Vec<String> = vec![o.query.clone()];
            compile_patterns(&one[..], &o)
        }
    }
}
