//! `pkg/diff/ffi.blood`.
use crate::*;

/// ABI version, exposed so a loader can refuse a module it does not understand.
pub const BDIFF_ABI_VERSION: u32 = 1;

/// `blood_diff_unified` flags: the `Index:` line, the 67 `=` underline, and the `---`/`+++` pair
/// (`fileDiff` asks for all three; `structuredPatch` alone asks for none).
pub const BDIFF_INDEX: u32 = JSF_INDEX;

pub const BDIFF_UNDERLINE: u32 = JSF_UNDERLINE;

pub const BDIFF_FILE_HEADERS: u32 = JSF_FILE_HEADERS;

pub const BDIFF_HEADERS_ALL: u32 = JSF_ALL;

/// `blood_edit_find` answers: which of `edit.ts`'s passes matched, and the buffer layout.
pub const BDIFF_TIER_EXACT: u32 = 0;

pub const BDIFF_TIER_UNICODE: u32 = 1;

pub const BDIFF_TIER_TRAILING: u32 = 2;

pub const BDIFF_TIER_NONE: u32 = 3;

pub const BDIFF_MATCH_HEADER: u64 = 8;

pub const BDIFF_MATCH_RECORD: u64 = 16;

pub const BDIFF_RUN_HEADER: u64 = 16;

pub const BDIFF_RUN_RECORD: u64 = 40;

/// `blood_edit_replace` flags: replace every match (`edit.ts`'s `replaceAll`), not the first.
pub const BDIFF_REPLACE_ALL: u32 = 1;

pub const BDIFF_ERR_NONE: i64 = 0;

pub const BDIFF_ERR_OVERFLOW: i64 = -1;

/// `n` bytes as a C `int64_t`, or `-1` past `INT64_MAX` (a length no machine can hold).
pub(crate) fn as_len(n: u64) -> i64 {
    if n > i64::MAX as u64 {
        BDIFF_ERR_OVERFLOW
    } else {
        n as i64
    }
}

/// Copies `src[0..min(src.len, cap)]` into the caller's `out` and returns `src.len`.
pub(crate) fn finish(src: &[u8], out: &mut [u8]) -> i64 {
    let ret = as_len(src.len() as u64);
    if ret < 0 {
        return ret;
    }
    let _ = copy_into(out, src);
    ret
}

pub(crate) fn abi_jsdiff_starts(
    old: &[u8],
    sa: Vec<u64>,
    new: &[u8],
    sb: Vec<u64>,
) -> (JsDiff, Vec<u64>, Vec<u64>) {
    let mut runs: Vec<Edit> = Vec::new();
    let n = sa.len() as u64 - 1;
    let m = sb.len() as u64 - 1;
    let mut trace: Vec<u32> = Vec::new();
    if n > 0 && m > 0 || n + m <= JS_MAX_D {
        let mut row: Vec<u32> = Vec::new();
        if sparse_script(old, &sa, new, &sb, &mut trace, &mut row, &mut runs) {
            let st = stats(&runs);
            let d = st.added + st.deleted;
            let mn = n.min(m);
            if mn <= JS_WORK_BUDGET && d * (d + 3) + (2 * d + 1) * mn <= JS_WORK_BUDGET {
                return (JsDiff { runs, exact: true }, sa, sb);
            }
            runs.clear();
        }
    }
    let mut work = JsScratch {
        vf: Vec::new(),
        row: Vec::new(),
        ta: Vec::new(),
        tb: Vec::new(),
        trace: Vec::new(),
        rev: Vec::new(),
    };
    if js_exact(old, &sa, new, &sb, &mut work, &mut runs) {
        return (JsDiff { runs, exact: true }, sa, sb);
    }
    let la = hashed(old, sa);
    let lb = hashed(new, sb);
    let fb = diff_prepared(old, &la, new, &lb);
    (
        JsDiff {
            runs: fb,
            exact: false,
        },
        la.starts,
        lb.starts,
    )
}

