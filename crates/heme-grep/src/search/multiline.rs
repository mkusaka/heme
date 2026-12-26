//! Whole-buffer multiline matching (`-U`/`--multiline`, `--multiline-dotall`), kept isolated from
//! the line-by-line SIMD/streaming fast paths so default speed and RSS stay untouched.
use crate::*;

/// One raw multiline match span plus its enclosing line end (`block_end`) and whether an empty
/// match sits right after a `\n`-ending span (`opens_next`), so the next line stays matched when
/// the `-m` budget allows without counting a separate submatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MSpan {
    pub start: usize,
    pub end: usize,
    pub block_end: usize,
    pub opens_next: bool,
}

/// One contiguous range of physical lines covered by one or more multiline matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiBlock {
    pub start: usize,
    pub full_end: usize,
    pub first_line: usize,
    pub line_count: usize,
    pub subs: Vec<Submatch>,
}

/// Raw multiline match collection over `data`, tracking coalesced blocks and `-c` step counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiScan {
    pub blocks: Vec<MultiBlock>,
    pub c_steps: usize,
    pub total_lines: usize,
    pub total_matches: usize,
    pub budget_hit: bool,
}

/// Zero-allocation summary state for `-U` count, list, files-without-match, and quiet modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MultiSummary {
    pub blocks: usize,
    pub hits: usize,
    pub total_lines: usize,
    pub total_matches: usize,
    pub last_full_end: usize,
    pub budget_hit: bool,
}

#[inline]
pub fn multi_summary_push(
    sum: &mut MultiSummary,
    data: &[u8],
    sp_lo: usize,
    sp_hi: usize,
    le: usize,
    limit: Option<usize>,
    need_lines: bool,
) -> bool {
    let eof_empty = sp_lo == sp_hi && sp_lo == data.len();
    // The last budgeted block still reports every span wholly inside its lines.
    let extends = sum.blocks > 0 && sp_lo < sum.last_full_end;
    if reached_limit(sum.hits, limit) && !(extends && sp_hi <= sum.last_full_end) {
        sum.budget_hit = true;
        return true;
    }
    let ls: usize = if extends { 0 } else { line_begin(data, sp_lo) };
    if extends || (sum.blocks > 0 && ls < sum.last_full_end) {
        if le > sum.last_full_end {
            if need_lines {
                sum.total_lines += count_lines(&data[sum.last_full_end..le]);
            }
            sum.last_full_end = le;
        }
        if !eof_empty || sum.total_matches == 0 {
            sum.total_matches += 1;
            sum.hits += 1;
        }
        false
    } else {
        if need_lines {
            sum.total_lines += count_lines(&data[ls..le]);
        }
        sum.blocks += 1;
        sum.last_full_end = le;
        if !eof_empty || sum.total_matches == 0 {
            sum.total_matches += 1;
            sum.hits += 1;
        }
        false
    }
}

#[inline]
pub fn is_plain_multiline_human(opts: &Options, fmt: Format, shape: Shape) -> bool {
    !opts.invert
        && !opts.json
        && !opts.vimgrep
        && !opts.stats
        && !opts.passthru
        && !fmt.crlf
        && !fmt.trim
        && !fmt.color
        && !opts.only_matching
        && !use_heading(opts)
        && !fmt.show_path
        && !fmt.show_line
        && !opts.null_sep
        && !opts.column
        && !opts.byte_offset
        && opts.replace.is_none()
        && fmt.max_columns.is_none()
        && matches!(shape, Shape::Plain)
        && matches!(opts.mode, Mode::Lines)
}

