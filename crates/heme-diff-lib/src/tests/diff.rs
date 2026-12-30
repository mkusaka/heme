//! `pkg/diff/diff_tests.blood`.
#[allow(unused_imports)]
use crate::tests_compare::*;
#[allow(unused_imports)]
use crate::tests_differ::*;
#[allow(unused_imports)]
use crate::tests_ffi::*;
#[allow(unused_imports)]
use crate::tests_merge3::*;
#[allow(unused_imports)]
use crate::tests_merge3_slide::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_patch_crlf::*;
use crate::*;

// --- helpers -----------------------------------------------------------------------------------
pub(crate) fn ed(op: EditOp, a0: u64, al: u64, b0: u64, bl: u64) -> Edit {
    Edit {
        op,
        a_start: a0,
        a_len: al,
        b_start: b0,
        b_len: bl,
    }
}

pub(crate) fn apply_limit_err(base: &[u8], patch: &[u8], limit: u64) -> Option<PatchError> {
    match 'try_1: {
        let _ = match apply_unified_with_limit(base, patch, limit) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

pub(crate) fn apply_err(base: &[u8], patch: &[u8]) -> Option<PatchError> {
    match 'try_2: {
        let _ = match apply_unified(base, patch) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

pub(crate) fn rep(chunk: &str, count: u64) -> Bytes {
    let mut out = Bytes::with_capacity((chunk.len() as u64 * count) as usize);
    for _ in 0..count {
        rt::push_bytes(&mut out, chunk.as_bytes());
    }
    out
}

pub(crate) fn rep_b(byte: u8, count: u64) -> Bytes {
    let mut out = Bytes::new();
    out.resize(count as usize, byte);
    out
}

pub(crate) fn cat2(a: &[u8], b: &[u8]) -> Bytes {
    let mut out = Bytes::with_capacity(a.len() + b.len());
    rt::push_bytes(&mut out, a);
    rt::push_bytes(&mut out, b);
    out
}

pub(crate) fn cat3(a: &[u8], b: &[u8], c: &[u8]) -> Bytes {
    let mut out = Bytes::with_capacity(a.len() + b.len() + c.len());
    rt::push_bytes(&mut out, a);
    rt::push_bytes(&mut out, b);
    rt::push_bytes(&mut out, c);
    out
}

pub(crate) fn numbered(prefix: &str, from: u64, to: u64) -> Bytes {
    let mut out = Bytes::with_capacity(((to - from) * (prefix.len() as u64 + 6)) as usize);
    for i in from..to {
        rt::push_bytes(&mut out, prefix.as_bytes());
        rt::bytes::bytes_::push_u64(&mut out, i);
        rt::push_byte(&mut out, b'\n');
    }
    out
}

pub(crate) fn spans_eq(a: &[MatchSpan], b: &[MatchSpan]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize].start != b[i as usize].start || a[i as usize].end != b[i as usize].end {
            return false;
        }
    }
    true
}