pub fn abi_version() -> u32 {
    BDIFF_ABI_VERSION
}

pub(crate) fn emit_single_runs(pl: u64, na: u64, nb: u64, sl: u64, out: &mut Vec<Edit>) {
    out.clear();
    if pl > 0 {
        emit(out, EditOp::Equal, 0, pl, 0, pl);
    }
    if na > 0 {
        emit(out, EditOp::Delete, pl, na, pl, 0);
    }
    if nb > 0 {
        emit(out, EditOp::Insert, pl + na, 0, pl, nb);
    }
    if sl > 0 {
        emit(out, EditOp::Equal, pl + na, sl, pl + nb, sl);
    }
}

/// Exact forward-Myers fast path for a non-colliding single pure insert/delete or 1-for-1 replace.
pub(crate) fn try_single_raw_edit(
    old: &[u8],
    new: &[u8],
    pref: u64,
    pl: u64,
    suf: u64,
    sl: u64,
    na_m: u64,
    check_js_budget: bool,
    out: &mut Vec<Edit>,
) -> bool {
    let ma = &old[pref as usize..(old.len() as u64 - suf) as usize];
    let mb = &new[pref as usize..(new.len() as u64 - suf) as usize];
    if !ma.is_empty()
        && !mb.is_empty()
        && (na_m != 1 || rt::bytes::find_byte(mb, 0, mb.len() as u64, b'\n') + 1 < mb.len() as u64)
    {
        return false;
    }
    let nb_m = line_count(mb);
    if (na_m == 0 && nb_m == 0) || (na_m > 0 && nb_m > 0 && (na_m != 1 || nb_m != 1)) {
        return false;
    }
    let nf = pl + na_m + sl;
    let mf = pl + nb_m + sl;
    let d = na_m + nb_m;
    if nf >= SLOT_LIMIT || mf >= SLOT_LIMIT || d > trace_limit(nf + mf) {
        return false;
    }
    if check_js_budget {
        let mn = nf.min(mf);
        if ((nf == 0 || mf == 0) && nf + mf > JS_MAX_D)
            || mn > JS_WORK_BUDGET
            || d * (d + 3) + (2 * d + 1) * mn > JS_WORK_BUDGET
        {
            return false;
        }
    }
    if suf > 0 && d > 1 {
        let so = old.len() as u64 - suf;
        let snl = rt::bytes::find_byte(old, so, old.len() as u64, b'\n');
        let s0 = &old[so as usize..(if snl < old.len() as u64 {
            snl + 1
        } else {
            old.len() as u64
        }) as usize];
        if (na_m > 0 && nb_m > 0 && (bytes_eq_inline(ma, s0) || bytes_eq_inline(mb, s0)))
            || (na_m == 0
                && nb_m > 1
                && rt::bytes::find(mb, 0, mb.len() as u64, s0) < mb.len() as u64)
            || (nb_m == 0
                && na_m > 1
                && rt::bytes::find(ma, 0, ma.len() as u64, s0) < ma.len() as u64)
        {
            return false;
        }
    }
    emit_single_runs(pl, na_m, nb_m, sl, out);
    true
}

/// Returns `(kind, pref, pl, suf, na_m)` where `kind` is 0=miss, 1=equal, 2=single edit.
pub(crate) fn abi_try_trim(
    old: &[u8],
    new: &[u8],
    out: &mut Vec<Edit>,
) -> (u8, u64, u64, u64, u64) {
    if (old.len() as u64) < TRIM_MIN_BYTES || (new.len() as u64) < TRIM_MIN_BYTES {
        return if old.len() == new.len() && rt::bytes::eq(old, new) {
            (1, 0, line_count(old), 0, 0)
        } else {
            (0, 0, 0, 0, 0)
        };
    }
    let (raw_p, pl) = common_prefix_with_lines(old, new);
    if raw_p == old.len() as u64 && raw_p == new.len() as u64 {
        return (
            1,
            0,
            if old[old.len() - 1] == b'\n' {
                pl
            } else {
                pl + 1
            },
            0,
            0,
        );
    }
    let pref = snap_prefix_line(old, raw_p);
    let (suf, suf_nl) = common_suffix_lines_counted(old, new, pref);
    if pref + suf >= TRIM_MIN_BYTES {
        let sl = if suf == 0 {
            0
        } else if old[old.len() - 1] == b'\n' {
            suf_nl
        } else {
            suf_nl + 1
        };
        let na_m = line_count(&old[pref as usize..(old.len() as u64 - suf) as usize]);
        if try_single_raw_edit(old, new, pref, pl, suf, sl, na_m, true, out) {
            return (2, pref, pl, suf, na_m);
        }
    }
    (0, 0, 0, 0, 0)
}