#[inline]
pub fn flush_plain_multi_block(sink: &mut Vec<u8>, data: &[u8], lo: usize, hi: usize) {
    if hi > lo {
        sink.extend_from_slice(&data[lo..hi]);
        if data[hi - 1] != NL {
            sink.push(NL);
        }
    } else {
        sink.push(NL);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PlainMultiState {
    pub blocks: usize,
    pub hits: usize,
    pub matches: usize,
    pub blk_lo: usize,
    pub blk_hi: usize,
    pub last_full_end: usize,
    pub has_open: bool,
    pub budget_hit: bool,
}

#[inline]
pub fn plain_multi_step(
    st: &mut PlainMultiState,
    sink: &mut Vec<u8>,
    data: &[u8],
    sp_lo: usize,
    le: usize,
    limit: Option<usize>,
) -> bool {
    if reached_limit(st.hits, limit) {
        if st.has_open {
            flush_plain_multi_block(sink, data, st.blk_lo, st.blk_hi);
            st.last_full_end = st.blk_hi;
            st.has_open = false;
        }
        st.budget_hit = true;
        return true;
    }
    let extends = st.has_open && sp_lo < st.blk_hi;
    let ls: usize = if extends { 0 } else { line_begin(data, sp_lo) };
    if extends || (st.has_open && ls < st.blk_hi) {
        if le > st.blk_hi {
            st.blk_hi = le;
        }
        st.matches += 1;
        st.hits += 1;
        false
    } else {
        if st.has_open {
            flush_plain_multi_block(sink, data, st.blk_lo, st.blk_hi);
            st.last_full_end = st.blk_hi;
            st.has_open = false;
        }
        st.has_open = true;
        st.blk_lo = ls;
        st.blk_hi = le;
        st.blocks += 1;
        st.matches += 1;
        st.hits += 1;
        false
    }
}

/// Keeps the line that follows a `\n`-ending match when an empty match sits right after it (the
/// empty match the PCRE/regex loops suppress), respecting the `-m` match budget.
#[inline]
pub fn open_plain_multi_line(
    st: &mut PlainMultiState,
    data: &[u8],
    at: usize,
    limit: Option<usize>,
) -> bool {
    if !st.has_open || at == 0 || at >= data.len() || data[at - 1] != NL {
        return false;
    }
    if reached_limit(st.hits, limit) {
        st.budget_hit = true;
        return true;
    }
    let ne = multiline_enclosing_end(data, at, at);
    if ne > st.blk_hi {
        st.blk_hi = ne;
    }
    st.hits += 1;
    false
}

/// Same line extension for the zero-allocation summary scanner: respects `-m` and adds the kept
/// line to `total_lines` without incrementing `total_matches`.
#[inline]
pub fn open_summary_multi_line(
    sum: &mut MultiSummary,
    data: &[u8],
    at: usize,
    limit: Option<usize>,
    need_lines: bool,
) -> bool {
    if sum.blocks == 0 || at == 0 || at >= data.len() || data[at - 1] != NL {
        return false;
    }
    if reached_limit(sum.hits, limit) {
        sum.budget_hit = true;
        return true;
    }
    let ne = multiline_enclosing_end(data, at, at);
    if ne > sum.last_full_end {
        if need_lines {
            sum.total_lines += count_lines(&data[sum.last_full_end..ne]);
        }
        sum.last_full_end = ne;
    }
    sum.hits += 1;
    false
}

#[inline]
pub fn pcre_try_find_multi(
    m: &heme_regex::PcreMatcher,
    data: &[u8],
    pos: usize,
    sc: &mut heme_regex::PcreScratch,
) -> Result<Option<heme_regex::Span>, os::Errno> {
    Ok(match m.try_find_at_scratch(data, pos, sc) {
        Ok(v) => v,
        Err(heme_regex::MatchLimitExceeded {}) => {
            return Err(os::Errno {
                code: ERR_PCRE_MATCH_LIMIT,
            });
        }
    })
}

pub fn scan_multiline_plain_human(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    sink: &mut Vec<u8>,
) -> Result<FileHit, os::Errno> {
    if data.is_empty() || budget_spent(limit) {
        return Ok(FileHit {
            matched: false,
            matched_lines: 0,
            matches: 0,
            searched: data.len(),
            bytes_printed: 0,
            elapsed_ns: 0,
        });
    }
    let trail_nl = !opts.null_data && data[data.len() - 1] == NL;
    let mut st = PlainMultiState::default();
    match e {
        Engine::Pcre { matcher, .. } => {
            let mut sc = matcher.scratch();
            let mut pos: usize = 0;
            let mut has_last_ne = false;
            let mut last_ne_end: usize = 0;
            loop {
                match pcre_try_find_multi(matcher, data, pos, &mut sc)? {
                    None => {
                        break;
                    }
                    Some(sp) => {
                        let hi: usize = if sp.hi < sp.lo { sp.lo } else { sp.hi };
                        if sp.lo == hi {
                            if has_last_ne && sp.lo == last_ne_end {
                                if open_plain_multi_line(&mut st, data, sp.lo, limit) {
                                    break;
                                }
                                if pos >= data.len() {
                                    break;
                                }
                                pos += 1;
                                continue;
                            }
                            if sp.lo == data.len() && trail_nl {
                                break;
                            }
                            if plain_multi_step(
                                &mut st,
                                sink,
                                data,
                                sp.lo,
                                multiline_enclosing_end(data, sp.lo, hi),
                                limit,
                            ) {
                                break;
                            }
                            let base: usize = if hi > pos { hi } else { pos };
                            if base >= data.len() {
                                break;
                            }
                            pos = base + 1;
                        } else {
                            if plain_multi_step(
                                &mut st,
                                sink,
                                data,
                                sp.lo,
                                multiline_enclosing_end(data, sp.lo, hi),
                                limit,
                            ) {
                                break;
                            }
                            has_last_ne = true;
                            last_ne_end = hi;
                            if hi > pos {
                                pos = hi;
                            } else {
                                if pos >= data.len() {
                                    break;
                                }
                                pos += 1;
                            }
                        }
                    }
                }
            }
        }
        _ => {
            let raw_spans = collect_multiline_spans(data, opts, e)?;
            let sv = &raw_spans[..];
            for k in 0..sv.len() {
                if plain_multi_step(&mut st, sink, data, sv[k].start, sv[k].block_end, limit) {
                    break;
                }
                if sv[k].opens_next && open_plain_multi_line(&mut st, data, sv[k].end, limit) {
                    break;
                }
            }
        }
    }
    if st.has_open {
        flush_plain_multi_block(sink, data, st.blk_lo, st.blk_hi);
        st.last_full_end = st.blk_hi;
    }
    let searched: usize = if st.budget_hit && st.blocks > 0 {
        st.last_full_end
    } else {
        data.len()
    };
    Ok(FileHit {
        matched: st.blocks > 0,
        matched_lines: st.blocks,
        matches: st.matches,
        searched,
        bytes_printed: 0,
        elapsed_ns: 0,
    })
}

pub fn multiline_enclosing_end(data: &[u8], m_start: usize, m_end: usize) -> usize {
    if m_end > m_start && data[m_end - 1] == NL {
        m_end
    } else {
        let nl = find_byte(data, m_end, data.len(), NL);
        if nl < data.len() { nl + 1 } else { data.len() }
    }
}

/// Whether the non-empty span `[sp_lo, sp_hi)` ends on a line terminator and an empty match follows
/// it (O(1) anchored check), so the next line belongs to the same matched block when `-m` allows.
#[inline]
pub fn regex_span_opens_next_line(
    m: &heme_regex::Matcher,
    data: &[u8],
    sp_lo: usize,
    sp_hi: usize,
) -> bool {
    sp_hi > sp_lo
        && sp_hi < data.len()
        && data[sp_hi - 1] == NL
        && heme_regex::matches_empty_at(m, data, sp_hi)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultiCfg {
    pub collect: bool,
    pub bool_only: bool,
    pub pure_count: bool,
    pub need_lines: bool,
    pub limit: Option<usize>,
}

pub fn multi_emit(
    data: &[u8],
    cfg: MultiCfg,
    lo: usize,
    hi: usize,
    sum: &mut MultiSummary,
    out: &mut Vec<MSpan>,
) -> bool {
    if cfg.collect {
        out.push(MSpan {
            start: lo,
            end: hi,
            block_end: multiline_enclosing_end(data, lo, hi),
            opens_next: false,
        });
        return false;
    }
    if cfg.bool_only {
        *sum = MultiSummary {
            blocks: 1,
            total_lines: 1,
            total_matches: 1,
            last_full_end: data.len(),
            budget_hit: false,
            ..MultiSummary::default()
        };
        return true;
    }
    if cfg.pure_count {
        sum.total_matches += 1;
        return false;
    }
    multi_summary_push(
        sum,
        data,
        lo,
        hi,
        multiline_enclosing_end(data, lo, hi),
        cfg.limit,
        cfg.need_lines,
    )
}

pub fn scan_multiline_core(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    cfg: MultiCfg,
    sum: &mut MultiSummary,
    out: &mut Vec<MSpan>,
) -> Result<(), os::Errno> {
    if data.is_empty() || budget_spent(cfg.limit) {
        return Ok(());
    }
    let trail_nl = !opts.null_data && data[data.len() - 1] == NL;
    match e {
        Engine::Pcre { matcher, .. } => {
            if cfg.bool_only {
                let hit_m = match matcher.try_has_multiline_match(data, trail_nl) {
                    Ok(v) => v,
                    Err(heme_regex::MatchLimitExceeded {}) => {
                        return Err(os::Errno {
                            code: ERR_PCRE_MATCH_LIMIT,
                        });
                    }
                };
                if hit_m {
                    *sum = MultiSummary {
                        blocks: 1,
                        total_lines: 1,
                        total_matches: 1,
                        last_full_end: data.len(),
                        budget_hit: false,
                        ..MultiSummary::default()
                    };
                }
                return Ok(());
            }
            if cfg.pure_count {
                let mut mcnt = match matcher.try_count_all(data, true) {
                    Ok(v) => v,
                    Err(heme_regex::MatchLimitExceeded {}) => {
                        return Err(os::Errno {
                            code: ERR_PCRE_MATCH_LIMIT,
                        });
                    }
                };
                if mcnt == 0 && !trail_nl {
                    let hit_eof = match matcher.try_has_multiline_match(data, false) {
                        Ok(v) => v,
                        Err(heme_regex::MatchLimitExceeded {}) => {
                            return Err(os::Errno {
                                code: ERR_PCRE_MATCH_LIMIT,
                            });
                        }
                    };
                    if hit_eof {
                        mcnt = 1;
                    }
                }
                let bcnt: usize = if mcnt > 0 { 1 } else { 0 };
                *sum = MultiSummary {
                    blocks: bcnt,
                    total_lines: bcnt,
                    total_matches: mcnt,
                    last_full_end: data.len(),
                    budget_hit: false,
                    ..MultiSummary::default()
                };
                return Ok(());
            }
            let mut sc = matcher.scratch();
            let mut pos: usize = 0;
            let mut has_last_ne = false;
            let mut last_ne_end: usize = 0;
            loop {
                match pcre_try_find_multi(matcher, data, pos, &mut sc)? {
                    None => {
                        break;
                    }
                    Some(sp) => {
                        let hi: usize = if sp.hi < sp.lo { sp.lo } else { sp.hi };
                        if sp.lo == hi {
                            if has_last_ne && sp.lo == last_ne_end {
                                if cfg.collect {
                                    if !out.is_empty()
                                        && sp.lo == out[out.len() - 1].end
                                        && sp.lo > 0
                                        && sp.lo < data.len()
                                        && data[sp.lo - 1] == NL
                                    {
                                        out.last_mut().unwrap().opens_next = true;
                                    }
                                } else if open_summary_multi_line(
                                    sum,
                                    data,
                                    sp.lo,
                                    cfg.limit,
                                    cfg.need_lines,
                                ) {
                                    break;
                                }
                                if pos >= data.len() {
                                    break;
                                }
                                pos += 1;
                                continue;
                            }
                            if sp.lo == data.len() && trail_nl {
                                break;
                            }
                            if multi_emit(data, cfg, sp.lo, hi, sum, out) {
                                break;
                            }
                            let base: usize = if hi > pos { hi } else { pos };
                            if base >= data.len() {
                                break;
                            }
                            pos = base + 1;
                        } else {
                            if multi_emit(data, cfg, sp.lo, hi, sum, out) {
                                break;
                            }
                            has_last_ne = true;
                            last_ne_end = hi;
                            if hi > pos {
                                pos = hi;
                            } else {
                                if pos >= data.len() {
                                    break;
                                }
                                pos += 1;
                            }
                        }
                    }
                }
            }
            Ok(())
        }
        Engine::Regex {
            matcher, has_lazy, ..
        } => {
            let q = if opts.patterns.len() == 1 {
                &opts.patterns[0]
            } else {
                &opts.query
            };
            let need_pike = *has_lazy
                || opts.replace.is_some()
                || opts.patterns.len() > 1
                || (!opts.fixed && pattern_needs_pike_spans(q));
            let spans = if need_pike {
                heme_regex::pike_find_all_bytes_raw(matcher, data)
            } else {
                heme_regex::find_all_bytes_raw(matcher, data)
            };
            if cfg.pure_count {
                let mut mcnt: usize = 0;
                let mut saw_eof_empty = false;
                for k in 0..spans.len() {
                    let sp = spans[k];
                    if sp.lo == sp.hi && sp.lo == data.len() {
                        if !trail_nl {
                            saw_eof_empty = true;
                        }
                        continue;
                    }
                    mcnt += 1;
                }
                if mcnt == 0 && saw_eof_empty {
                    mcnt = 1;
                }
                let bcnt: usize = if mcnt > 0 { 1 } else { 0 };
                *sum = MultiSummary {
                    blocks: bcnt,
                    total_lines: bcnt,
                    total_matches: mcnt,
                    last_full_end: data.len(),
                    budget_hit: false,
                    ..MultiSummary::default()
                };
                return Ok(());
            }
            for k in 0..spans.len() {
                let sp = spans[k];
                if sp.lo == sp.hi && sp.lo == data.len() && trail_nl {
                    continue;
                }
                if multi_emit(data, cfg, sp.lo, sp.hi, sum, out) {
                    break;
                }
                if regex_span_opens_next_line(matcher, data, sp.lo, sp.hi) {
                    if cfg.collect {
                        out.last_mut().unwrap().opens_next = true;
                    } else if open_summary_multi_line(sum, data, sp.hi, cfg.limit, cfg.need_lines) {
                        break;
                    }
                }
            }
            Ok(())
        }
        Engine::Literal {
            needle,
            fold,
            fold_needle,
            ..
        } => {
            let nv = &needle[..];
            if nv.is_empty() {
                let mut pos: usize = 0;
                while pos <= data.len() {
                    if pos == data.len() && trail_nl {
                        break;
                    }
                    if multi_emit(data, cfg, pos, pos, sum, out) {
                        break;
                    }
                    if pos >= data.len() {
                        break;
                    }
                    pos += 1;
                }
            } else if *fold
                && !query_no_unicode(opts)
                && let Some(fnd) = fold_needle
            {
                let mut pos: usize = 0;
                while pos < data.len() {
                    match find_uni_fold(data, pos, data.len(), fnd) {
                        None => {
                            break;
                        }
                        Some(sp) => {
                            if !opts.word || word_ok(data, sp.start, sp.end) {
                                if multi_emit(data, cfg, sp.start, sp.end, sum, out) {
                                    break;
                                }
                                pos = if sp.end > pos { sp.end } else { pos + 1 };
                            } else {
                                let dec = decode_utf8_at(data, sp.start);
                                pos = sp.start + (if dec.width > 0 { dec.width } else { 1 });
                            }
                        }
                    }
                }
            } else {
                let probe = make_lit_probe(nv, *fold);
                let mut pos: usize = 0;
                while pos + nv.len() <= data.len() {
                    let hit = find_lit_probe(data, pos, data.len(), nv, *fold, probe);
                    if hit >= data.len() {
                        break;
                    }
                    let end = hit + nv.len();
                    if !opts.word || word_ok(data, hit, end) {
                        if multi_emit(data, cfg, hit, end, sum, out) {
                            break;
                        }
                        pos = end;
                    } else {
                        pos = hit + 1;
                    }
                }
            }
            if cfg.pure_count && sum.total_matches > 0 {
                sum.blocks = 1;
                sum.total_lines = 1;
                sum.last_full_end = data.len();
            }
            Ok(())
        }
        Engine::Literals { .. } => Ok(()),
    }
}

/// Zero-allocation multiline summary scanner for `-c`, `--count-matches`, `-l`,
/// `--files-without-match`, and `-q` (when `!opts.invert && !opts.json`).
pub fn scan_multiline_summary(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    shape: Shape,
    limit: Option<usize>,
    track_stats: bool,
) -> Result<MultiSummary, os::Errno> {
    let mut sum = MultiSummary::default();
    let mut out: Vec<MSpan> = Vec::new();
    let cfg = MultiCfg {
        collect: false,
        bool_only: !track_stats
            && matches!(limit, Some(1))
            && (matches!(shape, Shape::Quiet)
                || matches!(opts.mode, Mode::List)
                || matches!(opts.mode, Mode::FilesWithoutMatch)),
        pure_count: !track_stats && limit.is_none(),
        need_lines: track_stats || !matches!(opts.mode, Mode::Count),
        limit,
    };
    scan_multiline_core(data, opts, e, cfg, &mut sum, &mut out)?;
    Ok(sum)
}

/// Collects every non-overlapping raw byte match span over whole buffer `data` for `e`, each with
/// its own line end (`MSpan.block_end`) and whether an empty match opens the next line.
pub fn collect_multiline_spans(
    data: &[u8],
    opts: &Options,
    e: &Engine,
) -> Result<Vec<MSpan>, os::Errno> {
    let mut sum = MultiSummary::default();
    let mut out: Vec<MSpan> = Vec::new();
    let cfg = MultiCfg {
        collect: true,
        bool_only: false,
        pure_count: false,
        need_lines: false,
        limit: None,
    };
    scan_multiline_core(data, opts, e, cfg, &mut sum, &mut out)?;
    Ok(out)
}

/// A tail match may depend on bytes outside the line. Keep only the part inside
/// the body. An empty match just before a NUL counts even when the search
/// slice ends there; only the original buffer end excludes an empty match.
pub fn tail_line_spans(
    data: &[u8],
    lo: usize,
    te: usize,
    buffer_end: usize,
    e: &Engine,
) -> Result<Vec<Submatch>, os::Errno> {
    let mut subs: Vec<Submatch> = Vec::new();
    let mut pos = lo;
    while pos <= te {
        let hit: Option<heme_regex::Span> = match e {
            Engine::Regex { matcher, .. } => matcher.find_bytes_at(data, pos),
            Engine::Pcre { matcher, .. } => match matcher.try_find_at(data, pos) {
                Ok(v) => v,
                Err(heme_regex::MatchLimitExceeded {}) => {
                    return Err(os::Errno {
                        code: ERR_PCRE_MATCH_LIMIT,
                    });
                }
            },
            _ => None,
        };
        let Some(sp) = hit else {
            break;
        };
        if sp.lo > te || sp.lo == buffer_end {
            break;
        }
        let end = te.min(sp.lo.max(sp.hi));
        if end > sp.lo
            || (sp.lo == sp.hi && (subs.is_empty() || subs[subs.len() - 1].end != sp.lo - lo))
        {
            subs.push(Submatch {
                start: sp.lo - lo,
                end: end - lo,
            });
        }
        if sp.hi > te {
            break;
        }
        pos = if end > sp.lo { end } else { sp.lo + 1 };
    }
    Ok(subs)
}

/// One record's non-overlapping match spans, relative to the record. `Engine.Literals` has no
/// multiline span walker, so its record is scanned line by line and the spans merged; every other
/// engine walks the record as one haystack.
pub fn record_spans(
    rec: &[u8],
    opts: &Options,
    e: &Engine,
    want: bool,
) -> Result<Vec<Submatch>, os::Errno> {
    assert!(!opts.invert);
    if rec.is_empty() {
        // An empty record is one empty line: the pattern alone decides, and a hit is the record's
        // single zero-width span, so `--count-matches ''` counts one per empty record.
        return Ok(if empty_record_matches(opts, e)? {
            vec![Submatch { start: 0, end: 0 }]
        } else {
            Vec::new()
        });
    }
    let is_lits = matches!(e, Engine::Literals { .. });
    if is_lits {
        let sc = scan_block(rec, opts, e, None, true)?;
        if !want {
            for i in 0..sc.lines.len() {
                if !sc.lines[i].matches.is_empty() {
                    return Ok(vec![Submatch { start: 0, end: 0 }]);
                }
            }
            return Ok(Vec::new());
        }
        let mut out: Vec<Submatch> = Vec::new();
        for i in 0..sc.lines.len() {
            let lstart = sc.lines[i].start;
            for k in 0..sc.lines[i].matches.len() {
                let sm = sc.lines[i].matches[k];
                out.push(Submatch {
                    start: lstart + sm.start,
                    end: lstart + sm.end,
                });
            }
        }
        return Ok(out);
    }
    let spans = collect_multiline_spans(rec, opts, e)?;
    if !want {
        return Ok(if !spans.is_empty() {
            vec![Submatch { start: 0, end: 0 }]
        } else {
            Vec::new()
        });
    }
    let mut out = Vec::with_capacity(spans.len());
    for k in 0..spans.len() {
        out.push(Submatch {
            start: spans[k].start,
            end: spans[k].end,
        });
    }
    Ok(out)
}

pub fn scan_records_impl(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    spans: bool,
    do_invert: bool,
) -> Result<Scan, os::Errno> {
    if opts.invert {
        let mut pos_opts = copy_options(opts);
        pos_opts.invert = false;
        return scan_records_pos(data, &pos_opts, e, limit, spans, do_invert);
    }
    scan_records_pos(data, opts, e, limit, spans, do_invert)
}

pub fn scan_records_pos(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    spans: bool,
    do_invert: bool,
) -> Result<Scan, os::Errno> {
    let mut lines: Vec<LineMatch> = Vec::new();
    if data.is_empty() {
        return Ok(Scan {
            lines,
            binary: false,
        });
    }
    let mut at: usize = 0;
    let mut number: usize = 1;
    while at < data.len() {
        let end = find_byte(data, at, data.len(), 0);
        let full_end: usize = if end < data.len() { end + 1 } else { end };
        let subs = record_spans(&data[at..end], opts, e, spans)?;
        let hit = if do_invert {
            subs.is_empty()
        } else {
            !subs.is_empty()
        };
        if hit {
            let kept = if do_invert { Vec::new() } else { subs };
            lines.push(LineMatch {
                number,
                start: at,
                text_end: end,
                full_end,
                matches: kept,
            });
            if reached_limit(lines.len(), limit) {
                break;
            }
        }
        if full_end == end && end == data.len() {
            break;
        }
        at = full_end;
        number += 1;
    }
    Ok(Scan {
        lines,
        binary: false,
    })
}

/// Scans one `--null-data` buffer record by record: each record is its own haystack, so its inner
/// newlines never split it. Returns one `LineMatch` per matching record (its byte range is the
/// whole record, terminator included), honouring `-v` and the `-m` budget.
pub fn scan_records(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    spans: bool,
) -> Result<Scan, os::Errno> {
    scan_records_impl(data, opts, e, limit, spans, opts.invert)
}

/// Positive-only `scan_records` (ignores `opts.invert` without cloning `Options`).
pub fn scan_records_positive(
    data: &[u8],
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    spans: bool,
) -> Result<Scan, os::Errno> {
    scan_records_impl(data, opts, e, limit, spans, false)
}

/// Groups raw multiline spans into coalesced whole-line `MultiBlock`s, computing 1-based line
/// numbers, `-c` step counts, and `-m` block budgets in one linear pass.
pub fn build_multi_scan(
    data: &[u8],
    spans: &[MSpan],
    limit: Option<usize>,
    apply_limit: bool,
) -> MultiScan {
    let mut blocks: Vec<MultiBlock> = Vec::new();
    let mut c_steps: usize = 0;
    let mut limit_hits: usize = 0;
    let mut total_lines: usize = 0;
    let mut total_matches: usize = 0;
    let mut prev_c_end: usize = 0;
    let mut counted_at: usize = 0;
    let mut cur_line: usize = 1;
    let budget_hit = 'scan: {
        for i in 0..spans.len() {
            let sp = spans[i];
            let eof_empty = sp.start == sp.end && sp.start == data.len();
            let le = sp.block_end;
            let nb = blocks.len();
            let extends = nb > 0 && sp.start < blocks[nb - 1].full_end;
            if apply_limit
                && reached_limit(limit_hits, limit)
                && !(extends && sp.end <= blocks[nb - 1].full_end)
            {
                break 'scan true;
            }
            let ls: usize = if extends {
                0
            } else {
                line_begin(data, sp.start)
            };
            if extends || (nb > 0 && ls < blocks[nb - 1].full_end) {
                let bidx = nb - 1;
                let old_end = blocks[bidx].full_end;
                let bstart = blocks[bidx].start;
                if le > old_end {
                    let added_lines = count_lines(&data[old_end..le]);
                    blocks[bidx].full_end = le;
                    blocks[bidx].line_count += added_lines;
                    total_lines += added_lines;
                }
                if !eof_empty && sp.start < blocks[bidx].full_end {
                    blocks[bidx].subs.push(Submatch {
                        start: sp.start - bstart,
                        end: sp.end - bstart,
                    });
                    total_matches += 1;
                    limit_hits += 1;
                    if sp.start >= prev_c_end {
                        c_steps += 1;
                        prev_c_end = le;
                    }
                }
            } else {
                if ls > counted_at {
                    cur_line += count_byte_avx2(&data[counted_at..ls], NL);
                    counted_at = ls;
                }
                let lc = count_lines(&data[ls..le]);
                let mut subs: Vec<Submatch> = Vec::new();
                if !eof_empty && sp.start < le {
                    subs.push(Submatch {
                        start: sp.start - ls,
                        end: sp.end - ls,
                    });
                    total_matches += 1;
                    limit_hits += 1;
                    if sp.start >= prev_c_end {
                        c_steps += 1;
                        prev_c_end = le;
                    }
                } else if c_steps == 0 {
                    c_steps = 1;
                    prev_c_end = le;
                    limit_hits += 1;
                }
                blocks.push(MultiBlock {
                    start: ls,
                    full_end: le,
                    first_line: cur_line,
                    line_count: lc,
                    subs,
                });
                total_lines += lc;
            }
            if sp.opens_next && !blocks.is_empty() {
                if apply_limit && reached_limit(limit_hits, limit) {
                    break 'scan true;
                }
                let bidx = blocks.len() - 1;
                let old_end = blocks[bidx].full_end;
                let ne = multiline_enclosing_end(data, sp.end, sp.end);
                if ne > old_end {
                    let added_lines = count_lines(&data[old_end..ne]);
                    blocks[bidx].full_end = ne;
                    blocks[bidx].line_count += added_lines;
                    total_lines += added_lines;
                }
                limit_hits += 1;
            }
        }
        false
    };
    MultiScan {
        blocks,
        c_steps,
        total_lines,
        total_matches,
        budget_hit,
    }
}