pub(crate) fn is_ws(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\r' || c == 11 || c == 12
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CaseFold {
    Sensitive,
    Ignore,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DocStyle {
    Plain,
    Tricky,
}

pub(crate) fn ref_fold(c: u8, fold: CaseFold) -> u8 {
    if matches!(fold, CaseFold::Ignore) && c >= b'A' && c <= b'Z' {
        c + 32
    } else {
        c
    }
}

/// `numbered("line ", 0, n)` dropping `% 997`, replacing `% 1499`, and adding after `% 2003`.
pub(crate) fn churned_lines(n: u64) -> Bytes {
    let mut out = Bytes::with_capacity((n * 12) as usize);
    for i in 0..n {
        if i % 997 == 0 {
            continue;
        }
        rt::push_bytes(
            &mut out,
            (if i % 1499 == 0 { "changed " } else { "line " }).as_bytes(),
        );
        rt::bytes::bytes_::push_u64(&mut out, i);
        rt::push_byte(&mut out, b'\n');
        if i % 2003 == 0 {
            rt::push_bytes(&mut out, "added after ".as_bytes());
            rt::bytes::bytes_::push_u64(&mut out, i);
            rt::push_byte(&mut out, b'\n');
        }
    }
    out
}

pub(crate) fn make_trimmed_base() -> (Bytes, Bytes, Bytes, Bytes) {
    let pre = rep("prefix_line_0123456789_\n", 300);
    let suf = rep("suffix_line_9876543210_\n", 300);
    let a = cat3(&pre, b"MID_OLD  X\n", &suf);
    let b = cat3(&pre, b"mid_old x\n", &suf);
    (pre, suf, a, b)
}

pub(crate) fn check_edits(label: &str, got: &[Edit], want: &[Edit]) {
    if got.len() != want.len() {
        assert!(
            false,
            "{}",
            rt::text(&[
                &label,
                &": ",
                &(got.len() as u64),
                &" != ",
                &(want.len() as u64)
            ])
        );
    }
    for k in 0..got.len() as u64 {
        if got[k as usize] != want[k as usize] {
            assert!(
                false,
                "{}",
                rt::text(&[&label, &": edit ", &k, &" differs"])
            );
        }
    }
}

/// Validates script structure via `verify_script` (`differ_tests.blood`) and checks that `stats`
/// matches the summed line counts per operation.
pub(crate) fn check_script(a: &[u8], b: &[u8], edits: &[Edit]) {
    assert!(verify_script(a, b, edits));
    let mut eq: u64 = 0;
    let mut del: u64 = 0;
    let mut add: u64 = 0;
    for &e in edits.iter() {
        match e.op {
            EditOp::Equal => {
                eq += e.a_len;
            }
            EditOp::Delete => {
                del += e.a_len;
            }
            EditOp::Insert => {
                add += e.b_len;
            }
        }
    }
    let st = stats(edits);
    assert_eq!(st.equal, eq);
    assert_eq!(st.deleted, del);
    assert_eq!(st.added, add);
}

pub(crate) fn check_roundtrip(a: &[u8], b: &[u8], ctx: u64) -> Result<Vec<Edit>, PatchError> {
    let edits = diff_lines(a, b);
    check_script(a, b, &edits);
    let p = format_unified(a, b, "a/file", "b/file", ctx);
    if a.len() == b.len() && a == b {
        assert_eq!(p.len() as u64, 0);
        assert_eq!(p.capacity() as u64, 0);
    } else {
        assert!(&apply_unified(a, &p)? == b);
    }
    Ok(edits)
}

pub(crate) fn check_err_limits(tag: &str, base: &[u8], patch: &[u8], want: PatchError) {
    let total = base.len() as u64 + patch.len() as u64;
    let prev = if total > 0 { total - 1 } else { 0 };
    for &got in [
        apply_limit_err(base, patch, total),
        apply_limit_err(base, patch, prev),
        apply_limit_err(base, patch, 0),
        apply_err(base, patch),
    ]
    .iter()
    {
        if got != Some(want) {
            let shown = match got {
                Some(e) => rt::shown_text(&e),
                None => Str::lit("Ok"),
            };
            assert!(
                false,
                "{}",
                rt::text(&[&tag, &": got ", &shown, &", want ", &rt::shown_text(&want)])
            );
        }
    }
}

pub(crate) fn check_ok_limits(
    tag: &str,
    base: &[u8],
    patch: &[u8],
    want: &[u8],
) -> Result<(), PatchError> {
    let total = base.len() as u64 + patch.len() as u64;
    for &lim in [total, if total > 0 { total - 1 } else { 0 }, 0u64].iter() {
        let got = apply_unified_with_limit(base, patch, lim)?;
        if !(&got == want) {
            assert!(
                false,
                "{}",
                rt::text(&[&tag, &" (limit ", &lim, &"): mismatch"])
            );
        }
    }
    if !(&apply_unified(base, patch)? == want) {
        assert!(false, "{}", rt::text(&[&tag, &": mismatch"]));
    };
    Ok(())
}

pub(crate) fn gen_doc_tape(t: &mut Tape, max_lines: u64, alphabet: u64, style: DocStyle) -> Bytes {
    assert!(alphabet >= 1);
    let tricks = matches!(style, DocStyle::Tricky);
    let n = if max_lines == 0 {
        0u64
    } else {
        t.uint_span(0, max_lines)
    };
    let mut out = Bytes::with_capacity((n * 12) as usize);
    for i in 0..n {
        if tricks && t.pick(5) == 0 {
            rt::push_bytes(
                &mut out,
                TRICKY_LINES[t.pick(TRICKY_LINES.len() as u64) as usize].as_bytes(),
            );
        } else {
            rt::push_byte(&mut out, b'L');
            rt::bytes::bytes_::push_u64(&mut out, t.pick(alphabet));
        }
        if i + 1 == n && t.pick(3) == 0 {
            if t.pick(4) == 0 {
                rt::push_byte(&mut out, b'\r');
            }
        } else if t.pick(4) == 1 {
            rt::push_bytes(&mut out, "\r\n".as_bytes());
        } else {
            rt::push_byte(&mut out, b'\n');
        }
    }
    out
}

pub(crate) fn fill_dups(
    t: &mut Tape,
    n: u64,
    alpha: u64,
    pfx: &str,
    stride: u64,
    a: &mut Bytes,
    b: &mut Bytes,
) {
    assert!(alpha >= 1 && stride >= 1);
    for i in 0..n {
        let k = t.pick(alpha);
        let k2 = if i % stride == 0 { (k + 1) % alpha } else { k };
        rt::push_bytes(a, rt::text(&[&pfx, &k, &"\n"]).as_bytes());
        rt::push_bytes(b, rt::text(&[&pfx, &k2, &"\n"]).as_bytes());
    }
}

pub(crate) fn gen_ws_bytes(t: &mut Tape) -> Bytes {
    let len = if t.bool() {
        WS_SEAMS[t.pick(WS_SEAMS.len() as u64) as usize]
    } else {
        t.uint_span(0, 130)
    };
    let mut out = Bytes::with_capacity(len as usize);
    for _ in 0..len {
        rt::push_byte(&mut out, WS_ALPHA[t.pick(WS_ALPHA.len() as u64) as usize]);
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HeaderCase {
    Valid,
    Perturbed,
    RandomTokens,
}

pub(crate) fn push_hunk_range(out: &mut Bytes, t: &mut Tape) {
    if t.bool() {
        let count: u64 = if t.pick(5) == 0 {
            0
        } else {
            t.uint_span(1, 200)
        };
        let start: u64 = if count == 0 {
            t.uint_span(0, 200)
        } else {
            t.uint_span(1, 200)
        };
        rt::bytes::bytes_::push_u64(out, start);
        rt::push_byte(out, b',');
        rt::bytes::bytes_::push_u64(out, count);
    } else {
        rt::bytes::bytes_::push_u64(out, t.uint_span(1, 200));
    }
}

pub(crate) fn gen_valid_hunk_header(t: &mut Tape) -> Bytes {
    let mut hdr = Bytes::with_capacity(48);
    rt::push_bytes(&mut hdr, "@@".as_bytes());
    for _ in 0..t.uint_span(1, 3) {
        rt::push_byte(&mut hdr, b' ');
    }
    rt::push_byte(&mut hdr, b'-');
    push_hunk_range(&mut hdr, t);
    for _ in 0..t.uint_span(1, 3) {
        rt::push_byte(&mut hdr, b' ');
    }
    rt::push_byte(&mut hdr, b'+');
    push_hunk_range(&mut hdr, t);
    for _ in 0..t.uint_span(1, 3) {
        rt::push_byte(&mut hdr, b' ');
    }
    rt::push_bytes(&mut hdr, "@@".as_bytes());
    let tails: [Str; 4] = [
        Str::new(),
        Str::lit(" fn demo()"),
        Str::lit("\tsec"),
        Str::lit(" "),
    ];
    rt::push_bytes(
        &mut hdr,
        tails[t.pick(tails.len() as u64) as usize].as_bytes(),
    );
    if t.bool() {
        rt::push_byte(&mut hdr, b'\r');
    }
    rt::push_byte(&mut hdr, b'\n');
    hdr
}

pub(crate) fn ref_bytes_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

pub(crate) fn ref_same_without_cr(a: &[u8], b: &[u8]) -> bool {
    let mut sa = Bytes::with_capacity(a.len());
    let mut sb = Bytes::with_capacity(b.len());
    for i in 0..a.len() as u64 {
        if a[i as usize] != b'\r' {
            rt::push_byte(&mut sa, a[i as usize]);
        }
    }
    for i in 0..b.len() as u64 {
        if b[i as usize] != b'\r' {
            rt::push_byte(&mut sb, b[i as usize]);
        }
    }
    &sa == &sb
}

/// Scalar oracle matching `normalized` and `same_lines` when `ignore_blank` is false.
pub(crate) fn ref_normalize(d: &[u8], o: Options) -> Bytes {
    let n = d.len() as u64;
    let fold: CaseFold = if o.ignore_case {
        CaseFold::Ignore
    } else {
        CaseFold::Sensitive
    };
    let mut out = Bytes::with_capacity((n + 1) as usize);
    if matches!(o.space, Space::Exact) {
        for i in 0..n {
            rt::push_byte(&mut out, ref_fold(d[i as usize], fold));
        }
        return out;
    }
    if matches!(o.space, Space::Trailing) {
        let mut at: u64 = 0;
        while at < n {
            let mut nl = at;
            while nl < n && d[nl as usize] != b'\n' {
                nl += 1;
            }
            let mut end = nl;
            while end > at && is_ws(d[(end - 1) as usize]) {
                end -= 1;
            }
            for i in at..end {
                rt::push_byte(&mut out, ref_fold(d[i as usize], fold));
            }
            rt::push_byte(&mut out, b'\n');
            at = nl + 1;
        }
        return out;
    }
    let collapse = matches!(o.space, Space::Change);
    let mut pending = false;
    for i in 0..n {
        let c = d[i as usize];
        if is_ws(c) {
            pending = collapse;
        } else if c == b'\n' {
            pending = false;
            rt::push_byte(&mut out, b'\n');
        } else {
            if pending {
                rt::push_byte(&mut out, b' ');
                pending = false;
            }
            rt::push_byte(&mut out, ref_fold(c, fold));
        }
    }
    if n > 0 && d[(n - 1) as usize] != b'\n' {
        rt::push_byte(&mut out, b'\n');
    }
    out
}

/// Scans every byte offset directly without `next_norm_start`, sharing only `norm_match_end` for
/// single-offset matching so SIMD/lead-byte candidate selection is checked independently.
pub(crate) fn ref_find_normalized(view: &[u8], needle: &[u8]) -> Vec<MatchSpan> {
    let mut out: Vec<MatchSpan> = Vec::new();
    if needle.is_empty() || view.is_empty() {
        return out;
    }
    let mut at: u64 = 0;
    while at < view.len() as u64 {
        match norm_match_end(view, at, needle) {
            Some(end) => {
                out.push(MatchSpan { start: at, end });
                at = end;
            }
            None => {
                at += 1;
            }
        }
    }
    out
}

pub(crate) fn stream_rows(
    doc: &[u8],
    starts: &[u64],
    tag: &str,
    ink: Ink,
    pres: Presentation,
    cap: u64,
) -> (Bytes, u64) {
    let mut out = Bytes::new();
    let mut r = Rows::new();
    let mut steps: u64 = 0;
    loop {
        let mut part = Bytes::new();
        let done = r.push(
            &mut part,
            doc,
            starts,
            0,
            starts.len() as u64 - 1,
            tag,
            ink,
            pres,
            cap,
        );
        rt::push_bytes(&mut out, &part);
        steps += 1;
        if done {
            break;
        }
    }
    (out, steps)
}

pub(crate) fn stream_unified(
    a: &[u8],
    b: &[u8],
    c: &Comparison,
    sec: Section,
    pres: Presentation,
    cap: u64,
) -> (Bytes, u64) {
    let mut out = Bytes::new();
    let mut u = Unified::new();
    let mut steps: u64 = 0;
    loop {
        let mut part = Bytes::new();
        let done = u.push(&mut part, a, b, c, sec, 0, pres, cap);
        rt::push_bytes(&mut out, &part);
        steps += 1;
        if done {
            break;
        }
    }
    (out, steps)
}

pub(crate) fn check_abi_pair(pa: &[u8], pb: &[u8], want_runs: u32, want_hunks: u32) {
    let mut buf: [u8; 4096] = [0u8; 4096];
    let mut ref_buf: [u8; 4096] = [0u8; 4096];
    let lpa = split_lines(pa);
    let lpb = split_lines(pb);
    let rj = jsdiff_runs(pa, &lpa, pb, &lpb);
    assert_eq!(rj.runs.len() as u64 as u32, want_runs);
    let nr = pack_runs(&rj.runs, rj.exact, &mut ref_buf);
    let nl = abi_lines(pa, pb, &mut buf);
    assert_eq!(nl, nr);
    assert!(&buf[..nl as u64 as usize] == &ref_buf[..nr as u64 as usize]);
    let jp0 = jsdiff_patch(
        pa,
        &lpa,
        pb,
        &lpb,
        &rj.runs,
        BDIFF_FILE_HEADERS,
        b"a",
        b"b",
        b"",
        b"",
        0,
    );
    let nu0 = abi_unified(
        b"a",
        b"b",
        pa,
        pb,
        b"",
        b"",
        0,
        BDIFF_FILE_HEADERS,
        &mut buf,
    );
    assert_eq!(jp0.hunks as u32, want_hunks);
    assert_eq!(nu0, jp0.patch.len() as u64 as i64);
    assert!(&buf[..nu0 as u64 as usize] == &jp0.patch);
    let np0 = abi_patch(
        b"a",
        b"b",
        pa,
        pb,
        b"",
        b"",
        0,
        BDIFF_FILE_HEADERS,
        &mut buf,
    );
    assert_eq!(np0, (16 + jp0.patch.len() as u64) as i64);
    assert_eq!(load_u32_le(&buf, 0), jp0.additions as u32);
    assert_eq!(load_u32_le(&buf, 4), jp0.deletions as u32);
    assert_eq!(load_u32_le(&buf, 8), want_hunks);
    assert!(&buf[16..np0 as u64 as usize] == &jp0.patch);
    let jp4 = jsdiff_patch(
        pa,
        &lpa,
        pb,
        &lpb,
        &rj.runs,
        BDIFF_FILE_HEADERS,
        b"a",
        b"b",
        b"",
        b"",
        4,
    );
    let nu4 = abi_unified(
        b"a",
        b"b",
        pa,
        pb,
        b"",
        b"",
        4,
        BDIFF_FILE_HEADERS,
        &mut buf,
    );
    assert_eq!(nu4, jp4.patch.len() as u64 as i64);
    assert!(&buf[..nu4 as u64 as usize] == &jp4.patch);
    let mut own: Vec<u8> = Vec::new();
    own.extend_from_slice(pa);
    let mut dp = Differ::new(own);
    dp.update(pb, Algorithm::Standard);
    check_edits("differ vs jsdiff", dp.edits(), &rj.runs);
}

pub(crate) fn check_norm_one(tag: &str, view: &[u8], needle: &[u8], start: u64, end: u64) {
    let got = find_normalized(view, needle);
    assert!(
        spans_eq(&got, &ref_find_normalized(view, needle)),
        "{}",
        rt::text(&[&tag, &": differs from reference"])
    );
    assert!(
        got.len() == 1,
        "{}",
        rt::text(&[&tag, &": len ", &(got.len() as u64), &" != 1"])
    );
    assert!(
        got[0].start == start,
        "{}",
        rt::text(&[&tag, &": start ", &got[0].start, &" != ", &start])
    );
    assert!(
        got[0].end == end,
        "{}",
        rt::text(&[&tag, &": end ", &got[0].end, &" != ", &end])
    );
}

pub(crate) fn push_norm_tok(out: &mut Bytes, idx: u64) {
    if idx < NORM_VALID_TOK.len() as u64 {
        rt::push_bytes(out, NORM_VALID_TOK[idx as usize].as_bytes());
    } else {
        rt::push_byte(
            out,
            NORM_BAD_TOK[(idx - NORM_VALID_TOK.len() as u64) as usize],
        );
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AnchorMark {
    pub(crate) at: u64,
    pub(crate) want: u32,
}

pub(crate) fn run_mark_case(second: Option<AnchorMark>, budget: u64, want70: u32) {
    let n: u64 = 140;
    let mut a = (0..n)
        .map(|i| {
            if i == 70 {
                (800 + i) as u32
            } else {
                (i + 1) as u32
            }
        })
        .collect::<Vec<_>>();
    let mut b = (0..n)
        .map(|i| {
            if i == 70 {
                (800 + i) as u32
            } else {
                (i + 300) as u32
            }
        })
        .collect::<Vec<_>>();
    match second {
        Some(m) => {
            a[m.at as usize] = (800 + m.at) as u32;
            b[m.at as usize] = (800 + m.at) as u32;
        }
        None => {}
    }
    let mut todo: Vec<BoxRange> = vec![BoxRange {
        a0: 0,
        a1: n,
        b0: 0,
        b1: n,
        mode: SearchKind::Standard,
    }];
    let mut hist = HistScratch {
        head: Vec::new(),
        count: Vec::new(),
        next: Vec::new(),
        touched: Vec::new(),
    };
    let mut work = Work { steps: budget };
    let mut vf: Vec<i32> = Vec::new();
    let mut vb: Vec<i32> = Vec::new();
    mark_changes_budgeted(
        &mut a, &mut b, &mut todo, &mut hist, &mut work, &mut vf, &mut vb,
    );
    assert_eq!(work.steps, 0);
    assert_eq!(a[70], want70);
    assert_eq!(b[70], want70);
    match second {
        Some(m) => {
            assert_eq!(a[m.at as usize], m.want);
            assert_eq!(b[m.at as usize], m.want);
        }
        None => {}
    }
}

pub(crate) fn format_identical_zero_alloc(a: &[u8], b: &[u8]) -> Bytes {
    let _budget = AllocBudget::new(0);
    format_unified(a, b, "A", "B", 3)
}

pub(crate) fn scan_zero_alloc(a: &[u8], b: &[u8], hdr: &[u8], o: Options) -> bool {
    let _budget = AllocBudget::new(0);
    let _ = is_binary(a);
    let _ = same_without_cr(a, b);
    let _ = bytes_eq_inline(a, b);
    let _ = common_prefix_with_lines(a, b);
    let _ = hunk_header(hdr, 0, hdr.len() as u64);
    same_lines(a, b, o)
}

pub(crate) fn mark_changes_budgeted(
    a: &mut Vec<u32>,
    b: &mut Vec<u32>,
    todo: &mut Vec<BoxRange>,
    hist: &mut HistScratch,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
) {
    let _steps = rt::steps::StepBudget::new(5_000_000);
    mark_changes_queue(a, b, 1000, todo, hist, work, vf, vb);
}

pub(crate) fn find_normalized_linear(view: &[u8], needle: &[u8]) -> Vec<MatchSpan> {
    let _steps = rt::steps::StepBudget::new(1_000_000_000);
    find_normalized(view, needle)
}

pub(crate) fn edit_matches_linear(source: &[u8], search: &[u8]) -> MatchSet {
    let _steps = rt::steps::StepBudget::new(1_000_000_000);
    edit_matches(source, search)
}

pub(crate) fn find_lines_linear(view: &[u8], search: &[u8]) -> Vec<MatchSpan> {
    let _steps = rt::steps::StepBudget::new(200_000_000);
    find_line_occurrences(view, search)
}

// --- exact vector tables -----------------------------------------------------------------------
pub(crate) const TRICKY_LINES: [&str; 8] = [
    "-- dashed",
    "++ plussed",
    "--- header lookalike",
    "+++ plus lookalike",
    "@@ -1 +1 @@",
    "\\ No newline at end of file",
    "diff --git a/x b/x",
    "",
];

pub(crate) const EDGE_SAMPLES: [&str; 13] = [
    "", "\n", "\n\n", "a", "a\n", "b", "b\n", "a\r\n", "a\r", "a\nb", "A\nb", "a\nb\n", "A\nb\n",
];

pub(crate) const WS_ALPHA: [u8; 16] = [
    b'a', b'z', b'A', b'Z', b'@', b'[', b'`', b'{', b' ', b'\t', b'\r', b'\n', 11, 12, 0xc1, 0xe1,
];

pub(crate) const WS_SEAMS: [u64; 13] = [0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 96, 128];

pub(crate) const NORM_VALID_TOK: [&str; 12] = [
    "a",
    "b",
    "'",
    " ",
    "-",
    "\u{2018}",
    "\u{2019}",
    "\u{2014}",
    "\u{00a0}",
    "\u{00e9}",
    "\u{2192}",
    "\u{1f600}",
];

pub(crate) const NORM_BAD_TOK: [u8; 4] = [0xc3, 0xe2, 0xa0, 0xff];

pub(crate) const UNIFIED_VECTORS: [(&str, &str, &str, u64, &str); 12] = [
    (
        "one change",
        "a\nb\nc\n",
        "a\nB\nc\n",
        3,
        "--- A\n+++ B\n@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n",
    ),
    ("identical", "same\n", "same\n", 3, ""),
    ("both empty", "", "", 3, ""),
    (
        "insert top",
        "a\n",
        "x\na\n",
        3,
        "--- A\n+++ B\n@@ -1 +1,2 @@\n+x\n a\n",
    ),
    (
        "insert empty",
        "",
        "x\n",
        0,
        "--- A\n+++ B\n@@ -0,0 +1 @@\n+x\n",
    ),
    (
        "single line",
        "a\n",
        "b\n",
        0,
        "--- A\n+++ B\n@@ -1 +1 @@\n-a\n+b\n",
    ),
    (
        "zero ctx",
        "a\nb\nc\n",
        "a\nB\nc\n",
        0,
        "--- A\n+++ B\n@@ -2 +2 @@\n-b\n+B\n",
    ),
    (
        "join ctx 3",
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n",
        "1\nX\n3\n4\n5\n6\n7\nY\n9\n",
        3,
        "--- A\n+++ B\n@@ -1,9 +1,9 @@\n 1\n-2\n+X\n 3\n 4\n 5\n 6\n 7\n-8\n+Y\n 9\n",
    ),
    (
        "split ctx 1",
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n",
        "1\nX\n3\n4\n5\n6\n7\n8\n9\n10\n11\nY\n",
        1,
        "--- A\n+++ B\n@@ -1,3 +1,3 @@\n 1\n-2\n+X\n 3\n@@ -11,2 +11,2 @@\n 11\n-12\n+Y\n",
    ),
    (
        "no nl both",
        "a\nb",
        "a\nB",
        3,
        "--- A\n+++ B\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+B\n\\ No newline at end of file\n",
    ),
    (
        "no nl left",
        "a\nb",
        "a\nb\n",
        3,
        "--- A\n+++ B\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+b\n",
    ),
    (
        "no nl right",
        "a\nb\n",
        "a\nb",
        3,
        "--- A\n+++ B\n@@ -1,2 +1,2 @@\n a\n-b\n+b\n\\ No newline at end of file\n",
    ),
];

pub(crate) const BAD_HUNK_HEADERS: [&str; 23] = [
    "@@ -0 +1 @@\n",
    "@@ -1 +0 @@\n",
    "@@ -0,1 +1,1 @@\n",
    "@@ -1,1 +0,1 @@\n",
    "@@-1 +1 @@\n",
    "@@\t-1 +1 @@\n",
    "@@ -1+1 @@\n",
    "@@ -1 +1@@\n",
    "@@ -1 +1 @@@\n",
    "@@ -1 +1 @@junk\n",
    "@@ -1 +1\n",
    "@@ -1 +1 @\n",
    "@@ -1 +1 junk\n",
    "@@ - +1 @@\n",
    "@@ -1, +1 @@\n",
    "@@ -1 +1, @@\n",
    "@@ -x +1 @@\n",
    "@@ -1234567890123456789 +1 @@\n",
    "@@ -1000000000000000000 +1 @@\n",
    "@@ -18446744073709551616 +1 @@\n",
    "@@ -1,1000000000000000000 +1 @@\n",
    "@@ -1 +18446744073709551616 @@\n",
    "@@ -1 +1,1000000000000000000 @@\n",
];

pub(crate) const PATCH_ERR_VECTORS: [(&str, &str, PatchError); 48] = [
    ("", "", PatchError::NotAPatch),
    ("a\n", "not a patch\n", PatchError::NotAPatch),
    ("a\n", "--- a\n--- b\n", PatchError::MultiFile(1)),
    (
        "a\n",
        "diff --git a/1 b/1\ndiff --git a/2 b/2\n",
        PatchError::MultiFile(1),
    ),
    (
        "a\n",
        "--- a/1\n+++ b/1\n@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n",
        PatchError::MultiFile(5),
    ),
    (
        "a\n",
        "diff --git a/1 b/1\n--- a/1\n+++ b/1\n@@ -1 +1 @@\n-a\n+A\ndiff --git a/2 b/2\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n",
        PatchError::MultiFile(6),
    ),
    (
        "-- foo\n",
        "--- a/f\n+++ b/f\n@@ -1 +1 @@\n--- foo\n+++ bar\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n",
        PatchError::MultiFile(5),
    ),
    (
        "a\nb\n",
        "@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -2 +2 @@\n-b\n+B\n",
        PatchError::MultiFile(3),
    ),
    (
        "a\n",
        "@@ -1 +1 @@\n-a\n+A\n---\tb\n+++\tc\n",
        PatchError::MultiFile(3),
    ),
    (
        "a\n",
        "---\ta/1\n+++\tb/1\n@@ -1 +1 @@\n-a\n+A\n---\ta/2\n+++\tb/2\n@@ -1 +1 @@\n-x\n+X\n",
        PatchError::MultiFile(5),
    ),
    (
        "a\n",
        "@@ -1 +1 @@\n-a\n+A\ndiff --git a/2 b/2\n",
        PatchError::MultiFile(3),
    ),
    (
        "a\nb\n",
        "diff --git a/1 b/1\n@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -2 +2 @@\n-b\n+B\n",
        PatchError::MultiFile(4),
    ),
    (
        "a\n",
        "--- a\n+++ b\n@@ -1 +1\n-a\n+b\n",
        PatchError::BadHunk(2),
    ),
    (
        "a\n",
        "--- a\n+++ b\n@@ -1 +0 @@\n-a\n+b\n",
        PatchError::BadHunk(2),
    ),
    (
        "a\nb\nc\n",
        "@@ -1,2 +1,2 @@\n-a\n+A\n b\n@@ -2 +2 @@\n-b\n+B\n",
        PatchError::BadHunk(4),
    ),
    (
        "a\nb\nc\n",
        "@@ -2 +2 @@\n-b\n+B\n@@ -1 +1 @@\n-a\n+A\n",
        PatchError::BadHunk(3),
    ),
    (
        "a\nb\n",
        "@@ -1,2 +1,2 @@\n-a\n+A\n",
        PatchError::BadHunk(3),
    ),
    (
        "a\nb\n",
        "@@ -1 +1 @@\n-a\n+A\n b\n",
        PatchError::BadHunk(3),
    ),
    (
        "a\nb\n",
        "@@ -1 +1 @@\n-a\n+A\n-b\n",
        PatchError::BadHunk(3),
    ),
    ("a\n", "@@ -1 +1 @@\n-a\n+A\n+x\n", PatchError::BadHunk(3)),
    (
        "a\n",
        "@@ -1 +1 @@\n\\ stray\n-a\n+A\n",
        PatchError::BadHunk(1),
    ),
    (
        "a",
        "@@ -1 +1 @@\n-a\n\\ No newline at end of file\n\\ stray\n+A\n",
        PatchError::BadHunk(3),
    ),
    (
        "a\n",
        "@@ -1 +1 @@\n-a\n\\nospace\n+A\n",
        PatchError::BadHunk(2),
    ),
    ("a\n", "@@ -1 +1 @@\n-a\n+b", PatchError::BadHunk(2)),
    (
        "a\nb\nc\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+X",
        PatchError::BadHunk(5),
    ),
    (
        "a\nb\nc\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b",
        PatchError::BadHunk(4),
    ),
    (
        "a\nb\nc\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-a\n+X\n b",
        PatchError::BadHunk(5),
    ),
    (
        "a\n",
        "--- a\n+++ b\n@@ -1 +1 @@\n-a\n+",
        PatchError::BadHunk(4),
    ),
    (
        "a\n\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-a\n+X\n ",
        PatchError::BadHunk(5),
    ),
    (
        "a\nb",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+X",
        PatchError::BadHunk(6),
    ),
    (
        "\n",
        "@@ -1 +1 @@\n\n\\ No newline at end of file\n",
        PatchError::BadHunk(1),
    ),
    (
        "a",
        "@@ -1,1 +1,2 @@\n+x\n\\ No newline at end of file\n+y\n",
        PatchError::BadHunk(3),
    ),
    (
        "a\nb\n",
        "@@ -1,1 +1,1 @@\n-a\n+A\n\\ No newline at end of file\n",
        PatchError::BadHunk(2),
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,1 +1,1 @@\n-one\n+ONE\n\\ No newline at end of file\n",
        PatchError::BadHunk(4),
    ),
    ("a", "@@ -1,0 +2 @@\n+b\n", PatchError::BadHunk(1)),
    (
        "first\nsecond",
        "--- a\n+++ b\n@@ -2,0 +3 @@\n+third\n",
        PatchError::BadHunk(3),
    ),
    (
        "a\nb\nc\n",
        "@@ -1 +1 @@\n-a\n+A\n\\ No newline at end of file\n@@ -3 +3 @@\n-c\n+C\n",
        PatchError::BadHunk(4),
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-one\n+ONE\n\\ No newline at end of file\n two\n",
        PatchError::BadHunk(6),
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-one\n+ONE\n\\ No newline at end of file\n+TWO\n",
        PatchError::BadHunk(6),
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1 +1 @@\n-one\n+ONE\n\\ No newline at end of file\n@@ -2 +2 @@\n-two\n+TWO\n",
        PatchError::BadHunk(8),
    ),
    (
        "one",
        "--- a\n+++ b\n@@ -1,1 +1,2 @@\n one\n\\ No newline at end of file\n+two\n",
        PatchError::BadHunk(5),
    ),
    ("a\n", "@@ -5 +5 @@\n-x\n+y\n", PatchError::Mismatch(0)),
    (
        "a\n",
        "@@ -999999999999999999 +1 @@\n-a\n+b\n",
        PatchError::Mismatch(0),
    ),
    (
        "a\nb\n",
        "--- A\n+++ B\n@@ -100 +100 @@\n-x\n+y\n",
        PatchError::Mismatch(2),
    ),
    (
        "a\nb\n",
        "@@ -1,2 +1,2 @@\n a\n-Z\n+B\n",
        PatchError::Mismatch(2),
    ),
    (
        "a\n",
        "@@ -1,2 +1,2 @@\n a\n-b\n+B\n",
        PatchError::Mismatch(2),
    ),
    (
        "a\nZ\nc\n",
        "--- A\n+++ B\n@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n",
        PatchError::Mismatch(4),
    ),
    (
        "a\nb\n",
        "--- A\n+++ B\n@@ -1,4 +1,4 @@\n a\n b\n c\n-d\n+D\n",
        PatchError::Mismatch(5),
    ),
];

pub(crate) const VALID_PATCH_VECTORS: [(&str, &str, &str, &str); 10] = [
    ("heading", "a\n", "@@ -1 +1 @@ fn demo()\n-a\n+b\n", "b\n"),
    ("crlf hdr", "a\n", "@@ -1 +1 @@\r\n-a\n+b\n", "b\n"),
    ("tab hdr", "a\n", "@@ -1 +1 @@\tfn demo()\n-a\n+b\n", "b\n"),
    (
        "hdrless",
        "a\nb\nc\n",
        "@@ -1 +1 @@\n-a\n+A\n@@ -3 +3 @@\n-c\n+C\n",
        "A\nb\nC\n",
    ),
    (
        "dashed",
        "-- foo\n",
        "--- a/f\n+++ b/f\n@@ -1 +1 @@\n--- foo\n+++ bar\n",
        "++ bar\n",
    ),
    (
        "marker eof",
        "a\nb",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+X\n\\ No newline at end of file",
        "a\nX",
    ),
    (
        "eof ok",
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n one\n-two\n+TWO\n\\ No newline at end of file\n",
        "one\nTWO",
    ),
    (
        "del nonl",
        "one",
        "--- a\n+++ b\n@@ -1,1 +1,2 @@\n-one\n\\ No newline at end of file\n+one\n+two\n",
        "one\ntwo\n",
    ),
    (
        "append ok",
        "a\n",
        "--- a\n+++ b\n@@ -1,0 +2 @@\n+b\n",
        "a\nb\n",
    ),
    (
        "blank gap",
        "head\n\ngap_line_kept\n0123456789012345678901234567890123456789\ntail",
        "@@ -1,2 +1,2 @@\n-head\n+HEAD\n\n@@ -4,2 +4,2 @@\n-0123456789012345678901234567890123456789\n+abcdefghijklmnopqrstuvwxyzabcdefghijklmn\n-tail\n\\ No newline at end of file\n+TAIL\n\\ No newline at end of file\n",
        "HEAD\n\ngap_line_kept\nabcdefghijklmnopqrstuvwxyzabcdefghijklmn\nTAIL",
    ),
];

pub(crate) const SAME_LINES_VECTORS: [(&str, &str, Space, bool, bool); 16] = [
    ("foo \nbar", "foo\nbar", Space::Change, false, true),
    ("foo \n", "foo", Space::Trailing, false, true),
    ("foo\n\n", "foo\n", Space::Trailing, false, false),
    ("a", "a ", Space::Trailing, false, true),
    ("a\n", "a\n ", Space::All, false, false),
    (" a\n", "a\n", Space::Change, false, false),
    (" a  b\t\n", "ab\n", Space::All, false, true),
    ("a\r\n", "a", Space::Trailing, false, true),
    ("a\nb\n", "a\nc\n", Space::Trailing, false, false),
    (" ", "\t", Space::Trailing, false, true),
    ("a \n", "a\t\n", Space::Trailing, false, true),
    ("a\r\n", "a \n", Space::Trailing, false, true),
    ("a ", "a\t", Space::Trailing, false, true),
    ("a  b\n", "a\t b\n", Space::Trailing, false, false),
    ("AbC_XyZ\n", "abc_xyz\n", Space::Exact, false, false),
    ("AbC_XyZ\n", "abc_xyz\n", Space::Exact, true, true),
];

pub(crate) const ISQRT_SAMPLES: [(u64, u64); 18] = [
    (0, 0),
    (1, 1),
    (2, 1),
    (3, 1),
    (4, 2),
    (8, 2),
    (9, 3),
    (15, 3),
    (16, 4),
    (1u64 << 32, 65536),
    ((1u64 << 32) - 1, 65535),
    (1u64 << 62, 1u64 << 31),
    ((1u64 << 62) - 1, (1u64 << 31) - 1),
    (1u64 << 63, 3_037_000_499),
    (4_294_967_295 * 4_294_967_295 - 1, 4_294_967_294),
    (4_294_967_295 * 4_294_967_295, 4_294_967_295),
    (4_294_967_295 * 4_294_967_295 + 1, 4_294_967_295),
    (u64::MAX, 4_294_967_295),
];

// --- formatting, headers, and edit shapes ------------------------------------------------------
#[test]
fn unified_diff_output_matches_exact_diff_u_text_headers_quoting_and_raw_labels() {
    rt::testing::check(|| {
        for (label, a, b, ctx, want) in UNIFIED_VECTORS.iter() {
            let p = format_unified(a.as_bytes(), b.as_bytes(), "A", "B", *ctx);
            rt::assert_text(&label, &bytes_to_str(&p)?, &want);
        }
        for &s in ["", "same\nsame\n"].iter() {
            let p = format_identical_zero_alloc(s.as_bytes(), s.as_bytes());
            assert_eq!(p.len() as u64, 0);
            assert_eq!(p.capacity() as u64, 0);
        }
        let la = cat2(b"old_", &[0xFF]);
        let lb = cat2(b"new_", &[0xFE]);
        assert!(
            &format_unified_raw(b"a\n", b"b\n", &la, &lb, 0)
                == &cat3(
                    &cat2(b"--- ", &la),
                    &cat2(b"\n+++ ", &lb),
                    b"\n@@ -1 +1 @@\n-a\n+b\n"
                )
        );
        assert!(
            &format_unified(b"a\n", b"b\n", "old", "new", 0)
                == b"--- old\n+++ new\n@@ -1 +1 @@\n-a\n+b\n"
        );
        let base = "one\ntwo\nthree\n";
        let want = "one\nTWO\nthree\n";
        let p_multi = format_unified(base.as_bytes(), want.as_bytes(), "a\n--- b", "c", 0);
        rt::assert_text(
            &"quote nl",
            &bytes_to_str(&p_multi)?,
            &"--- \"a\\n--- b\"\n+++ c\n@@ -2 +2 @@\n-two\n+TWO\n",
        );
        assert!(&apply_unified(base.as_bytes(), &p_multi)? == want.as_bytes());
        assert!(
            &apply_unified(
                base.as_bytes(),
                &format_unified(
                    base.as_bytes(),
                    want.as_bytes(),
                    "a\ndiff --git x y",
                    "b\n@@ -1 +1 @@\n-one\n+EVIL",
                    0
                )
            )? == want.as_bytes()
        );
        let p_ctrl = format_unified(
            base.as_bytes(),
            want.as_bytes(),
            "a\r--- b",
            "b\r\n\"q\\s\"\t\x00\x07\x08\x0b\x0c\x7f",
            0,
        );
        rt::assert_text(
            &"quote ctrl",
            &bytes_to_str(&p_ctrl)?,
            &"--- \"a\\r--- b\"\n+++ \"b\\r\\n\\\"q\\\\s\\\"\\t\\000\\a\\b\\v\\f\\177\"\n@@ -2 +2 @@\n-two\n+TWO\n",
        );
        assert!(&apply_unified(base.as_bytes(), &p_ctrl)? == want.as_bytes());
        let raw_nl = cat3(b"a\n", &[0xFF], b"--- b");
        let raw_ok = cat2(b"plain \"q\" \\s\t", &[0xFE]);
        let p_raw = format_unified_raw(base.as_bytes(), want.as_bytes(), &raw_nl, &raw_ok, 0);
        assert!(&apply_unified(base.as_bytes(), &p_raw)? == want.as_bytes());
        assert!(
            &p_raw
                == &cat3(
                    b"--- \"a\\n\\377--- b\"\n+++ ",
                    &raw_ok,
                    b"\n@@ -2 +2 @@\n-two\n+TWO\n"
                )
        );
        let mut colored = Bytes::new();
        push_title(&mut colored, "--- ", b"a\n--- b", true);
        assert!(&colored == b"\x1b[1m--- \"a\\n--- b\"\x1b[0m\n");
        for (line, a_s, a_c, b_s, b_c) in [
            (
                Str::lit("@@ -12,3 +12,4 @@ fn context()\n"),
                12u64,
                3u64,
                12u64,
                4u64,
            ),
            (Str::lit("@@ -7 +8 @@\n"), 7u64, 1u64, 8u64, 1u64),
            (Str::lit("@@ -0,0 +1 @@\n"), 0u64, 0u64, 1u64, 1u64),
        ]
        .iter()
        {
            assert!(
                hunk_header(line.as_bytes(), 0, line.len() as u64)
                    == (Some(HunkHeader {
                        a_start: *a_s,
                        a_count: *a_c,
                        b_start: *b_s,
                        b_count: *b_c
                    }))
            );
        }
        assert!(rt::shown_text(&PatchError::NotAPatch).contains("NotAPatch"));
        assert!(rt::shown_text(&PatchError::BadHunk(1)).contains("BadHunk"));
        assert!(rt::shown_text(&PatchError::Mismatch(4)).contains("Mismatch"));
        assert!(rt::shown_text(&PatchError::MultiFile(9)).contains("MultiFile"));
        Ok(())
    });
}

#[test]
fn edit_scripts_keep_exact_shape_on_empty_single_change_moved_block_and_merged_inputs() {
    rt::testing::check(|| {
        let lines = split_lines(b"a\nb\n");
        let empty = split_lines(b"");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines.hashes.len() as u64, 2);
        assert_eq!(lines.starts.len() as u64, 3);
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.hashes.len() as u64, 0);
        assert_eq!(empty.starts.len() as u64, 1);
        let e_empty = check_roundtrip(b"", b"", 3)?;
        assert_eq!(e_empty.len() as u64, 0);
        assert_eq!(stats(&e_empty).equal, 0);
        check_edits(
            "ins all",
            &diff_lines(b"", b"a\nb\n"),
            &[ed(EditOp::Insert, 0, 0, 0, 2)],
        );
        check_edits(
            "del all",
            &diff_lines(b"a\nb\nc\n", b""),
            &[ed(EditOp::Delete, 0, 3, 0, 0)],
        );
        check_edits(
            "same",
            &diff_lines(b"a\nb\n", b"a\nb\n"),
            &[ed(EditOp::Equal, 0, 2, 0, 2)],
        );
        check_edits(
            "ins mid",
            &diff_lines(b"a\nc\n", b"a\nb\nc\n"),
            &[
                ed(EditOp::Equal, 0, 1, 0, 1),
                ed(EditOp::Insert, 1, 0, 1, 1),
                ed(EditOp::Equal, 1, 1, 2, 1),
            ],
        );
        check_edits(
            "del mid",
            &diff_lines(b"a\nb\nc\n", b"a\nc\n"),
            &[
                ed(EditOp::Equal, 0, 1, 0, 1),
                ed(EditOp::Delete, 1, 1, 1, 0),
                ed(EditOp::Equal, 2, 1, 1, 1),
            ],
        );
        check_edits(
            "replace",
            &diff_lines(b"a\nb\nc\n", b"a\nX\nY\nZ\nc\n"),
            &[
                ed(EditOp::Equal, 0, 1, 0, 1),
                ed(EditOp::Delete, 1, 1, 1, 0),
                ed(EditOp::Insert, 2, 0, 1, 3),
                ed(EditOp::Equal, 2, 1, 4, 1),
            ],
        );
        check_edits(
            "rep all",
            &diff_lines(b"a\nb\nc\n", b"X\n"),
            &[
                ed(EditOp::Delete, 0, 3, 0, 0),
                ed(EditOp::Insert, 3, 0, 0, 1),
            ],
        );
        check_edits(
            "moved",
            &diff_lines(b"a\nb\nc\nd\ne\n", b"d\ne\na\nb\nc\n"),
            &[
                ed(EditOp::Insert, 0, 0, 0, 2),
                ed(EditOp::Equal, 0, 3, 2, 3),
                ed(EditOp::Delete, 3, 2, 5, 0),
            ],
        );
        let e_mid = check_roundtrip(b"a\nb\nc\nd\n", b"a\nB\nc\nd\ne\n", 3)?;
        let st = stats(&e_mid);
        assert_eq!(st.deleted, 1);
        assert_eq!(st.added, 2);
        assert_eq!(st.equal, 3);
        let raw: Vec<Edit> = vec![
            ed(EditOp::Insert, 1, 0, 1, 2),
            ed(EditOp::Equal, 1, 0, 3, 0),
            ed(EditOp::Delete, 1, 3, 3, 0),
        ];
        check_edits(
            "merge zero eq",
            &merge_edits(raw),
            &[
                ed(EditOp::Delete, 1, 3, 1, 0),
                ed(EditOp::Insert, 4, 0, 1, 2),
            ],
        );
        let hunks = group_hunks(&diff_lines(b"a\nb\nc\n", b"a\nB\nc\n"), u64::MAX);
        assert_eq!(hunks.len() as u64, 1);
        assert_eq!(hunks[0].a_start, 1);
        assert_eq!(hunks[0].a_count, 3);
        assert_eq!(hunks[0].b_count, 3);
        let e_cr = check_roundtrip(b"a\r\nb\r\n", b"a\nb\n", 3)?;
        let cr_st = stats(&e_cr);
        assert_eq!(
            diff_lines(b"a\r\nb\r\nc\r\n", b"a\r\nB\r\nc\r\n").len() as u64,
            4
        );
        assert_eq!(cr_st.equal, 0);
        assert_eq!(cr_st.deleted, 2);
        assert_eq!(cr_st.added, 2);
        let _ = check_roundtrip(b"a\nb\nc\nd\ne\n", b"d\ne\na\nb\nc\n", 3)?;
        let _ = check_roundtrip(b"a\nb\nc\n", b"a\nB\nc\n", u64::MAX)?;
        let _ = check_roundtrip(b"a\r\nb\r\nc\r\n", b"a\r\nB\r\nc\r\n", 3)?;
        let _ = check_roundtrip(b"-- foo\n", b"++ bar\n", 3)?;
        let _ = check_roundtrip(b"keep\n-- foo\nend\n", b"keep\n++ bar\nend\n", 3)?;
        let has_nul: Vec<u8> = b"a\x00b\n".to_vec();
        let mut edge: Vec<u8> = vec![b'x'; 8193];
        assert!(is_binary(&has_nul));
        assert!(!is_binary(b"a\nb\n"));
        assert!(!is_binary(b""));
        assert!(!is_binary(&edge));
        edge[8192] = 0;
        assert!(!is_binary(&edge));
        edge[8191] = 0;
        assert!(is_binary(&edge));
        Ok(())
    });
}

// --- round-trip, trimming, and randomized invariants -------------------------------------------
#[test]
fn all_empty_single_line_crlf_missing_newline_binary_and_trimmed_pairs_round_trip() {
    rt::testing::check(|| {
        for a in EDGE_SAMPLES.iter().copied() {
            for b in EDGE_SAMPLES.iter().copied() {
                let _ = check_roundtrip(a.as_bytes(), b.as_bytes(), 0)?;
                let _ = check_roundtrip(a.as_bytes(), b.as_bytes(), 3)?;
            }
        }
        let bin_a: [u8; 11] = [0, 255, 128, 192, 10, 254, 1, 13, 10, 224, 0];
        let bin_b: [u8; 10] = [0, 255, 128, 192, 10, 127, 2, 10, 240, 159];
        let _ = check_roundtrip(&bin_a, &bin_b, 0)?;
        let _ = check_roundtrip(&bin_a, &bin_b, 3)?;
        let _ = check_roundtrip(&bin_b, &bin_a, 3)?;
        let shared = numbered("shared_prefix_or_suffix_line_", 0, 300);
        let sv = &shared[..];
        let p_plus = cat2(sv, b"appended_tail\n");
        let p_nla = cat2(sv, b"last_no_nl");
        let p_nlb = cat2(sv, b"last_no_nl\n");
        let p_pre = cat2(b"prepended_head\n", sv);
        let p_ma = cat2(&cat3(sv, b"same_head_AAA_same_tail\n", sv), b"eof_no_nl");
        let p_mb = cat2(&cat3(sv, b"same_head_BBB_same_tail\n", sv), b"eof_no_nl");
        for &c in [0u64, 1, 3, u64::MAX].iter() {
            let _ = check_roundtrip(sv, &p_plus, c)?;
            let _ = check_roundtrip(&p_plus, sv, c)?;
            let _ = check_roundtrip(&p_nla, &p_nlb, c)?;
            let _ = check_roundtrip(&p_nlb, &p_nla, c)?;
            let _ = check_roundtrip(&p_pre, sv, c)?;
            let _ = check_roundtrip(sv, &p_pre, c)?;
            let _ = check_roundtrip(&p_ma, &p_mb, c)?;
        }
        Ok(())
    });
}

#[test]
fn random_line_pairs_satisfy_edit_invariants_hunk_grouping_lcs_and_round_trip() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let ctxs: [u64; 7] = [0, 1, 2, 3, 7, 64, u64::MAX];
        for _ in 0..5u64 {
            for &max_lines in [12u64, 24, 80].iter() {
                for &alpha in [2u64, 5, 20].iter() {
                    for &style in [DocStyle::Plain, DocStyle::Tricky].iter() {
                        let ctx = ctxs[t.pick(ctxs.len() as u64) as usize];
                        let da = gen_doc_tape(&mut t, max_lines, alpha, style);
                        let db = gen_doc_tape(&mut t, max_lines, alpha, style);
                        let av = &da[..];
                        let bv = &db[..];
                        let edits = check_roundtrip(av, bv, ctx)?;
                        let st = stats(&edits);
                        let hunks = group_hunks(&edits, ctx);
                        if st.added + st.deleted == 0 {
                            assert_eq!(hunks.len() as u64, 0);
                        } else {
                            if ctx == u64::MAX {
                                assert_eq!(hunks.len() as u64, 1);
                            }
                            let mut h_add: u64 = 0;
                            let mut h_del: u64 = 0;
                            let mut prev_a1: u64 = 0;
                            let mut prev_b1: u64 = 0;
                            for hi in 0..hunks.len() as u64 {
                                let h = &hunks[hi as usize];
                                let a0 = if h.a_count == 0 {
                                    h.a_start
                                } else {
                                    h.a_start - 1
                                };
                                let b0 = if h.b_count == 0 {
                                    h.b_start
                                } else {
                                    h.b_start - 1
                                };
                                assert!(h.a_count + h.b_count > 0);
                                if hi > 0 {
                                    assert!(a0 > prev_a1);
                                    assert!(b0 > prev_b1);
                                }
                                prev_a1 = a0 + h.a_count;
                                prev_b1 = b0 + h.b_count;
                                let hs = stats(&h.edits);
                                h_add += hs.added;
                                h_del += hs.deleted;
                            }
                            assert_eq!(h_add, st.added);
                            assert_eq!(h_del, st.deleted);
                        }
                        if split_starts(av).len() <= 21 && split_starts(bv).len() <= 21 {
                            assert_eq!(
                                compare(
                                    av,
                                    bv,
                                    Options {
                                        algorithm: Algorithm::Minimal,
                                        space: Space::Exact,
                                        ignore_case: false,
                                        ignore_blank: false
                                    },
                                    3
                                )
                                .visible_stats(av, bv)
                                .equal,
                                lcs_length(av, bv)
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// --- large files, anchors, collisions, and duplicate-heavy fallback ----------------------------
#[test]
fn large_disjoint_skewed_and_moved_block_files_diff_and_reapply_cleanly() {
    rt::testing::check(|| {
        let big20 = numbered("line ", 0, 20000);
        let ch20 = churned_lines(20000);
        let e20 = check_roundtrip(&big20, &ch20, 3)?;
        let s20 = stats(&e20);
        assert_eq!(s20.deleted, 34);
        assert_eq!(s20.added, 22);
        assert_eq!(s20.equal, 19966);
        let miss20 = cat2(
            &numbered("line ", 0, 10000),
            &numbered("line ", 10001, 20000),
        );
        let h20 = group_hunks(
            &diff_prepared(&big20, &split_lines(&big20), &miss20, &split_lines(&miss20)),
            3,
        );
        assert_eq!(h20.len() as u64, 1);
        assert_eq!(h20[0].a_start, 9998);
        assert_eq!(h20[0].a_count, 7);
        assert_eq!(h20[0].b_count, 6);
        let left = numbered("left_", 0, 3500);
        let right = numbered("right_", 0, 3500);
        let elr = check_roundtrip(&left, &right, 3)?;
        let sd = stats(&elr);
        assert_eq!(sd.equal, 0);
        assert_eq!(sd.deleted, 3500);
        assert_eq!(sd.added, 3500);
        let tail_b = cat3(
            &numbered("tail_", 0, 1100),
            b"tail_changed\n",
            &numbered("tail_", 1101, 2200),
        );
        let sa = cat2(&numbered("head_a_", 0, 10), &numbered("tail_", 0, 2200));
        let sb = cat2(&numbered("head_b_", 0, 6500), &tail_b);
        let es = check_roundtrip(&sa, &sb, 2)?;
        assert_eq!(stats(&es).equal, 2199);
        let mut pa = Bytes::with_capacity(32768);
        let mut pb = Bytes::with_capacity(32768);
        rt::push_bytes(&mut pb, "anchor_1800\n".as_bytes());
        for i in 0..2400u64 {
            rt::push_bytes(
                &mut pa,
                (if i % 60 == 0 {
                    rt::text(&[&"anchor_", &i, &"\n"])
                } else {
                    Str::lit("dup_line\n")
                })
                .as_bytes(),
            );
            if i != 600 && i != 1800 {
                rt::push_bytes(
                    &mut pb,
                    (if i == 1205 {
                        Str::lit("inserted_unique\n")
                    } else if i % 60 == 0 {
                        rt::text(&[&"anchor_", &i, &"\n"])
                    } else {
                        Str::lit("dup_line\n")
                    })
                    .as_bytes(),
                );
            }
        }
        let _ = check_roundtrip(&pa, &pb, 0)?;
        let _ = check_roundtrip(&pa, &pb, 3)?;
        let ba = numbered("blk_", 0, 1600);
        let mut bb = Bytes::with_capacity(48000);
        for &oi in [0u64, 3, 1, 2, 4, 7, 5, 6].iter() {
            rt::push_bytes(&mut bb, &numbered("blk_", oi * 200, (oi + 1) * 200));
        }
        let ebk = check_roundtrip(&ba, &bb, 3)?;
        let sbk = stats(&ebk);
        assert_eq!(sbk.equal, 1200);
        assert_eq!(sbk.deleted, 400);
        assert_eq!(sbk.added, 400);
        // One leading edit, 300 shared lines (658 total >= SYNC_MIN_LINES=512, arms allow_band >= 64),
        // then 40 unique lines in a vs 16 in b (SYNC_WIN/2 = 12 < 16 < 40 < 48) so find_local_resync
        // must clamp band_lim to be - j.
        let mut ra = Bytes::new();
        let mut rb = Bytes::new();
        rt::push_bytes(&mut ra, "head_a\n".as_bytes());
        rt::push_bytes(&mut rb, "head_b\n".as_bytes());
        for i in 0..300u64 {
            rt::push_bytes(&mut ra, rt::text(&[&"shared_", &i, &"\n"]).as_bytes());
            rt::push_bytes(&mut rb, rt::text(&[&"shared_", &i, &"\n"]).as_bytes());
        }
        for i in 0..40u64 {
            rt::push_bytes(&mut ra, rt::text(&[&"tail_a_", &i, &"\n"]).as_bytes());
        }
        for i in 0..16u64 {
            rt::push_bytes(&mut rb, rt::text(&[&"tail_b_", &i, &"\n"]).as_bytes());
        }
        let _ = check_roundtrip(&ra, &rb, 3)?;
        Ok(())
    });
}

#[test]
fn forged_hash_collisions_never_make_distinct_lines_compare_equal() {
    rt::testing::check(|| {
        let l1 = Lines {
            starts: vec![0, 2],
            hashes: vec![7, 7],
        };
        let l2 = Lines {
            starts: vec![0, 2],
            hashes: vec![7, 7],
        };
        assert!(!l1.same(b"x\n", 0, &l2, b"y\n", 0));
        let a = cat3(
            &cat2(b"head_a\n", &numbered("same_line_", 1, 600)),
            b"collide_LEFT_line\n",
            &cat2(&numbered("same_line_", 601, 1199), b"tail_a\n"),
        );
        let b = cat3(
            &cat2(b"head_b\n", &numbered("same_line_", 1, 600)),
            b"collide_RGHT_line\n",
            &cat2(&numbered("same_line_", 601, 1199), b"tail_b\n"),
        );
        let la = split_lines(&a);
        let mut lb = split_lines(&b);
        lb.hashes[600] = la.hashes[600];
        let edits = diff_prepared(&a, &la, &b, &lb);
        let st = stats(&edits);
        assert_eq!(st.deleted, 3);
        assert_eq!(st.added, 3);
        assert_eq!(st.equal, 1197);
        check_script(&a, &b, &edits);
        let ca = rep("aa\n", 1100);
        let cb = rep("bb\n", 1100);
        let mut cla = split_lines(&ca);
        let mut clb = split_lines(&cb);
        for i in 0..cla.len() {
            cla.hashes[i as usize] = 42;
        }
        for j in 0..clb.len() {
            clb.hashes[j as usize] = 42;
        }
        let sc = stats(&diff_prepared(&ca, &cla, &cb, &clb));
        assert_eq!(sc.equal, 0);
        assert_eq!(sc.deleted, 1100);
        assert_eq!(sc.added, 1100);
        Ok(())
    });
}

#[test]
fn anchor_hash_table_rejects_duplicates_and_separates_nounique_from_noneshared() {
    rt::testing::check(|| {
        let mut a = Bytes::with_capacity(24000);
        let mut b = Bytes::with_capacity(24000);
        rt::push_bytes(&mut b, "row_100\nrow_200\n".as_bytes());
        for i in 0..1200u64 {
            let id = if i == 301 { 300 } else { i };
            rt::push_bytes(&mut a, rt::text(&[&"row_", &id, &"\n"]).as_bytes());
            if i != 301 {
                rt::push_bytes(&mut b, rt::text(&[&"row_", &i, &"\n"]).as_bytes());
            }
            if i == 200 {
                rt::push_bytes(&mut b, "row_200\n".as_bytes());
            }
        }
        let la = split_lines(&a);
        let lb = split_lines(&b);
        let mut work = Work { steps: WORK_BUDGET };
        let mut pool = AnchorPool {
            table: Vec::new(),
            chains: Vec::new(),
            piles: Piles {
                tails: Vec::new(),
                values: Vec::new(),
                prev: Vec::new(),
            },
        };
        match find_anchors(
            &a,
            &la,
            &b,
            &lb,
            0,
            la.len(),
            0,
            lb.len(),
            &mut work,
            &mut pool,
        ) {
            AnchorResult::Found(anchors) => {
                for k in 0..anchors.len() as u64 {
                    assert!(anchors[k as usize].ai != 100);
                    assert!(anchors[k as usize].ai != 200);
                    assert!(anchors[k as usize].ai != 300);
                    assert!(anchors[k as usize].ai != 301);
                }
                assert_eq!(anchors.len() as u64, 1196);
            }
            AnchorResult::NoneShared | AnchorResult::NoUnique => {
                assert!(false, "{}", "expected Found anchors")
            }
        }
        let _ = check_roundtrip(&a, &b, 0)?;
        let _ = check_roundtrip(&a, &b, 3)?;
        let da = cat3(
            &numbered("only_a_", 0, 500),
            b"shared_dup\nshared_dup\n",
            &numbered("only_a_", 502, 1100),
        );
        let db = cat3(
            &numbered("only_b_", 0, 500),
            b"shared_dup\nshared_dup\n",
            &numbered("only_b_", 502, 1100),
        );
        let dla = split_lines(&da);
        let dlb = split_lines(&db);
        let mut dw = Work { steps: WORK_BUDGET };
        assert!(matches!(
            find_anchors(
                &da,
                &dla,
                &db,
                &dlb,
                0,
                dla.len(),
                0,
                dlb.len(),
                &mut dw,
                &mut pool
            ),
            AnchorResult::NoUnique
        ));
        let _ = check_roundtrip(&da, &db, 3)?;
        let xa = numbered("disj_left_", 0, 1100);
        let xb = numbered("disj_right_", 0, 1100);
        let xla = split_lines(&xa);
        let xlb = split_lines(&xb);
        let mut xw = Work { steps: WORK_BUDGET };
        assert!(matches!(
            find_anchors(
                &xa,
                &xla,
                &xb,
                &xlb,
                0,
                xla.len(),
                0,
                xlb.len(),
                &mut xw,
                &mut pool
            ),
            AnchorResult::NoneShared
        ));
        let ex = check_roundtrip(&xa, &xb, 3)?;
        let xs = stats(&ex);
        assert_eq!(xs.equal, 0);
        assert_eq!(xs.deleted, 1100);
        assert_eq!(xs.added, 1100);
        Ok(())
    });
}

#[test]
fn nounique_diff_range_fallback_peels_duplicates_and_clears_the_anchor_min_cliff() {
    rt::testing::check(|| {
        let a1 = rep("x\n", 2500);
        let mut b1 = rep("y\n", 2500);
        {
            let n = b1.len() as u64;
            let s = &mut b1[..n as usize];
            s[2500] = b'x';
        }
        let e1 = check_roundtrip(&a1, &b1, 3)?;
        let s1 = stats(&e1);
        assert_eq!(s1.equal, 1);
        assert_eq!(s1.deleted, 2499);
        assert_eq!(s1.added, 2499);
        let a2 = rep("a\nb\n", 1500);
        let b2 = rep("a\nc\n", 1500);
        let e2 = check_roundtrip(&a2, &b2, 3)?;
        let s2 = stats(&e2);
        assert_eq!(s2.equal, 1500);
        assert_eq!(s2.deleted, 1500);
        assert_eq!(s2.added, 1500);
        let mut ca = Bytes::with_capacity(14000);
        let mut cb = Bytes::with_capacity(14000);
        for i in 0..1001u64 {
            rt::push_bytes(
                &mut ca,
                rt::text(&[&"category-", &(i % 26), &"\n"]).as_bytes(),
            );
            rt::push_bytes(
                &mut cb,
                rt::text(&[&"category-", &((i * 7) % 26), &"\n"]).as_bytes(),
            );
        }
        let ec = check_roundtrip(&ca, &cb, 3)?;
        assert!(stats(&ec).equal >= 300);
        Ok(())
    });
}

#[test]
fn nounique_diff_range_fallback_preserves_unmoved_blocks_and_never_starves_later_ranges() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut a3 = Bytes::with_capacity(64000);
        let mut b3 = Bytes::with_capacity(64000);
        let mut b4 = Bytes::with_capacity(64000);
        for i in 0..4000u64 {
            let k = t.pick(32);
            let line = rt::text(&[&"dup_", &k, &": payload\n"]);
            rt::push_bytes(&mut a3, line.as_bytes());
            if i % 20 == 7 {
                rt::push_bytes(
                    &mut b3,
                    rt::text(&[&"dup_", &((k + 1) & 31), &": payload\n"]).as_bytes(),
                );
            } else {
                rt::push_bytes(&mut b3, line.as_bytes());
                rt::push_bytes(&mut b4, line.as_bytes());
            }
        }
        let e3 = check_roundtrip(&a3, &b3, 3)?;
        assert!(stats(&e3).equal >= 3600);
        let e4 = check_roundtrip(&a3, &b4, 3)?;
        let s4 = stats(&e4);
        assert_eq!(s4.equal, 3800);
        assert_eq!(s4.deleted, 200);
        assert_eq!(s4.added, 0);
        let seq_len: u64 = 2500;
        let mut seq: Vec<u64> = Vec::with_capacity(seq_len as usize);
        for _ in 0..seq_len {
            seq.push(t.pick(5));
        }
        let mut ma = Bytes::with_capacity(20000);
        let mut mb = Bytes::with_capacity(20000);
        for i in 0..seq.len() as u64 {
            rt::push_bytes(
                &mut ma,
                rt::text(&[&"msg-", &seq[i as usize], &"\n"]).as_bytes(),
            );
        }
        for i in 600..seq.len() as u64 {
            rt::push_bytes(
                &mut mb,
                rt::text(&[&"msg-", &seq[i as usize], &"\n"]).as_bytes(),
            );
        }
        for i in 0..600u64 {
            rt::push_bytes(
                &mut mb,
                rt::text(&[&"msg-", &seq[i as usize], &"\n"]).as_bytes(),
            );
        }
        let em = check_roundtrip(&ma, &mb, 3)?;
        assert!(stats(&em).equal >= 1900);
        let mut ha = Bytes::with_capacity(140000);
        let mut hb = Bytes::with_capacity(140000);
        for _ in 0..2700u64 {
            let ka = t.pick(32);
            let kb = t.pick(32);
            rt::push_bytes(&mut ha, rt::text(&[&"dup-", &ka, &"\n"]).as_bytes());
            rt::push_bytes(&mut hb, rt::text(&[&"dup-", &kb, &"\n"]).as_bytes());
        }
        fill_dups(&mut t, 9300, 32, "dup-", 20, &mut ha, &mut hb);
        let eh = check_roundtrip(&ha, &hb, 3)?;
        assert!(stats(&eh).equal >= 8500);
        let mut ga = Bytes::with_capacity(50000);
        let mut gb = Bytes::with_capacity(50000);
        rt::push_bytes(&mut ga, "=== HEADER-START ===\n".as_bytes());
        rt::push_bytes(&mut gb, "=== HEADER-START ===\n".as_bytes());
        for _ in 0..3000u64 {
            let ka = t.pick(64);
            let kb = t.pick(64);
            rt::push_bytes(&mut ga, rt::text(&[&"row-", &ka, &"\n"]).as_bytes());
            rt::push_bytes(&mut gb, rt::text(&[&"row-", &kb, &"\n"]).as_bytes());
        }
        rt::push_bytes(&mut ga, "=== HEADER-MID ===\n".as_bytes());
        rt::push_bytes(&mut gb, "=== HEADER-MID ===\n".as_bytes());
        fill_dups(&mut t, 900, 64, "row-", 10, &mut ga, &mut gb);
        let eg = check_roundtrip(&ga, &gb, 3)?;
        assert!(stats(&eg).equal >= 750);
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// --- patch validation and spare-buffer threshold -----------------------------------------------
#[test]
fn apply_unified_rejects_malformed_patches_and_agrees_across_the_spare_buffer_threshold() {
    rt::testing::check(|| {
        assert_eq!(APPLY_SPARE_LIMIT, 67_108_864);
        for hdr in BAD_HUNK_HEADERS.iter().copied() {
            assert!(matches!(
                hunk_header(hdr.as_bytes(), 0, hdr.len() as u64),
                None
            ));
            check_err_limits(
                hdr,
                b"a\n",
                rt::text(&[&hdr, &"-a\n+b\n"]).as_bytes(),
                PatchError::BadHunk(0),
            );
        }
        for &non_hdr in ["ab -1 +1 @@\n", "@ -1 +1 @@\n"].iter() {
            assert!(matches!(
                hunk_header(non_hdr.as_bytes(), 0, non_hdr.len() as u64),
                None
            ));
            check_err_limits(non_hdr, b"a\n", non_hdr.as_bytes(), PatchError::NotAPatch);
        }
        for i in 0..PATCH_ERR_VECTORS.len() as u64 {
            check_err_limits(
                &rt::text(&[&"err[", &i, &"]"]),
                PATCH_ERR_VECTORS[i as usize].0.as_bytes(),
                PATCH_ERR_VECTORS[i as usize].1.as_bytes(),
                PATCH_ERR_VECTORS[i as usize].2,
            );
        }
        for (tag, base, patch, want) in VALID_PATCH_VECTORS.iter() {
            check_ok_limits(tag, base.as_bytes(), patch.as_bytes(), want.as_bytes())?;
        }
        let row50 = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n";
        let plus100 = rep(&rt::text(&[&"+", &row50]), 100);
        let want100 = rep(row50, 100);
        let hdr = "--- a\n+++ b\n@@ -1,1 +1,101 @@\n head\n";
        check_ok_limits(
            "grow ok",
            b"head\nmid\ntail\n",
            &cat3(hdr.as_bytes(), &plus100, b"@@ -3 +103 @@\n-tail\n+TAIL\n"),
            &cat3(b"head\n", &want100, b"mid\nTAIL\n"),
        )?;
        check_err_limits(
            "grow bad",
            b"head\nmid\ntail\n",
            &cat3(hdr.as_bytes(), &plus100, b"@@ -3 +103 @@\n-WRONG\n+TAIL\n"),
            PatchError::Mismatch(105),
        );
        Ok(())
    });
}

#[test]
fn mutated_patches_never_trap_report_in_range_line_indices_and_agree_with_hunk_header() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let injects: [Str; 6] = [
            Str::lit("\n--- x\n+++ y\n"),
            Str::lit("\ndiff --git a/x b/x\n"),
            Str::lit("\n\\ No newline at end of file\n"),
            Str::lit("\n\\ stray\n"),
            Str::lit("\n@@ -0 +1 @@\n"),
            Str::lit("\n+extra\n"),
        ];
        let tok: [Str; 12] = [
            Str::lit(" "),
            Str::lit("\t"),
            Str::lit("-"),
            Str::lit("+"),
            Str::lit(","),
            Str::lit("0"),
            Str::lit("1"),
            Str::lit("9"),
            Str::lit("999999999999999999"),
            Str::lit("x"),
            Str::lit("@@"),
            Str::lit("\r"),
        ];
        let repl: [u8; 8] = [0, b'\n', b'\r', b' ', b'-', b'+', b'@', b'\\'];
        let cases: [HeaderCase; 3] = [
            HeaderCase::Valid,
            HeaderCase::Perturbed,
            HeaderCase::RandomTokens,
        ];
        for _ in 0..120u64 {
            let a = gen_doc_tape(&mut t, 12, 4, DocStyle::Tricky);
            let b = gen_doc_tape(&mut t, 12, 4, DocStyle::Tricky);
            let mut mp = format_unified(&a, &b, "a/f", "b/f", t.pick(4));
            let n = mp.len() as u64;
            match t.pick(6) {
                0 => {
                    if n > 0 {
                        let cut = t.pick(n);
                        mp.truncate(cut as usize);
                    }
                }
                1 => {
                    if n > 0 {
                        let at = t.pick(n);
                        let ch = repl[t.pick(repl.len() as u64) as usize];
                        let s = &mut mp[..n as usize];
                        s[at as usize] = ch;
                    }
                }
                2 => rt::push_bytes(
                    &mut mp,
                    injects[t.pick(injects.len() as u64) as usize].as_bytes(),
                ),
                3 => {
                    if n > 1 {
                        let cut = t.pick(n - 1);
                        let tmp = cat3(
                            &(&mp)[..cut as usize],
                            injects[t.pick(injects.len() as u64) as usize].as_bytes(),
                            &(&mp)[cut as usize..n as usize],
                        );
                        mp = tmp;
                    }
                }
                4 => {
                    let mut base = rt::clone_vec(&a);
                    let bn = base.len() as u64;
                    if bn > 0 {
                        let at = t.pick(bn);
                        let s = &mut base[..bn as usize];
                        s[at as usize] ^= 1;
                    }
                    assert!(apply_err(&base, &mp) == apply_limit_err(&base, &mp, 0));
                }
                _ => {
                    if n > 0 && (&mp)[(n - 1) as usize] == b'\n' {
                        mp.truncate((n - 1) as usize);
                    }
                }
            }
            let pv = &mp[..];
            let p_lines = split_starts(pv).len() as u64 - 1;
            let r = apply_err(&a, pv);
            assert!(r == apply_limit_err(&a, pv, 0));
            match r {
                Some(PatchError::BadHunk(at))
                | Some(PatchError::Mismatch(at))
                | Some(PatchError::MultiFile(at)) => {
                    assert!(at <= p_lines);
                }
                Some(PatchError::NotAPatch) | None => {}
            }
            let hcase = cases[t.pick(cases.len() as u64) as usize];
            let hdr = match hcase {
                HeaderCase::Valid => gen_valid_hunk_header(&mut t),
                HeaderCase::Perturbed => {
                    let mut h = gen_valid_hunk_header(&mut t);
                    let hn = h.len() as u64;
                    let body = hn - 1;
                    match t.pick(3) {
                        0 => {
                            let at = 2 + t.pick(body - 2);
                            let ch = repl[t.pick(repl.len() as u64) as usize];
                            let s = &mut h[..hn as usize];
                            s[at as usize] = if ch == b'\n' { b'x' } else { ch };
                        }
                        1 => {
                            let cut = 2 + t.pick(body - 2);
                            let tmp = cat2(
                                &(&h)[..cut as usize],
                                &(&h)[(cut + 1) as usize..hn as usize],
                            );
                            h = tmp;
                        }
                        _ => {
                            let cut = 2 + t.pick(body - 1);
                            let tmp = cat3(
                                &(&h)[..cut as usize],
                                tok[t.pick(tok.len() as u64) as usize].as_bytes(),
                                &(&h)[cut as usize..hn as usize],
                            );
                            h = tmp;
                        }
                    }
                    h
                }
                HeaderCase::RandomTokens => {
                    let mut h = Bytes::with_capacity(32);
                    rt::push_bytes(&mut h, "@@".as_bytes());
                    for _ in 0..t.uint_span(1, 8) {
                        rt::push_bytes(&mut h, tok[t.pick(tok.len() as u64) as usize].as_bytes());
                    }
                    rt::push_byte(&mut h, b'\n');
                    h
                }
            };
            let parsed = hunk_header(&hdr, 0, hdr.len() as u64);
            if matches!(hcase, HeaderCase::Valid) {
                assert!(matches!(parsed, Some(_)));
            }
            assert!(
                matches!(parsed, None)
                    == (apply_err(b"a\n", &cat2(&hdr, b"-a\n+b\n"))
                        == Some(PatchError::BadHunk(0)))
            );
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// --- SIMD, prefix/suffix, sparse, aligned, streaming, ABI, and merge3 --------------------------
#[test]
fn same_without_cr_same_lines_normalized_and_bytes_eq_inline_cover_byte_seams_and_zero_alloc_scans()
{
    rt::testing::check(|| {
        let mut a = rep_b(b'a', 270);
        let an = a.len() as u64;
        let mut b = rep_b(b'a', an);
        let bn = b.len() as u64;
        assert!(same_without_cr(&a, &b));
        for off in 0..an {
            let sa = &mut a[..an as usize];
            let sb = &mut b[..bn as usize];
            sb[off as usize] = b'b';
            assert!(!same_without_cr(sa, sb));
            sa[off as usize] = b'\r';
            sb[off as usize] = b'\r';
            assert!(same_without_cr(sa, sb));
            sb[off as usize] = b'a';
            assert!(!same_without_cr(sa, sb));
            sa[off as usize] = b'a';
        }
        let ca = cat2(&rep_b(b'a', 100), b"\r\nb");
        let cb = cat2(&rep_b(b'a', 100), b"\nb");
        let pad = "abcdefghijklmnopqrstuvwxyz0123456789";
        assert!(same_without_cr(&ca, &cb));
        assert!(same_without_cr(&cb, &ca));
        assert!(same_without_cr(
            &cat2(&rep_b(b'\r', 32), b"\r\nc"),
            &cat2(&rep_b(b'\r', 32), b"\nc")
        ));
        assert!(same_without_cr(
            rt::text(&[&pad, &"\r\n", &pad, &"\r"]).as_bytes(),
            rt::text(&[&pad, &"\n", &pad]).as_bytes()
        ));
        assert!(!same_without_cr(
            rt::text(&[&pad, &"\r\nx"]).as_bytes(),
            rt::text(&[&pad, &"\ny"]).as_bytes()
        ));
        for (x, y, sp, ic, want) in SAME_LINES_VECTORS.iter() {
            assert!(
                same_lines(
                    x.as_bytes(),
                    y.as_bytes(),
                    Options {
                        space: *sp,
                        ignore_case: *ic,
                        ignore_blank: false,
                        algorithm: Algorithm::Standard
                    }
                ) == *want
            );
        }
        let o_tcb = Options {
            space: Space::Trailing,
            ignore_case: true,
            ignore_blank: true,
            algorithm: Algorithm::Standard,
        };
        assert!(same_lines(
            rt::text(&[&pad, &"  A\tB \n", &pad]).as_bytes(),
            rt::text(&[&pad, &" a b\n", &pad]).as_bytes(),
            Options {
                space: Space::Change,
                ignore_case: true,
                ignore_blank: false,
                algorithm: Algorithm::Standard
            }
        ));
        assert!(!same_lines(
            rt::text(&[&pad, &" ab\n"]).as_bytes(),
            rt::text(&[&pad, &" a b\n"]).as_bytes(),
            Options {
                space: Space::Change,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard
            }
        ));
        assert!(same_lines(b"A \t\nB\r\n", b"a\r\nb \n", o_tcb));
        assert!(!same_lines(b"a \n\nb\t\n", b"a\nb\n", o_tcb));
        assert!(
            !compare(b"A \t\n\nB\r\n", b"a\nb \n", o_tcb, 3).changed(b"A \t\n\nB\r\n", b"a\nb \n")
        );
        assert!(
            &normalized(
                b"AbC_XyZ\n",
                Options {
                    space: Space::Exact,
                    ignore_case: false,
                    ignore_blank: false,
                    algorithm: Algorithm::Standard
                }
            ) == b"AbC_XyZ\n"
        );
        assert!(
            &normalized(
                b"AbC_XyZ\n",
                Options {
                    ignore_case: true,
                    space: Space::Exact,
                    ignore_blank: false,
                    algorithm: Algorithm::Standard
                }
            ) == b"abc_xyz\n"
        );
        let lo_lut: [u8; 10] = [b'a', b'z', b'@', b'[', b'`', b'{', 0xc1, b'm', b'm', b'm'];
        let hi_lut: [u8; 10] = [b'A', b'Z', b'@', b'[', b'`', b'{', 0xc1, b'M', b'M', b'M'];
        let ic = Options {
            ignore_case: true,
            space: Space::Exact,
            ignore_blank: false,
            algorithm: Algorithm::Standard,
        };
        for len in 0..80u64 {
            let u = (0..len).map(|i| (33 + (i % 90)) as u8).collect::<Vec<_>>();
            let mut v: Vec<u8> = Vec::with_capacity(len as usize);
            v.extend_from_slice(&u);
            assert!(bytes_eq_inline(&u, &v));
            for off in 0..len {
                v[off as usize] ^= 1;
                assert!(!bytes_eq_inline(&u, &v));
                v[off as usize] ^= 1;
            }
            let mut lo = Bytes::with_capacity(len as usize);
            let mut hi = Bytes::with_capacity(len as usize);
            for i in 0..len {
                rt::push_byte(&mut lo, lo_lut[(i % lo_lut.len() as u64) as usize]);
                rt::push_byte(&mut hi, hi_lut[(i % hi_lut.len() as u64) as usize]);
            }
            assert!(same_lines(&lo, &hi, ic));
            assert!(&normalized(&hi, ic) == &lo);
            if len > 0 {
                let mut bad = rt::clone_vec(&hi);
                {
                    let s = &mut bad[..len as usize];
                    s[(len - 1) as usize] = 0xe1;
                }
                let mut at0 = rt::clone_vec(&lo);
                {
                    let s = &mut at0[..len as usize];
                    s[0] = b'@';
                }
                let mut bk0 = rt::clone_vec(&lo);
                {
                    let s = &mut bk0[..len as usize];
                    s[0] = b'`';
                }
                assert!(!same_lines(&lo, &bad, ic));
                assert!(!same_lines(&at0, &bk0, ic));
            }
        }
        for &sp in [Space::Exact, Space::Trailing, Space::Change, Space::All].iter() {
            for &ignore_case in [false, true].iter() {
                assert!(scan_zero_alloc(
                    &a,
                    &b,
                    b"@@ -1,2 +1,2 @@\n",
                    Options {
                        space: sp,
                        ignore_case,
                        ignore_blank: false,
                        algorithm: Algorithm::Standard
                    }
                ));
            }
        }
        Ok(())
    });
}

#[test]
fn same_without_cr_same_lines_normalized_and_bytes_eq_inline_match_scalar_references() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0..80u64 {
            let ra = gen_ws_bytes(&mut t);
            let rb = if t.bool() {
                let mut copy = rt::clone_vec(&ra);
                let cn = copy.len() as u64;
                if cn > 0 {
                    let edits = t.uint_span(1, 3);
                    {
                        let s = &mut copy[..cn as usize];
                        for _ in 0..edits {
                            s[t.pick(cn) as usize] =
                                WS_ALPHA[t.pick(WS_ALPHA.len() as u64) as usize];
                        }
                    }
                }
                if t.pick(3) == 0 {
                    rt::push_byte(&mut copy, WS_ALPHA[t.pick(WS_ALPHA.len() as u64) as usize]);
                }
                copy
            } else {
                gen_ws_bytes(&mut t)
            };
            let av = &ra[..];
            let bv = &rb[..];
            assert!(bytes_eq_inline(av, bv) == ref_bytes_eq(av, bv));
            assert!(same_without_cr(av, bv) == ref_same_without_cr(av, bv));
            for &sp in [Space::Exact, Space::Trailing, Space::Change, Space::All].iter() {
                for &ignore_case in [false, true].iter() {
                    let o = Options {
                        space: sp,
                        ignore_case,
                        ignore_blank: false,
                        algorithm: Algorithm::Standard,
                    };
                    let na = ref_normalize(av, o);
                    let nb = ref_normalize(bv, o);
                    assert!(&normalized(av, o) == &na);
                    assert!(same_lines(av, bv, o) == (&na == &nb));
                }
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn line_eq_probe_snake_and_fused_prefix_suffix_counters_match_at_every_byte_seam() {
    rt::testing::check(|| {
        for len in 1..41u64 {
            let a = rep_b(b'a', len);
            let mut b = rep_b(b'a', len);
            let sa: [u64; 2] = [0, len];
            assert!(line_eq_probe(&a, 0, len, &b, 0, len, len));
            assert_eq!(snake(&a, &sa, 0, &b, &sa, 0), 1);
            for off in 0..len {
                let mb = &mut b[..len as usize];
                mb[off as usize] = b'b';
                assert_eq!(snake(&a, &sa, 0, mb, &sa, 0), 0);
                // `line_eq_probe` is exact for `len <= 24`, and probes head/mid/tail 8-byte words above.
                let probed = len <= 24
                    || off < 8
                    || off >= len - 8
                    || (off >= ((len - 8) >> 1) && off < ((len - 8) >> 1) + 8);
                if probed {
                    assert!(!line_eq_probe(&a, 0, len, mb, 0, len, len));
                }
                mb[off as usize] = b'a';
            }
        }
        let mut base = Bytes::with_capacity(5120);
        for i in 0..512u64 {
            rt::push_bytes(
                &mut base,
                rt::text(&[&"abcd", &(i % 10), &"efgh\n"]).as_bytes(),
            );
        }
        let av = &base[..];
        let (p_eq, nl_eq) = common_prefix_with_lines(av, av);
        assert_eq!(p_eq, av.len() as u64);
        assert_eq!(nl_eq, 512);
        for &off in [
            0u64, 1, 9, 10, 15, 16, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 2560,
            4863, 4864, 5110, 5118, 5119,
        ]
        .iter()
        {
            let mut mb = rt::clone_vec(&base);
            let mn = mb.len() as u64;
            {
                let sb = &mut mb[..mn as usize];
                sb[off as usize] = if sb[off as usize] == b'Z' { b'Y' } else { b'Z' };
            }
            let bv = &mb[..];
            let (p, nl) = common_prefix_with_lines(av, bv);
            let pref = snap_prefix_line(av, p);
            let (suf, snl) = common_suffix_lines_counted(av, bv, pref);
            assert_eq!(p, off);
            assert_eq!(nl, rt::bytes::count_byte(&av[..off as usize], b'\n'));
            assert_eq!(suf, common_suffix_lines(av, bv, pref));
            assert_eq!(
                snl,
                rt::bytes::count_byte(&av[(av.len() as u64 - suf) as usize..av.len()], b'\n')
            );
            let _ = check_roundtrip(av, bv, 3)?;
        }
        let _ = check_roundtrip(av, &cat3(&av[..2560], b"X", &av[2560..av.len()]), 3)?;
        let long = rep_b(b'x', 300);
        let ln = long.len() as u64;
        for &p in [0u64, 1, 31, 32, 63, 64, 65, 128, ln - 1, ln].iter() {
            assert_eq!(snap_prefix_line(&long, p), 0);
        }
        let mut with_nl = rt::clone_vec(&long);
        let wn = with_nl.len() as u64;
        {
            let s = &mut with_nl[..wn as usize];
            s[100] = b'\n';
            s[200] = b'\n';
        }
        let wv = &with_nl[..];
        assert_eq!(snap_prefix_line(wv, 100), 0);
        assert_eq!(snap_prefix_line(wv, 101), 101);
        assert_eq!(snap_prefix_line(wv, 200), 101);
        assert_eq!(snap_prefix_line(wv, 201), 201);
        assert_eq!(snap_prefix_line(wv, wv.len() as u64), 201);
        assert_eq!(rewind_lines(wv, 201, 1), 101);
        assert_eq!(rewind_lines(wv, 201, 2), 0);
        Ok(())
    });
}

#[test]
fn sparse_script_aligned_js_exact_and_compare_match_their_reference_paths() {
    rt::testing::check(|| {
        for &extra in [0u64, 1, 3, 12, 25].iter() {
            let a = numbered("row_", 0, 400);
            let mut b = Bytes::with_capacity(((400 + extra) * 16) as usize);
            for i in 0..400u64 {
                rt::push_bytes(
                    &mut b,
                    (if i % 10 == 0 {
                        rt::text(&[&"mod_", &i, &"\n"])
                    } else {
                        rt::text(&[&"row_", &i, &"\n"])
                    })
                    .as_bytes(),
                );
                if i < extra {
                    rt::push_bytes(&mut b, rt::text(&[&"ins_", &i, &"\n"]).as_bytes());
                }
            }
            let sa = split_starts(&a);
            let sb = split_starts(&b);
            let mut t1: Vec<u32> = Vec::new();
            let mut r1: Vec<u32> = Vec::new();
            let mut e1: Vec<Edit> = Vec::new();
            let mut t2: Vec<u32> = Vec::new();
            let mut e2: Vec<Edit> = Vec::new();
            assert!(
                sparse_script(&a, &sa, &b, &sb, &mut t1, &mut r1, &mut e1)
                    == sparse_within(&a, &sa, &b, &sb, &mut t2, &mut e2, u64::MAX)
            );
            check_edits("sparse fwd", &e1, &e2);
            t1.clear();
            e1.clear();
            t2.clear();
            e2.clear();
            assert!(
                sparse_script(&b, &sb, &a, &sa, &mut t1, &mut r1, &mut e1)
                    == sparse_within(&b, &sb, &a, &sa, &mut t2, &mut e2, u64::MAX)
            );
            check_edits("sparse rev", &e1, &e2);
        }
        let sp_a = numbered("a_row_", 0, 2100);
        let mut sp_b = Bytes::with_capacity(28000);
        for i in 0..2100u64 {
            rt::push_bytes(
                &mut sp_b,
                (if i % 40 == 5 && i < 2000 {
                    rt::text(&[&"b_row_", &i, &"\n"])
                } else {
                    rt::text(&[&"a_row_", &i, &"\n"])
                })
                .as_bytes(),
            );
        }
        let sp_sa = split_starts(&sp_a);
        let sp_sb = split_starts(&sp_b);
        let mut sp_tr: Vec<u32> = Vec::new();
        let mut sp_row: Vec<u32> = Vec::new();
        let mut sp_out: Vec<Edit> = Vec::new();
        let mut js_w = JsScratch {
            vf: Vec::new(),
            row: Vec::new(),
            ta: Vec::new(),
            tb: Vec::new(),
            trace: Vec::new(),
            rev: Vec::new(),
        };
        let mut js_out: Vec<Edit> = Vec::new();
        assert!(sparse_script(
            &sp_a,
            &sp_sa,
            &sp_b,
            &sp_sb,
            &mut sp_tr,
            &mut sp_row,
            &mut sp_out
        ));
        assert_eq!(stats(&sp_out).added, 50);
        assert_eq!(stats(&sp_out).deleted, 50);
        assert!(js_exact(
            &sp_a,
            &sp_sa,
            &sp_b,
            &sp_sb,
            &mut js_w,
            &mut js_out
        ));
        check_edits("sparse tagged", &sp_out, &js_out);
        let jt_a = numbered("j_old_", 0, 60);
        let mut jt_b = Bytes::with_capacity(1024);
        for i in 0..60u64 {
            rt::push_bytes(
                &mut jt_b,
                (if i % 3 == 1 {
                    rt::text(&[&"j_new_", &i, &"\n"])
                } else {
                    rt::text(&[&"j_old_", &i, &"\n"])
                })
                .as_bytes(),
            );
        }
        let mut jt_out: Vec<Edit> = Vec::new();
        let mut jt_sp: Vec<Edit> = Vec::new();
        assert!(js_exact(
            &jt_a,
            &split_starts(&jt_a),
            &jt_b,
            &split_starts(&jt_b),
            &mut js_w,
            &mut jt_out
        ));
        assert_eq!(stats(&jt_out).added, 20);
        assert_eq!(stats(&jt_out).deleted, 20);
        assert!(js_exact(
            b"k1\nk2\nk3\n",
            &split_starts(b"k1\nk2\nk3\n"),
            b"k1\nkX\nk3\n",
            &split_starts(b"k1\nkX\nk3\n"),
            &mut js_w,
            &mut jt_sp
        ));
        assert_eq!(jt_sp.len() as u64, 4);
        assert!(matches!(jt_sp[1].op, EditOp::Delete));
        assert!(matches!(jt_sp[2].op, EditOp::Insert));
        for (pa, pb) in [
            (Str::lit("a\nb\nc\n"), Str::lit("a\nX\nc\n")),
            (Str::lit("a\na\nc\n"), Str::lit("a\nX\nc\n")),
            (Str::lit("a\nb\nb\nc\n"), Str::lit("a\nb\nc\n")),
            (Str::lit("a\nb\nc\n"), Str::lit("a\nb\nb\nc\n")),
            (Str::lit("a\nb\nc\n"), Str::lit("a\nX\nY\nb\nc\n")),
            (Str::lit("a\nX\nY\nc\n"), Str::lit("a\nc\n")),
            (Str::lit("a\nb\na\nb\nc\n"), Str::lit("a\nb\nc\n")),
            (Str::lit("a\nb\nc\n"), Str::lit("a\nb\nc\n")),
        ]
        .iter()
        {
            let sa = split_starts(pa.as_bytes());
            let sb = split_starts(pb.as_bytes());
            let mut want: Vec<Edit> = Vec::new();
            let mut work = Work {
                steps: REPORT_BUDGET,
            };
            let mut vf: Vec<i32> = Vec::new();
            let mut vb: Vec<i32> = Vec::new();
            class_range(
                pa.as_bytes(),
                &sa,
                pb.as_bytes(),
                &sb,
                0,
                0,
                SearchKind::Standard,
                &mut want,
                &mut work,
                &mut vf,
                &mut vb,
            );
            check_edits(
                "aligned",
                &aligned(
                    pa.as_bytes(),
                    &sa,
                    pb.as_bytes(),
                    &sb,
                    0,
                    0,
                    Algorithm::Standard,
                ),
                &merge_edits(want),
            );
        }
        let (pre, suf, big_a, big_b) = make_trimmed_base();
        let av = &big_a[..];
        let bv = &big_b[..];
        assert!(
            !compare(
                av,
                bv,
                Options {
                    space: Space::Change,
                    ignore_case: true,
                    ignore_blank: false,
                    algorithm: Algorithm::Standard
                },
                3
            )
            .changed(av, bv)
        );
        assert!(
            compare(
                av,
                bv,
                Options {
                    ignore_case: true,
                    space: Space::Exact,
                    ignore_blank: false,
                    algorithm: Algorithm::Standard
                },
                3
            )
            .changed(av, bv)
        );
        assert!(
            !compare(
                av,
                av,
                Options {
                    space: Space::All,
                    ignore_case: false,
                    ignore_blank: false,
                    algorithm: Algorithm::Standard
                },
                3
            )
            .changed(av, av)
        );
        let lo_a = cat3(&pre, b"mid_old_lower\n", &suf);
        let lo_b = cat3(&pre, b"mid_new_lower\n", &suf);
        let c_ic = compare(
            &lo_a,
            &lo_b,
            Options {
                ignore_case: true,
                space: Space::Exact,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let st_lo = c_ic.visible_stats(&lo_a, &lo_b);
        assert!(c_ic.changed(&lo_a, &lo_b));
        assert_eq!(st_lo.added, 1);
        assert_eq!(st_lo.deleted, 1);
        check_edits(
            "lower ic",
            &c_ic.edits,
            &compare(
                &lo_a,
                &lo_b,
                Options {
                    space: Space::Exact,
                    ignore_case: false,
                    ignore_blank: false,
                    algorithm: Algorithm::Standard,
                },
                3,
            )
            .edits,
        );
        let cm = compare(
            b"u1\nx\nu2\ny\nu3\n",
            b"u1\nz\nu2\nw\nu3\n",
            Options {
                algorithm: Algorithm::Minimal,
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
            },
            3,
        );
        let sm = cm.visible_stats(b"u1\nx\nu2\ny\nu3\n", b"u1\nz\nu2\nw\nu3\n");
        assert!(cm.changed(b"u1\nx\nu2\ny\nu3\n", b"u1\nz\nu2\nw\nu3\n"));
        assert_eq!(sm.added, 2);
        assert_eq!(sm.deleted, 2);
        assert_eq!(cm.edits.len() as u64, 7);
        assert!(cm.edits[0] == ed(EditOp::Equal, 0, 1, 0, 1));
        assert!(cm.edits[3] == ed(EditOp::Equal, 2, 1, 2, 1));
        assert!(cm.edits[6] == ed(EditOp::Equal, 4, 1, 4, 1));
        let cs = compare(
            b"a\nb\n",
            b"b\na\n",
            Options {
                algorithm: Algorithm::Minimal,
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
            },
            3,
        );
        let ss = cs.visible_stats(b"a\nb\n", b"b\na\n");
        assert!(cs.changed(b"a\nb\n", b"b\na\n"));
        assert_eq!(ss.added, 1);
        assert_eq!(ss.deleted, 1);
        assert_eq!(ss.equal, 1);
        Ok(())
    });
}

#[test]
fn rows_and_unified_streaming_match_single_shot_references_and_finish_in_one_push() {
    rt::testing::check(|| {
        let mut doc = Bytes::new();
        for &len in [1u64, 7, 16, 31, 32, 33, 48, 63, 64, 65, 96].iter() {
            for _ in 1..len {
                rt::push_byte(&mut doc, b'a');
            }
            rt::push_byte(&mut doc, b'\n');
        }
        rt::push_bytes(&mut doc, "tail_no_nl".as_bytes());
        let ds = split_starts(&doc);
        let (full, full_steps) = stream_rows(
            &doc,
            &ds,
            "+",
            Ink::Added,
            Presentation {
                color: false,
                expand_tabs: false,
                initial_tab: false,
                suppress_blank_empty: false,
            },
            u64::MAX,
        );
        assert_eq!(full_steps, 1);
        for &cap in [1u64, 5, 32, 64, 128, 512].iter() {
            let (got, _) = stream_rows(
                &doc,
                &ds,
                "+",
                Ink::Added,
                Presentation {
                    color: false,
                    expand_tabs: false,
                    initial_tab: false,
                    suppress_blank_empty: false,
                },
                cap,
            );
            assert!(&got == &full);
        }
        let ra = "keep\nold\tline\ntail_a";
        let rb = "keep\nnew\tline\ntail_b";
        let ras = split_starts(ra.as_bytes());
        let (fr, fr_steps) = stream_rows(
            ra.as_bytes(),
            &ras,
            "-",
            Ink::Removed,
            Presentation {
                expand_tabs: true,
                color: false,
                initial_tab: false,
                suppress_blank_empty: false,
            },
            u64::MAX,
        );
        assert_eq!(fr_steps, 1);
        let (cr, rs) = stream_rows(
            ra.as_bytes(),
            &ras,
            "-",
            Ink::Removed,
            Presentation {
                expand_tabs: true,
                color: false,
                initial_tab: false,
                suppress_blank_empty: false,
            },
            1,
        );
        assert!(rs > 1);
        assert!(&cr == &fr);
        let cmp = compare(
            ra.as_bytes(),
            rb.as_bytes(),
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            1,
        );
        let mut at: u64 = 0;
        let Some(sec) = cmp.next(ra.as_bytes(), rb.as_bytes(), 1, &mut at) else {
            assert!(false, "{}", "expected diff section");
            return Ok(());
        };
        let (fu, fu_steps) = stream_unified(
            ra.as_bytes(),
            rb.as_bytes(),
            &cmp,
            sec,
            Presentation {
                color: false,
                expand_tabs: false,
                initial_tab: false,
                suppress_blank_empty: false,
            },
            u64::MAX,
        );
        assert_eq!(fu_steps, 1);
        let (cu, us) = stream_unified(
            ra.as_bytes(),
            rb.as_bytes(),
            &cmp,
            sec,
            Presentation {
                color: false,
                expand_tabs: false,
                initial_tab: false,
                suppress_blank_empty: false,
            },
            2,
        );
        assert!(us > 1);
        assert!(&cu == &fu);
        let ca = "k1\nk2\nk3\nold1\nold2\n";
        let cb = "k1\nk2\nk3\nnew1\nnew2\n";
        let ccmp = compare(
            ca.as_bytes(),
            cb.as_bytes(),
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let mut cat: u64 = 0;
        let Some(csec) = ccmp.next(ca.as_bytes(), cb.as_bytes(), 3, &mut cat) else {
            assert!(false, "{}", "expected colored diff section");
            return Ok(());
        };
        let (co, co_steps) = stream_unified(
            ca.as_bytes(),
            cb.as_bytes(),
            &ccmp,
            csec,
            Presentation {
                color: true,
                expand_tabs: false,
                initial_tab: false,
                suppress_blank_empty: false,
            },
            u64::MAX,
        );
        assert_eq!(co_steps, 1);
        let cs = bytes_to_str(&co)?;
        assert!(cs.contains(" k1\n k2\n k3\n"));
        assert!(cs.contains("\x1b[31m-old1\x1b[0m\n"));
        Ok(())
    });
}

#[test]
fn differ_and_abi_fast_paths_match_jsdiff_and_pack_runs_across_trimmed_and_truncated_buffers() {
    rt::testing::check(|| {
        let mut small: [u8; 20] = [0u8; 20];
        assert_eq!(
            abi_unified(b"f", b"f", b"same\n", b"same\n", b"", b"", 3, 0, &mut small),
            1
        );
        assert_eq!(small[0], b'\n');
        assert_eq!(abi_lines(b"same\ntwo", b"same\ntwo", &mut small), 56);
        assert_eq!(load_u32_le(&small, 0), 1);
        assert_eq!(load_u32_le(&small, 4), 1);
        assert!(
            abi_patch(
                b"a",
                b"b",
                b"x\n",
                b"y\n",
                b"",
                b"",
                3,
                BDIFF_FILE_HEADERS,
                &mut small
            ) > 20
        );
        assert_eq!(load_u32_le(&small, 0), 1);
        assert_eq!(load_u32_le(&small, 4), 1);
        let (pre, suf, big_a, big_b) = make_trimmed_base();
        let av = &big_a[..];
        let bv = &big_b[..];
        let big_d = cat2(av, b"tail_extra");
        let mut owned: Vec<u8> = Vec::new();
        owned.extend_from_slice(av);
        let mut dr = Differ::new(owned);
        dr.update(av, Algorithm::Standard);
        assert_eq!(dr.edits().len() as u64, 1);
        assert!(matches!(dr.edits()[0].op, EditOp::Equal));
        dr.update(bv, Algorithm::Standard);
        assert_eq!(dr.edits().len() as u64, 4);
        assert!(matches!(dr.edits()[1].op, EditOp::Delete));
        assert!(matches!(dr.edits()[2].op, EditOp::Insert));
        dr.update(&big_d, Algorithm::Standard);
        assert_eq!(dr.edits().len() as u64, 2);
        assert!(matches!(dr.edits()[1].op, EditOp::Insert));
        let mut buf: [u8; 4096] = [0u8; 4096];
        let mut ref_buf: [u8; 4096] = [0u8; 4096];
        assert_eq!(abi_lines(av, av, &mut buf), 56);
        assert_eq!(load_u32_le(&buf, 4), 1);
        assert_eq!(abi_lines(av, bv, &mut buf), 176);
        assert_eq!(load_u32_le(&buf, 4), 1);
        let la_b = split_lines(av);
        let lb_b = split_lines(bv);
        let rjb = jsdiff_runs(av, &la_b, bv, &lb_b);
        let jpb = jsdiff_patch(
            av,
            &la_b,
            bv,
            &lb_b,
            &rjb.runs,
            BDIFF_FILE_HEADERS,
            b"a",
            b"b",
            b"",
            b"",
            2,
        );
        let n_uni = abi_unified(
            b"a",
            b"b",
            av,
            bv,
            b"",
            b"",
            2,
            BDIFF_FILE_HEADERS,
            &mut buf,
        );
        assert_eq!(n_uni, jpb.patch.len() as u64 as i64);
        assert!(&buf[..n_uni as u64 as usize] == &jpb.patch);
        let n_rb = pack_runs(&rjb.runs, rjb.exact, &mut ref_buf);
        assert_eq!(abi_lines(av, bv, &mut buf), n_rb);
        assert!(&buf[..n_rb as u64 as usize] == &ref_buf[..n_rb as u64 as usize]);
        let col = cat3(&pre, b"suffix_line_9876543210_\n", &suf);
        let rjc = jsdiff_runs(av, &split_lines(av), &col, &split_lines(&col));
        let n_rc = pack_runs(&rjc.runs, rjc.exact, &mut ref_buf);
        assert_eq!(abi_lines(av, &col, &mut buf), n_rc);
        assert!(&buf[..n_rc as u64 as usize] == &ref_buf[..n_rc as u64 as usize]);
        let pp = rep("p\n", 2048);
        let a1 = cat2(&pp, b"x\n");
        let b1 = cat2(&pp, b"z\nx\nx\n");
        let a2 = cat2(&pp, b"x\ny\n");
        let b2 = cat2(&pp, b"z\nx\nx\ny\n");
        let a3 = cat2(&pp, b"x");
        let b3 = cat2(&pp, b"z\nx\nx");
        let b4 = cat2(&pp, b"z\nw\nx\n");
        check_abi_pair(&a1, &b1, 4, 2);
        check_abi_pair(&b1, &a1, 4, 2);
        check_abi_pair(&a2, &b2, 5, 2);
        check_abi_pair(&b2, &a2, 5, 2);
        check_abi_pair(&a3, &b3, 3, 1);
        check_abi_pair(&b3, &a3, 3, 1);
        check_abi_pair(&a1, &b4, 3, 1);
        check_abi_pair(&b4, &a1, 3, 1);
        Ok(())
    });
}

#[test]
fn merge_lines_3way_resolves_disjoint_edits_cleanly_and_formats_zdiff3_conflicts() {
    rt::testing::check(|| {
        let m1 = merge_lines_3way(
            b"a\nb\nc\n",
            b"X\nb\nc\n",
            b"a\nb\nY\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        let m2 = merge_lines_3way(
            b"a\nb\nc\n",
            b"a\nb\nY\n",
            b"X\nb\nc\n",
            &Merge3Options {
                marker_size: 7,
                style: ConflictStyle::Merge,
                base_label: Str::new(),
                ours_label: Str::new(),
                theirs_label: Str::new(),
                union_lists: false,
                eol: Str::new(),
            },
        );
        let mz = merge_lines_3way(
            b"h\nbase\nt",
            b"h\nours\nt",
            b"h\ntheirs\nt",
            &Merge3Options {
                style: ConflictStyle::Zdiff3,
                ours_label: Str::lit("ours"),
                base_label: Str::lit("base"),
                theirs_label: Str::lit("theirs"),
                marker_size: 7,
                union_lists: false,
                eol: Str::new(),
            },
        );
        assert_eq!(m1.conflicts, 0);
        assert!(&m1.bytes == b"X\nb\nY\n");
        assert_eq!(m2.conflicts, 0);
        assert!(&m2.bytes == b"X\nb\nY\n");
        assert_eq!(mz.conflicts, 1);
        assert!(
            &mz.bytes
                == b"h\n<<<<<<< ours\nours\n||||||| base\nbase\n=======\ntheirs\n>>>>>>> theirs\nt"
        );
        Ok(())
    });
}

// --- dictionary guards and frontier work budget ------------------------------------------------
#[test]
fn dictionary_indexing_guards_invalid_inputs_and_shrinks_active_cap_on_reuse() {
    rt::testing::check(|| {
        let e8: [u8; 0] = [];
        let es: [u64; 0] = [];
        let zs: [u64; 1] = [0];
        let short: [u32; 1] = [1];
        let starts: [u64; 3] = [0, 2, 4];
        let mut left: Vec<u32> = Vec::new();
        let mut right: Vec<u32> = Vec::new();
        let mut dict = Dictionary {
            slots: Vec::new(),
            items: Vec::new(),
            small: Vec::new(),
            active_cap: 0,
        };
        index_into_dict(&e8, &es, &mut left, &mut dict);
        assert_eq!(dict.items.len() as u64, 0);
        assert_eq!(left.len() as u64, 0);
        index_into_dict(b"a\nb\n", &starts, &mut left, &mut dict);
        assert_eq!(dict.items.len() as u64, 2);
        assert_eq!(left.len() as u64, 2);
        index_into_dict_small(&e8, &es, &mut left, &mut dict);
        assert_eq!(dict.items.len() as u64, 0);
        assert_eq!(dict.small.len() as u64, 0);
        assert_eq!(dict.slots.len() as u64, 0);
        assert!(!probe_classes(
            &mut dict, &e8, &es, b"a\nb\n", &starts, &left, &mut right
        ));
        assert_eq!(right.len() as u64, 0);
        assert!(!probe_classes(
            &mut dict, &e8, &zs, &e8, &es, &left, &mut right
        ));
        assert_eq!(right.len() as u64, 0);
        left.clear();
        index_into_dict(b"a\nb\n", &starts, &mut left, &mut dict);
        assert!(!probe_classes(
            &mut dict, b"a\nb\n", &starts, b"a\nb\n", &starts, &short, &mut right
        ));
        assert_eq!(right.len() as u64, 0);
        assert!(!probe_classes_small(
            &mut dict, b"a\nb\n", &es, b"a\nb\n", &starts, &left, &mut right
        ));
        assert!(!probe_classes_small(
            &mut dict, b"a\nb\n", &starts, b"a\nb\n", &es, &left, &mut right
        ));
        assert!(!probe_classes_small(
            &mut dict, b"a\nb\n", &starts, b"a\nb\n", &starts, &short, &mut right
        ));
        let mut wide = Dictionary {
            slots: vec![0; 4],
            small: Vec::new(),
            items: vec![Class {
                line: 0,
                len: 2,
                left: 1,
                right: 0,
            }],
            active_cap: 0,
        };
        assert!(!probe_classes(
            &mut wide, b"a\nb\n", &starts, b"a\nb\n", &starts, &short, &mut right
        ));
        wide.slots[0] = (1u64 << 32) | 1;
        grow_to(&mut wide, 0);
        assert_eq!(wide.slots.len() as u64, 4);
        let mut d2 = Dictionary {
            slots: Vec::new(),
            items: Vec::new(),
            small: Vec::new(),
            active_cap: 0,
        };
        let d_big = numbered("dict_big_", 0, 500);
        let d_sm = numbered("dict_sm_", 0, 20);
        let d_pr = cat2(&d_sm, b"dict_big_42\n");
        let mut dl: Vec<u32> = Vec::new();
        let mut dr: Vec<u32> = Vec::new();
        index_into_dict(&d_big, &split_starts(&d_big), &mut dl, &mut d2);
        assert_eq!(d2.active_cap, 1024);
        assert_eq!(d2.small.len() as u64, 1024);
        dl.clear();
        let d_sm_s = split_starts(&d_sm);
        index_into_dict(&d_sm, &d_sm_s, &mut dl, &mut d2);
        assert_eq!(d2.active_cap, 64);
        assert_eq!(d2.small.len() as u64, 1024);
        assert!(probe_classes(
            &mut d2,
            &d_sm,
            &d_sm_s,
            &d_pr,
            &split_starts(&d_pr),
            &dl,
            &mut dr
        ));
        assert_eq!(dl.len() as u64, 20);
        assert_eq!(dr.len() as u64, 21);
        assert_eq!(dr[20], 0);
        for k in 0..dl.len() as u64 {
            assert_eq!(dr[k as usize], dl[k as usize]);
            assert!(dl[k as usize] != 0);
        }
        index_into_dict(b"", &es, &mut dl, &mut d2);
        assert_eq!(d2.active_cap, 0);
        Ok(())
    });
}

#[test]
fn standard_mode_compaction_prunes_noise_while_keeping_frequent_runs() {
    rt::testing::check(|| {
        // `prune_noise` promotes a substantial frequent run to `KEEP` and leaves an isolated frequent line as `FREQUENT`.
        let mut solo: Vec<u8> = vec![DROP; 30];
        solo[15] = FREQUENT;
        let solo_n = solo.len() as u64;
        let solo_s = &mut solo[..solo_n as usize];
        prune_noise(solo_s);
        assert_eq!(solo[15], FREQUENT);
        let mut run: Vec<u8> = vec![DROP; 30];
        for k in 10..15u64 {
            run[k as usize] = FREQUENT;
        }
        let run_n = run.len() as u64;
        let run_s = &mut run[..run_n as usize];
        prune_noise(run_s);
        for k in 10..15u64 {
            assert_eq!(run[k as usize], KEEP);
        }
        Ok(())
    });
}

#[test]
fn mark_changes_queue_charges_histogram_splits_against_work_budget_with_saturation() {
    rt::testing::check(|| {
        run_mark_case(None, 300, 870);
        run_mark_case(Some(AnchorMark { at: 105, want: 0 }), 10, 870);
        run_mark_case(None, 0, 0);
        Ok(())
    });
}

// --- edit_match --------------------------------------------------------------------------------
#[test]
fn edit_match_handles_endings_utf_8_keys_alignment_limits_and_kmp_fallback_edges() {
    rt::testing::check(|| {
        assert!(&expand_endings(b"a\r\nb\n\nlast", Ending::Crlf) == b"a\r\r\nb\r\n\r\nlast");
        assert!(&expand_endings(b"a\r\nb\n", Ending::Lf) == b"a\r\nb\n");
        assert!(&expand_endings(b"plain", Ending::Crlf) == b"plain");
        assert_eq!(expand_endings(b"", Ending::Lf).len() as u64, 0);
        assert!(&edit_apply(b"a\r\nb\r\n", b"zzz\n", b"q\n", true) == b"a\r\nb\r\n");
        assert!(&edit_apply(b"a\r\nb\r\n", b"a\r\nz\r\n", b"q\n", false) == b"a\r\nb\r\n");
        let buf = cat2(&rep_b(b'a', 63), b"\r\nend");
        let (ks, kk) = line_keys(&buf);
        let al = align_lines(
            b"a\r\nb\nc\r\n",
            &split_region(b"a\r\nb\nc\r\n"),
            b"a\nx\nb\nc\n",
            &split_replacement(b"a\nx\nb\nc\n"),
        );
        assert!(matches!(ending_of(&buf, Ending::Lf), Ending::Crlf));
        assert_eq!(ks.len() as u64, 3);
        assert_eq!(ks[0], 0);
        assert_eq!(ks[1], 65);
        assert_eq!(ks[2], 68);
        assert_eq!(kk[0], key_hash(&buf, 0, 63));
        assert_eq!(kk[1], key_hash(b"end", 0, 3));
        assert_eq!(al.len() as u64, 5);
        assert_eq!(al[0], 0);
        assert_eq!(al[1], -1);
        assert_eq!(al[2], 1);
        assert_eq!(al[3], 2);
        assert!(!key_same(&[0xc3], 0, 1, &[0xc3, 0x83], 0, 2));
        assert!(!key_same(&[0xc3, 0x83], 0, 2, &[0xc3], 0, 1));
        assert!(key_same(&[0xc3], 0, 1, &[0xc3], 0, 1));
        assert!(key_same(&[0xc3, 0x83], 0, 2, &[0xc3, 0x83], 0, 2));
        assert!(!key_same(&[0xe9], 0, 1, &[0xc3, 0xa9], 0, 2));
        assert!(key_same(&[0xe2, 0x80, 0x98], 0, 3, &[0x27], 0, 1));
        assert!(key_same(&[0xc2, 0xa0, 0x78], 0, 3, &[0x20, 0x78], 0, 2));
        assert!(!key_same(&[0xa0], 0, 1, &[], 0, 0));
        assert!(key_same(&[0xc2, 0xa0], 0, 2, &[], 0, 0));
        let pair: [u8; 2] = [0xc3, 0xa9];
        let mut nb4: [u8; 4] = [0u8; 4];
        let mut nb1: [u8; 1] = [0u8; 1];
        assert!(key_same(&pair, 0, 1, &pair, 0, 1));
        assert!(normalize_into(&pair, 0, 1, &mut nb4, 4) == Some(1));
        assert_eq!(nb4[0], 0xc3);
        assert!(matches!(normalize_into(&pair, 0, 1, &mut nb1, 1), Some(1)));
        assert_eq!(key_hash(&pair, 0, 1), key_hash(&[0xc3], 0, 1));
        let before_buf = cat2(&rep("a\n", 1999), b"a");
        let after_buf = cat2(&rep("a\n", 1998), b"a");
        let br = split_region(&before_buf);
        let ar = split_region(&after_buf);
        assert_eq!(br.starts.len() as u64, 2000);
        assert_eq!(ar.starts.len() as u64, 1999);
        let aligned_ids = align_lines(&before_buf, &br, &after_buf, &ar);
        assert_eq!(aligned_ids.len() as u64, 1999);
        assert_eq!(aligned_ids[0], -1);
        assert_eq!(aligned_ids[1998], -1);
        assert_eq!(find_normalized(b"", b"a").len() as u64, 0);
        assert_eq!(find_normalized(b"a", b"").len() as u64, 0);
        assert_eq!(find_normalized(b"a", b"ab").len() as u64, 0);
        let qv = cat2(&rep("\u{2018}", 200), b"b");
        let qn = cat2(&rep_b(0x27, 100), b"b");
        check_norm_one("quote", &qv, &qn, 300, 601);
        let qem = edit_matches(&qv, &qn);
        assert!(qem.tier == MatchTier::Unicode);
        assert_eq!(qem.spans.len() as u64, 1);
        assert_eq!(qem.spans[0].start, 300);
        assert_eq!(qem.spans[0].end, 601);
        assert_eq!(
            find_normalized(&qv, &cat2(&rep("\u{2018}", 50), b"b")).len() as u64,
            0
        );
        let sn = cat2(&rep_b(b'a', 100), b"b");
        let sv = cat3(&sn, &rep_b(b'a', 250), b"b");
        let sgot = find_normalized(&sv, &sn);
        assert!(spans_eq(&sgot, &ref_find_normalized(&sv, &sn)));
        assert_eq!(sgot.len() as u64, 2);
        assert_eq!(sgot[0].start, 0);
        assert_eq!(sgot[0].end, 101);
        assert_eq!(sgot[1].start, 251);
        assert_eq!(sgot[1].end, 352);
        check_norm_one(
            "mixed",
            &cat2(&rep("\u{2018}a\u{2014}\u{00a0}", 80), b"z"),
            &cat2(&rep("'a- ", 30), b"z"),
            450,
            721,
        );
        check_norm_one(
            "2/4-byte",
            &cat2(&rep("\u{00e9}", 120), "\u{1f600}".as_bytes()),
            &cat2(&rep("\u{00e9}", 50), "\u{1f600}".as_bytes()),
            140,
            244,
        );
        check_norm_one(
            "0xe2 lead",
            &cat3(
                &rep("\u{2192}", 120),
                "\u{2018}".as_bytes(),
                &cat2(&rep("\u{2192}", 50), b"b"),
            ),
            &cat2(&rep("\u{2192}", 50), b"b"),
            363,
            514,
        );
        check_norm_one(
            "bad tail",
            &cat3(
                &rep_b(b'a', 100),
                &[0xe2, 0xff],
                &cat2(&rep_b(b'a', 200), b"b"),
            ),
            &cat2(&rep_b(b'a', 80), b"b"),
            222,
            303,
        );
        let lead_n = cat2(&rep_b(b'a', 100), &[0xc3]);
        let lead_v = cat2(&rep_b(b'a', 300), &[0xc3, 0xa9]);
        assert_eq!(find_normalized(&lead_v, &lead_n).len() as u64, 0);
        assert_eq!(ref_find_normalized(&lead_v, &lead_n).len() as u64, 0);
        check_norm_one(
            "lone 0xc3",
            &cat2(&rep_b(b'a', 300), &[0xc3, b' ']),
            &lead_n,
            200,
            301,
        );
        check_norm_one(
            "cont nbsp",
            &cat3(&rep_b(0xa0, 200), &[0xc2], &cat2(&rep_b(0xa0, 50), b"x")),
            &cat2(&rep_b(0xa0, 50), b"x"),
            201,
            252,
        );
        let mut k1: Vec<MatchSpan> = Vec::new();
        find_normalized_kmp(
            "\u{2018}a\u{2018}a\u{2018}a\u{2018}b".as_bytes(),
            0,
            b"'a'a'b",
            &mut k1,
        );
        let mut k2: Vec<MatchSpan> = Vec::new();
        find_normalized_kmp(
            "\u{2018}a\u{2018}a\u{2018}a\u{2018}a".as_bytes(),
            0,
            b"'a'a",
            &mut k2,
        );
        assert_eq!(k1.len() as u64, 1);
        assert_eq!(k1[0].start, 4);
        assert_eq!(k1[0].end, 16);
        assert_eq!(k2.len() as u64, 2);
        assert_eq!(k2[0].start, 0);
        assert_eq!(k2[0].end, 8);
        assert_eq!(k2[1].start, 8);
        assert_eq!(k2[1].end, 16);
        // 8+ byte ASCII mismatch must terminate and return None in norm_match_end_work.
        assert!(matches!(
            norm_match_end(b"abcdefghij", 0, b"abcdefgXij"),
            None
        ));
        assert!(norm_match_end(b"abcdefghij", 0, b"abcdefghij") == Some(10));
        Ok(())
    });
}

#[test]
fn find_normalized_matches_naive_search_on_random_typographic_and_malformed_utf_8() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        for _ in 0..100u64 {
            let mut view = Bytes::with_capacity(128);
            let mut needle = Bytes::with_capacity(64);
            let ntok = NORM_VALID_TOK.len() as u64 + NORM_BAD_TOK.len() as u64;
            if t.pick(4) == 0 {
                let vt = t.pick(ntok);
                let nt = t.pick(ntok);
                for _ in 0..t.uint_span(16, 40) {
                    push_norm_tok(&mut view, vt);
                }
                push_norm_tok(&mut view, t.pick(ntok));
                for _ in 0..t.uint_span(4, 20) {
                    push_norm_tok(&mut needle, nt);
                }
                push_norm_tok(&mut needle, t.pick(ntok));
            } else {
                for _ in 0..t.uint_span(0, 36) {
                    push_norm_tok(&mut view, t.pick(ntok));
                }
                for _ in 0..t.uint_span(0, 12) {
                    push_norm_tok(&mut needle, t.pick(ntok));
                }
            }
            assert!(spans_eq(
                &find_normalized(&view, &needle),
                &ref_find_normalized(&view, &needle)
            ));
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn find_normalized_and_find_line_occurrences_stay_linear_and_preserve_empty_last_line_adjacency() {
    rt::testing::check(|| {
        let rep_n = cat2(&rep_b(b'a', 100000), b"b");
        let miss = edit_matches_linear(&cat2(&rep_b(b'a', 200000), "\u{2019}".as_bytes()), &rep_n);
        let hits =
            find_normalized_linear(&cat2(&rep_b(b'a', 200000), "b\u{2019}".as_bytes()), &rep_n);
        let lh = find_lines_linear(&rep("a\n", 10000), &rep("a \n", 5000));
        let no_nl = find_line_occurrences(b"a\na\na\na\na\na\na\na\na\na", b"a \na \na \na \na \n");
        let adj_t = find_line_occurrences(b"\n\n\n\n\n\n\n\n\n", b"\n\n\n\n\n");
        assert!(miss.tier == MatchTier::None);
        assert_eq!(miss.spans.len() as u64, 0);
        assert_eq!(hits.len() as u64, 1);
        assert_eq!(hits[0].start, 100000);
        assert_eq!(hits[0].end, 200001);
        assert_eq!(lh.len() as u64, 2);
        assert_eq!(lh[0].start, 0);
        assert_eq!(lh[0].end, 10000);
        assert_eq!(lh[1].start, 10000);
        assert_eq!(lh[1].end, 20000);
        assert_eq!(
            find_line_occurrences(b"hello\nworld\n", b"missing_line\n").len() as u64,
            0
        );
        assert_eq!(no_nl.len() as u64, 1);
        assert_eq!(no_nl[0].start, 0);
        assert_eq!(no_nl[0].end, 10);
        assert_eq!(adj_t.len() as u64, 1);
        assert_eq!(adj_t[0].start, 0);
        assert_eq!(adj_t[0].end, 5);
        for (view, search, s0, e0, s1, e1) in [
            (
                Str::lit("\n\n\n\n\n\n\n\n\n"),
                Str::lit("\n\n\n\n "),
                0u64,
                4u64,
                4u64,
                8u64,
            ),
            (
                Str::lit("\r\n\r\n\r\n\r\n\r\n\r\n\r\n\r\n\r\n"),
                Str::lit("\n\n\n\n "),
                0u64,
                8u64,
                8u64,
                16u64,
            ),
            (
                Str::lit("a\na\na\na\na\na\na\na\na\na\n"),
                Str::lit("a\na\na\na\na "),
                0u64,
                9u64,
                10u64,
                19u64,
            ),
        ]
        .iter()
        {
            let g = find_line_occurrences(view.as_bytes(), search.as_bytes());
            assert_eq!(g.len() as u64, 2);
            assert_eq!(g[0].start, *s0);
            assert_eq!(g[0].end, *e0);
            assert_eq!(g[1].start, *s1);
            assert_eq!(g[1].end, *e1);
        }
        Ok(())
    });
}

// --- std unsigned isqrt (retained until `std/` adds its own `isqrt` tests) ---------------------
#[test]
fn std_unsigned_isqrt_returns_floor_sqrt_n_without_overflow_up_to_max() {
    rt::testing::check(|| {
        for n in 0..256u64 {
            let r = rt::u8_::isqrt((n as u8)) as u64;
            assert!(r * r <= n);
            assert!((r + 1) * (r + 1) > n);
            assert_eq!(rt::u64_::isqrt(n), r);
        }
        for n in 0..65536u64 {
            let r = rt::u16_::isqrt((n as u16)) as u64;
            assert!(r * r <= n);
            assert!((r + 1) * (r + 1) > n);
        }
        assert_eq!(rt::u32_::isqrt(0u32), 0);
        assert_eq!(rt::u32_::isqrt(0xFFFF_FFFFu32), 65535);
        assert_eq!(rt::u32_::isqrt((65535 * 65535)), 65535);
        assert_eq!(rt::u32_::isqrt((65535 * 65535 - 1)), 65534);
        for &(n, want) in ISQRT_SAMPLES.iter() {
            assert_eq!(rt::u64_::isqrt(n), want);
        }
        assert_eq!(rt::u64_::isqrt(u64::MAX), 4_294_967_295);
        Ok(())
    });
}