pub(crate) fn abi_build_patch(
    file_a: &[u8],
    file_b: &[u8],
    old: &[u8],
    new: &[u8],
    hdr_a: &[u8],
    hdr_b: &[u8],
    context: u32,
    flags: u32,
) -> JsPatch {
    let mut cur = Bytes::new();
    let hdr = 128
        + file_a.len() as u64 * 2
        + file_b.len() as u64
        + hdr_a.len() as u64
        + hdr_b.len() as u64;
    let mut runs: Vec<Edit> = Vec::new();
    let (kind, pref, pl, suf, na_m) = abi_try_trim(old, new, &mut runs);
    if kind == 1 {
        let mut patch = Bytes::with_capacity(hdr as usize);
        let z: [u64; 1] = [0];
        let c = jsdiff_patch_into_at(
            old, &z, new, &z, &runs, flags, file_a, file_b, hdr_a, hdr_b, 0, 0, &mut patch,
            &mut cur,
        );
        return JsPatch {
            patch,
            additions: c.additions,
            deletions: c.deletions,
            hunks: c.hunks,
        };
    }
    if kind == 2 {
        let ctx = context as u64;
        let ws = rewind_lines(old, pref, ctx);
        let ae = advance_lines(old, old.len() as u64 - suf, ctx);
        let be = advance_lines(new, new.len() as u64 - suf, ctx);
        let lead = line_count(&old[ws as usize..pref as usize]);
        let trail = line_count(&old[(old.len() as u64 - suf) as usize..ae as usize]);
        emit_single_runs(
            lead,
            na_m,
            line_count(&new[pref as usize..(new.len() as u64 - suf) as usize]),
            trail,
            &mut runs,
        );
        let wa = &old[ws as usize..ae as usize];
        let wb = &new[ws as usize..be as usize];
        let sa = split_starts(wa);
        let sb = split_starts(wb);
        let mut patch =
            Bytes::with_capacity((hdr + 128 + wa.len() as u64 + wb.len() as u64) as usize);
        let c = jsdiff_patch_into_at(
            wa,
            &sa,
            wb,
            &sb,
            &runs,
            flags,
            file_a,
            file_b,
            hdr_a,
            hdr_b,
            ctx,
            pl - lead,
            &mut patch,
            &mut cur,
        );
        return JsPatch {
            patch,
            additions: c.additions,
            deletions: c.deletions,
            hunks: c.hunks,
        };
    }
    let (js, sa, sb) = abi_jsdiff_starts(old, split_starts(old), new, split_starts(new));
    let mut patch = Bytes::with_capacity((hdr + 128 + js.runs.len() as u64 * 64) as usize);
    let c = jsdiff_patch_into_at(
        old,
        &sa,
        new,
        &sb,
        &js.runs,
        flags,
        file_a,
        file_b,
        hdr_a,
        hdr_b,
        context as u64,
        0,
        &mut patch,
        &mut cur,
    );
    JsPatch {
        patch,
        additions: c.additions,
        deletions: c.deletions,
        hunks: c.hunks,
    }
}

/// The unified patch `jsdiff 8.0.4` writes for `old` -> `new`: byte for byte when the search stays
/// inside its exact budget, and a bounded, round-trip-exact replacement when a pathological
/// rewrite would have made Myers quadratic. `flags` selects the header block, `context` the
/// unchanged lines each hunk keeps (jsdiff's default is 4).
pub fn abi_unified(
    file_a: &[u8],
    file_b: &[u8],
    old: &[u8],
    new: &[u8],
    hdr_a: &[u8],
    hdr_b: &[u8],
    context: u32,
    flags: u32,
    out: &mut [u8],
) -> i64 {
    let form = abi_build_patch(file_a, file_b, old, new, hdr_a, hdr_b, context, flags);
    finish(&form.patch, out)
}

/// The fused `fileDiff` call: a 16-byte header (`additions`, `deletions`, `hunks`, `patch length`)
/// and the patch, in one crossing. A short buffer gets the first `cap` bytes of that answer.
pub fn abi_patch(
    file_a: &[u8],
    file_b: &[u8],
    old: &[u8],
    new: &[u8],
    hdr_a: &[u8],
    hdr_b: &[u8],
    context: u32,
    flags: u32,
    out: &mut [u8],
) -> i64 {
    let form = abi_build_patch(file_a, file_b, old, new, hdr_a, hdr_b, context, flags);
    let patch = &form.patch[..];
    let ret = packed_total(BDIFF_RUN_HEADER, patch.len() as u64, 1);
    if ret < 0 {
        return ret;
    }
    if !fields_fit(
        form.additions,
        form.deletions,
        form.hunks,
        patch.len() as u64,
    ) {
        return BDIFF_ERR_OVERFLOW;
    }
    let total = ret as u64;
    let limit = if (out.len() as u64) < total {
        out.len() as u64
    } else {
        total
    };
    put_u32_cap(out, 0, form.additions as u32, limit);
    put_u32_cap(out, 4, form.deletions as u32, limit);
    put_u32_cap(out, 8, form.hunks as u32, limit);
    put_u32_cap(out, 12, patch.len() as u64 as u32, limit);
    if limit > BDIFF_RUN_HEADER {
        let _ = copy_into(&mut out[BDIFF_RUN_HEADER as usize..limit as usize], patch);
    }
    ret
}

/// The structured line script: a 16-byte header (`runs`, exact flag, additions, deletions) and one
/// 40-byte record per maximal run (`op`, `a_start`, `a_len`, `b_start`, `b_len`), all little-endian.
/// `op` is `0` keep, `1` delete, `2` insert. A short buffer gets the first `cap` bytes.
pub fn abi_lines(old: &[u8], new: &[u8], out: &mut [u8]) -> i64 {
    let mut runs: Vec<Edit> = Vec::new();
    let (kind, _, pl, _, _) = abi_try_trim(old, new, &mut runs);
    if kind == 1 {
        if pl > 0 {
            emit(&mut runs, EditOp::Equal, 0, pl, 0, pl);
        }
        return pack_runs(&runs, pl <= JS_MAX_LINES, out);
    }
    if kind == 2 {
        return pack_runs(&runs, true, out);
    }
    let (js, _, _) = abi_jsdiff_starts(old, split_starts(old), new, split_starts(new));
    pack_runs(&js.runs, js.exact, out)
}

pub(crate) fn pack_runs(runs: &[Edit], exact: bool, out: &mut [u8]) -> i64 {
    let ret = packed_total(BDIFF_RUN_HEADER, runs.len() as u64, BDIFF_RUN_RECORD);
    if ret < 0 {
        return ret;
    }
    let stats = stats(runs);
    if !fields_fit(stats.added, stats.deleted, runs.len() as u64, 0) {
        return BDIFF_ERR_OVERFLOW;
    }
    let total = ret as u64;
    let limit = if (out.len() as u64) < total {
        out.len() as u64
    } else {
        total
    };
    put_u32_cap(out, 0, runs.len() as u64 as u32, limit);
    put_u32_cap(out, 4, if exact { 1 } else { 0 }, limit);
    put_u32_cap(out, 8, stats.added as u32, limit);
    put_u32_cap(out, 12, stats.deleted as u32, limit);
    for i in 0..runs.len() as u64 {
        let e = runs[i as usize];
        let at = BDIFF_RUN_HEADER + i * BDIFF_RUN_RECORD;
        put_u32_cap(
            out,
            at,
            match e.op {
                EditOp::Equal => 0,
                EditOp::Delete => 1,
                EditOp::Insert => 2,
            },
            limit,
        );
        put_u32_cap(out, at + 4, 0, limit);
        put_u64_cap(out, at + 8, e.a_start, limit);
        put_u64_cap(out, at + 16, e.a_len, limit);
        put_u64_cap(out, at + 24, e.b_start, limit);
        put_u64_cap(out, at + 32, e.b_len, limit);
    }
    ret
}

/// Every place `edit.ts`'s `matchView` would replace `search` in `source`: the 8-byte header
/// (`count`, `tier`) and one 16-byte record per span (`start`, `end`) in source bytes. Tier `0`
/// is the exact LF view, `1` the typographic quote/dash/space normalization, `2` the
/// whitespace-trimmed line block, and `3` no match. A short buffer gets the first `cap` bytes,
/// so a `(NULL, 0)` sizing probe returns the length without touching memory.
///
/// This is the *ordinary* edit's view. The one edit whose spans depend on both strings is the
/// endings-only pair (`oldString` and `newString` that differ only in `\r`), which `edit.ts`
/// answers by searching the raw bytes for `oldString` with nothing normalized; `blood_edit_replace`
/// holds that pair and applies it, so ask it when the two strings differ only in `\r`.
pub fn abi_edit_find(source: &[u8], search: &[u8], out: &mut [u8]) -> i64 {
    let found = edit_matches(source, search);
    let ret = packed_total(
        BDIFF_MATCH_HEADER,
        found.spans.len() as u64,
        BDIFF_MATCH_RECORD,
    );
    if ret < 0 {
        return ret;
    }
    if !fields_fit(found.spans.len() as u64, 0, 0, 0) {
        return BDIFF_ERR_OVERFLOW;
    }
    let total = ret as u64;
    let limit = if (out.len() as u64) < total {
        out.len() as u64
    } else {
        total
    };
    put_u32_cap(out, 0, found.spans.len() as u64 as u32, limit);
    put_u32_cap(
        out,
        4,
        match found.tier {
            MatchTier::Exact => BDIFF_TIER_EXACT,
            MatchTier::Unicode => BDIFF_TIER_UNICODE,
            MatchTier::Trailing => BDIFF_TIER_TRAILING,
            MatchTier::None => BDIFF_TIER_NONE,
        },
        limit,
    );
    for i in 0..found.spans.len() as u64 {
        let sp = found.spans[i as usize];
        let at = BDIFF_MATCH_HEADER + i * BDIFF_MATCH_RECORD;
        put_u64_cap(out, at, sp.start, limit);
        put_u64_cap(out, at + 8, sp.end, limit);
    }
    ret
}

/// `header + count * record` bytes as a C `int64_t`, or `-1` when the total cannot be stated: a
/// caller that gets `-1` never sees a wrapped or truncated length.
pub(crate) fn packed_total(header: u64, count: u64, record: u64) -> i64 {
    if count > (u64::MAX - header) / record {
        return BDIFF_ERR_OVERFLOW;
    }
    as_len(header + count * record)
}

/// Whether every 32-bit header field can state its value exactly: one field that would not fit
/// answers `-1` instead of silently dropping its high bits.
pub(crate) fn fields_fit(a1: u64, a2: u64, a3: u64, a4: u64) -> bool {
    let max = u32::MAX as u64;
    a1 <= max && a2 <= max && a3 <= max && a4 <= max
}

/// A little-endian `u32` at `at`, writing only the bytes that fit under `limit`: a truncated
/// buffer gets a truncated field, never a store past its end.
#[inline]
pub(crate) fn put_u32_cap(out: &mut [u8], at: u64, v: u32, limit: u64) {
    let cap = if limit < out.len() as u64 {
        limit
    } else {
        out.len() as u64
    };
    if at <= cap && cap - at >= 4 {
        store_u32_le(out, at, v);
        return;
    }
    let mut k = at;
    while k < limit && k < at + 4 {
        out[k as usize] = ((v >> ((k - at) * 8) as u32) & 0xff) as u8;
        k += 1;
    }
}

/// A little-endian `u64` at `at`, capped the same way.
#[inline]
pub(crate) fn put_u64_cap(out: &mut [u8], at: u64, v: u64, limit: u64) {
    let cap = if limit < out.len() as u64 {
        limit
    } else {
        out.len() as u64
    };
    if at <= cap && cap - at >= 8 {
        store_u64_le(out, at, v);
        return;
    }
    let mut k = at;
    while k < limit && k < at + 8 {
        out[k as usize] = ((v >> ((k - at) * 8)) & 0xff) as u8;
        k += 1;
    }
}

/// `source` with every match of `search` replaced by `replacement`, exactly as `edit.ts` builds
/// it: the same matched spans, the same line-ending preservation inside the replaced regions.
pub fn abi_edit_replace(
    source: &[u8],
    search: &[u8],
    replacement: &[u8],
    flags: u32,
    out: &mut [u8],
) -> i64 {
    let text = edit_apply(
        source,
        search,
        replacement,
        (flags & BDIFF_REPLACE_ALL) != 0,
    );
    finish(&text, out)
}

/// Flags for the reusable API, separate from the one-shot header flags.
pub const BDIFF_MINIMAL: u32 = 1;

pub const BDIFF_ERR_INVALID: i64 = -2;

/// The registry owns the base and all search and rendering buffers. It
/// never holds a revision, label or output pointer across a call.
#[derive(Clone, Debug)]
pub(crate) struct AbiDiffer {
    pub(crate) differ: Differ,
    pub(crate) js: JsScratch,
    pub(crate) fallback: Vec<JsFallback>,
    pub(crate) patch: Bytes,
    pub(crate) hunk: Bytes,
}

/// Standard preserves jsdiff's exact flag and tie-breaks. Minimal uses
/// the reusable editor search without its heuristic cutoffs.
pub(crate) fn abi_update(state: &mut AbiDiffer, revision: &[u8], flags: u32) -> bool {
    if flags == BDIFF_MINIMAL {
        state.differ.update(revision, Algorithm::Minimal);
        return true;
    }
    state.differ.scratch.edits.clear();
    let base_v = &state.differ.base[..];
    let n = state.differ.left.len() as u64 - 1;
    if base_v.len() == revision.len() && rt::bytes::eq(base_v, revision) {
        if n > 0 {
            emit(&mut state.differ.scratch.edits, EditOp::Equal, 0, n, 0, n);
        }
        state.differ.right_dirty = true;
        return n <= JS_MAX_LINES;
    }
    index_into(revision, &mut state.differ.right);
    state.differ.right_dirty = false;
    // The sparse wave uses jsdiff's deletion tie-break. A successful
    // bounded trace is exact, including on a one-sided edit within MAX_D.
    let m = state.differ.right.len() as u64 - 1;
    if (n > 0 && m > 0 || n + m <= JS_MAX_D)
        && sparse_within(
            &state.differ.base,
            &state.differ.left,
            revision,
            &state.differ.right,
            &mut state.differ.scratch.trace,
            &mut state.differ.scratch.edits,
            JS_WORK_BUDGET,
        )
    {
        return true;
    }
    if js_exact(
        &state.differ.base,
        &state.differ.left,
        revision,
        &state.differ.right,
        &mut state.js,
        &mut state.differ.scratch.edits,
    ) {
        return true;
    }
    js_bounded_runs(&mut state.differ, &mut state.fallback, revision);
    false
}
