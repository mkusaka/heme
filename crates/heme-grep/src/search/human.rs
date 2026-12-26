//! Streaming plain output and inverted scanning (-v): matching lines written straight into the
//! caller's buffer with zero Vec<LineMatch> allocation, the fused AVX2 dual-mask inverted byte
//! sweeps, and `invert` for scan-level line inversion.
use crate::*;

/// Summary returned by `scan_human_block` alongside the updated line-number cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HumanHit {
    pub matched_lines: usize,
    pub last_full_end: usize,
    pub counted_at: usize,
    pub number: usize,
    pub matches: usize,
}

/// Emits all complete/trailing unmatched lines inside `data[from..to]` into the sink's own buffer,
/// returning `true` when `limit` is reached. It takes the sink whole because a call that takes
/// `mut s.out` while a loan of `s.path`/`s.sep` is live is refused by the BIR lender check.
#[inline]
pub fn emit_unmatched_gap(s: &mut InvertHumanSink, data: &[u8], from: usize, to: usize) -> bool {
    if from >= to {
        return false;
    }
    if !s.trim && !s.show_path && !s.show_line && s.limit.is_none() {
        let seg = &data[from..to];
        let nl_c = count_byte_avx2(seg, NL);
        let trailing = seg[seg.len() - 1] != NL;
        s.matched_lines += if trailing { nl_c + 1 } else { nl_c };
        reserve_record(&mut s.out, seg.len() + 1);
        s.out.extend_from_slice(seg);
        if trailing {
            s.out.push(NL);
        }
        s.last_full_end = to;
        return false;
    }
    let mut at = from;
    while at < to {
        let nl = find_byte(data, at, to, NL);
        let full_end: usize = if nl < to { nl + 1 } else { to };
        reserve_record(&mut s.out, 0);
        if s.show_path {
            let shown = &s.path[..];
            s.out.extend_from_slice(shown);
            let sep = &s.sep[..];
            s.out.extend_from_slice(sep);
        }
        if s.show_line {
            push_u64_direct(&mut s.out, s.number);
            let sep = &s.sep[..];
            s.out.extend_from_slice(sep);
        }
        let body_end: usize = if nl < to { nl } else { full_end };
        let mut tstart = at;
        if s.trim {
            while tstart < body_end && is_trim_ws(data[tstart]) {
                tstart += 1;
            }
        }
        s.out.extend_from_slice(&data[tstart..full_end]);
        if full_end == to && data[full_end - 1] != NL {
            s.out.push(NL);
        }
        s.matched_lines += 1;
        s.last_full_end = full_end;
        if nl < to {
            s.number += 1;
        }
        if reached_limit(s.matched_lines, s.limit) {
            return true;
        }
        at = full_end;
    }
    false
}

/// Fused 32-byte AVX2 dual-mask inverted single-byte scanner (`(v == needle)` + `(v == NL)` in one
/// load per 32 bytes): zero `Vec<LineMatch>` allocs and bulk-copies contiguous unmatched runs.
pub fn scan_invert_byte_avx2(
    data: &[u8],
    b0: u8,
    b1: u8,
    path: &[u8],
    sep: &[u8],
    show_path: bool,
    show_line: bool,
    first_line: usize,
    limit: Option<usize>,
    out_in: Vec<u8>,
) -> (HumanHit, Vec<u8>) {
    let mut out = out_in;
    let plain_bulk = !show_path && !show_line;
    let has_limit = limit.is_some();
    let lim_n: usize = limit.unwrap_or_default();
    let fold_two = b0 != b1;
    let vnl = U8x32::splat(NL);
    let vb0 = U8x32::splat(b0);
    let vb1 = U8x32::splat(b1);
    let mut line_start: usize = 0;
    let mut run_start: usize = 0;
    let mut in_run = false;
    let mut line_has_hit = false;
    let mut line_no = first_line;
    let mut matched_lines: usize = 0;
    let mut last_full_end: usize = 0;
    let mut pos: usize = 0;
    while pos.wrapping_add(32) <= data.len() {
        let v = U8x32::load(data, pos);
        let mut nl_m = v.eq(vnl).bitmask();
        let hit_m = (if fold_two {
            (v.eq(vb0) | v.eq(vb1)).bitmask()
        } else {
            v.eq(vb0).bitmask()
        }) as usize;
        if nl_m == 0 {
            if hit_m != 0 {
                line_has_hit = true;
            }
            pos = pos.wrapping_add(32);
            continue;
        }
        let mut prev_bit: usize = 0;
        while nl_m != 0 {
            let tz = nl_m.trailing_zeros() as usize;
            let span_mask = 1usize
                .wrapping_shl(tz as u32)
                .wrapping_sub(1usize.wrapping_shl(prev_bit as u32));
            let hit = line_has_hit || ((hit_m & span_mask) != 0);
            let full_end = pos.wrapping_add(tz).wrapping_add(1);
            if !hit {
                matched_lines = matched_lines.wrapping_add(1);
                last_full_end = full_end;
                if plain_bulk {
                    if !in_run {
                        run_start = line_start;
                        in_run = true;
                    }
                } else {
                    if show_path {
                        out.extend_from_slice(path);
                        out.extend_from_slice(sep);
                    }
                    if show_line {
                        push_u64_direct(&mut out, line_no);
                        out.extend_from_slice(sep);
                    }
                    out.extend_from_slice(&data[line_start..full_end]);
                }
                if has_limit && matched_lines >= lim_n {
                    if in_run {
                        out.extend_from_slice(&data[run_start..full_end]);
                    }
                    return (
                        HumanHit {
                            matched_lines,
                            last_full_end,
                            counted_at: full_end,
                            number: line_no.wrapping_add(1),
                            matches: 0,
                        },
                        out,
                    );
                }
            } else if in_run {
                out.extend_from_slice(&data[run_start..line_start]);
                in_run = false;
            }
            line_start = full_end;
            line_has_hit = false;
            line_no = line_no.wrapping_add(1);
            prev_bit = tz.wrapping_add(1);
            nl_m = nl_m & nl_m.wrapping_sub(1);
        }
        if prev_bit < 32 && hit_m.wrapping_shr(prev_bit as u32) != 0 {
            line_has_hit = true;
        }
        pos = pos.wrapping_add(32);
    }
    while pos < data.len() {
        let c = data[pos];
        if c == NL {
            let full_end = pos.wrapping_add(1);
            if !line_has_hit {
                matched_lines = matched_lines.wrapping_add(1);
                last_full_end = full_end;
                if plain_bulk {
                    if !in_run {
                        run_start = line_start;
                        in_run = true;
                    }
                } else {
                    if show_path {
                        out.extend_from_slice(path);
                        out.extend_from_slice(sep);
                    }
                    if show_line {
                        push_u64_direct(&mut out, line_no);
                        out.extend_from_slice(sep);
                    }
                    out.extend_from_slice(&data[line_start..full_end]);
                }
                if has_limit && matched_lines >= lim_n {
                    if in_run {
                        out.extend_from_slice(&data[run_start..full_end]);
                    }
                    return (
                        HumanHit {
                            matched_lines,
                            last_full_end,
                            counted_at: full_end,
                            number: line_no.wrapping_add(1),
                            matches: 0,
                        },
                        out,
                    );
                }
            } else if in_run {
                out.extend_from_slice(&data[run_start..line_start]);
                in_run = false;
            }
            line_start = full_end;
            line_has_hit = false;
            line_no = line_no.wrapping_add(1);
        } else if c == b0 || (fold_two && c == b1) {
            line_has_hit = true;
        }
        pos = pos.wrapping_add(1);
    }
    if line_start < data.len() {
        if !line_has_hit {
            matched_lines = matched_lines.wrapping_add(1);
            last_full_end = data.len();
            if plain_bulk {
                let rs: usize = if in_run { run_start } else { line_start };
                out.extend_from_slice(&data[rs..]);
                out.push(NL);
                in_run = false;
            } else {
                if show_path {
                    out.extend_from_slice(path);
                    out.extend_from_slice(sep);
                }
                if show_line {
                    push_u64_direct(&mut out, line_no);
                    out.extend_from_slice(sep);
                }
                out.extend_from_slice(&data[line_start..]);
                out.push(NL);
            }
        } else if in_run {
            out.extend_from_slice(&data[run_start..line_start]);
            in_run = false;
        }
    }
    if in_run {
        out.extend_from_slice(&data[run_start..line_start]);
    }
    (
        HumanHit {
            matched_lines,
            last_full_end,
            counted_at: data.len(),
            number: line_no,
            matches: 0,
        },
        out,
    )
}

/// Fused 32-byte AVX2 dual-mask inverted single-byte line counter (`-c -v`).
pub fn count_invert_byte_avx2(data: &[u8], b0: u8, b1: u8) -> usize {
    let fold_two = b0 != b1;
    let vnl = U8x32::splat(NL);
    let vb0 = U8x32::splat(b0);
    let vb1 = U8x32::splat(b1);
    let mut line_start: usize = 0;
    let mut line_has_hit = false;
    let mut non_match: usize = 0;
    let mut pos: usize = 0;
    while pos.wrapping_add(32) <= data.len() {
        let v = U8x32::load(data, pos);
        let mut nl_m = v.eq(vnl).bitmask();
        let hit_m = (if fold_two {
            (v.eq(vb0) | v.eq(vb1)).bitmask()
        } else {
            v.eq(vb0).bitmask()
        }) as usize;
        if nl_m == 0 {
            if hit_m != 0 {
                line_has_hit = true;
            }
            pos = pos.wrapping_add(32);
            continue;
        }
        let mut prev_bit: usize = 0;
        while nl_m != 0 {
            let tz = nl_m.trailing_zeros() as usize;
            let span_mask = 1usize
                .wrapping_shl(tz as u32)
                .wrapping_sub(1usize.wrapping_shl(prev_bit as u32));
            if !line_has_hit && (hit_m & span_mask) == 0 {
                non_match = non_match.wrapping_add(1);
            }
            line_start = pos.wrapping_add(tz).wrapping_add(1);
            line_has_hit = false;
            prev_bit = tz.wrapping_add(1);
            nl_m = nl_m & nl_m.wrapping_sub(1);
        }
        if prev_bit < 32 && hit_m.wrapping_shr(prev_bit as u32) != 0 {
            line_has_hit = true;
        }
        pos = pos.wrapping_add(32);
    }
    while pos < data.len() {
        let c = data[pos];
        if c == NL {
            if !line_has_hit {
                non_match = non_match.wrapping_add(1);
            }
            line_start = pos.wrapping_add(1);
            line_has_hit = false;
        } else if c == b0 || (fold_two && c == b1) {
            line_has_hit = true;
        }
        pos = pos.wrapping_add(1);
    }
    if line_start < data.len() && !line_has_hit {
        non_match = non_match.wrapping_add(1);
    }
    non_match
}

pub fn single_byte_invert_pair(e: &Engine, word: bool) -> Option<(u8, u8)> {
    if word {
        return None;
    }
    match e {
        Engine::Literal { needle, fold, .. } => {
            if needle.len() != 1 {
                return None;
            }
            let b = needle[0];
            if b == NL {
                return None;
            }
            if !*fold {
                return Some((b, b));
            }
            if b >= 128 {
                return None;
            }
            let lo = ascii_lower(b);
            if lo == b's' || lo == b'k' {
                return None;
            }
            let hi: u8 = if lo.is_ascii_lowercase() { lo - 32 } else { lo };
            Some((lo, hi))
        }
        _ => None,
    }
}

/// Zero-allocation streaming sink for inverted plain output (`-v`): emits unmatched gaps directly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvertHumanSink {
    pub out: Vec<u8>,
    /// Owned for the same reason as `HumanSink`; empty unless the path is printed.
    pub path: Vec<u8>,
    /// Owned for the same reason as `HumanSink`.
    pub sep: Vec<u8>,
    pub show_path: bool,
    pub show_line: bool,
    pub trim: bool,
    pub cursor: usize,
    pub number: usize,
    pub matched_lines: usize,
    pub last_full_end: usize,
    pub stopped: bool,
    pub limit: Option<usize>,
}

#[inline]
pub fn invert_skip_line(
    s: &mut InvertHumanSink,
    data: &[u8],
    start: usize,
    line_end: usize,
) -> bool {
    if s.stopped {
        return true;
    }
    if start > s.cursor && emit_unmatched_gap(s, data, s.cursor, start) {
        s.cursor = s.last_full_end;
        s.stopped = true;
        return true;
    }
    let full_end: usize = if line_end < data.len() {
        line_end + 1
    } else {
        data.len()
    };
    if full_end > s.cursor {
        if s.show_line && line_end < data.len() {
            s.number += 1;
        }
        s.cursor = full_end;
    }
    false
}

impl MatchSink for InvertHumanSink {
    #[inline]
    fn on_span(
        &mut self,
        data: &[u8],
        at: usize,
        end: usize,
        _spans: bool,
        _limit: Option<usize>,
    ) -> usize {
        let start: usize = if at <= self.cursor {
            self.cursor
        } else if find_byte(data, self.cursor, at, NL) >= at {
            self.cursor
        } else {
            line_begin(data, at)
        };
        let line_end = find_byte(data, end, data.len(), NL);
        if invert_skip_line(self, data, start, line_end) {
            return data.len();
        }
        self.cursor
    }
    fn on_empty(&mut self, data: &[u8], _spans: bool, _byte_mode: bool, _limit: Option<usize>) {
        if self.show_line {
            self.number += count_byte_avx2(&data[self.cursor..], NL);
        }
        self.cursor = data.len();
    }
    #[inline]
    fn on_regex_line(
        &mut self,
        data: &[u8],
        start: usize,
        line_end: usize,
        m: &heme_regex::Matcher,
        ascii_m: Option<&heme_regex::Matcher>,
        anchor: Option<&AnchorWindow>,
        flags: MatchFlags,
        _limit: Option<usize>,
    ) -> bool {
        let te = crlf_text_end(data, start, line_end, flags.crlf);
        if !regex_line_is_match_anchored(&data[start..te], m, ascii_m, anchor, flags.anchor_hit) {
            return false;
        }
        invert_skip_line(self, data, start, line_end)
    }
    #[inline]
    fn on_regex_tail(
        &mut self,
        data: &[u8],
        from: usize,
        p: usize,
        line_end: usize,
        m: &heme_regex::Matcher,
        ascii_m: Option<&heme_regex::Matcher>,
        flags: MatchFlags,
        _limit: Option<usize>,
    ) -> bool {
        let te = crlf_text_end(data, p, line_end, flags.crlf);
        if !regex_line_is_match(&data[p..te], m, ascii_m) {
            return false;
        }
        let start: usize = if p == from || data[p - 1] == NL {
            p
        } else {
            line_begin(data, p)
        };
        invert_skip_line(self, data, start, line_end)
    }
}

/// The bytes a human sink echoes before `:line:`: copied once when the path is printed, and left
/// empty otherwise so the renderer stays allocation-free for a single explicit file.
pub fn display_path(path: &[u8], show: bool) -> Vec<u8> {
    if !show {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(path.len());
    out.extend_from_slice(path);
    out
}

/// The separator a human sink writes after the path and the line number, owned for the same reason
/// as the path and left empty when neither is printed, so the streaming renderer allocates nothing.
pub fn display_sep(sep: &[u8], show: bool) -> Vec<u8> {
    if !show || sep.is_empty() {
        return Vec::new();
    }
    path_bytes(sep)
}

pub fn scan_invert_human_block(
    data: &[u8],
    path: &[u8],
    first_line: usize,
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    out: &mut Vec<u8>,
) -> Result<HumanHit, os::Errno> {
    if !opts.trim
        && let Some(pair) = single_byte_invert_pair(e, opts.word)
    {
        let taken = std::mem::take(out);
        *out = Vec::new();
        let (hit, ret_out) = scan_invert_byte_avx2(
            data,
            pair.0,
            pair.1,
            path,
            field_sep_bytes(opts),
            opts.with_filename,
            opts.line_number,
            first_line,
            limit,
            taken,
        );
        *out = ret_out;
        return Ok(hit);
    }
    let flags = MatchFlags {
        fold: opts.ignore_case,
        word: opts.word,
        spans: false,
        crlf: opts.crlf,
        ascii_fold: query_no_unicode(opts),
        pike_spans: false,
        anchor_hit: usize::MAX,
    };
    let taken = std::mem::take(out);
    *out = Vec::new();
    let mut isink = InvertHumanSink {
        out: taken,
        path: display_path(path, opts.with_filename),
        sep: display_sep(
            field_sep_bytes(opts),
            opts.with_filename || opts.line_number,
        ),
        show_path: opts.with_filename,
        show_line: opts.line_number,
        trim: opts.trim,
        cursor: 0,
        number: first_line,
        matched_lines: 0,
        last_full_end: 0,
        stopped: false,
        limit,
    };
    let err_code = match (|| -> Result<i32, os::Errno> {
        let _ = drive_engine(data, e, flags, None, &mut isink)?;
        Ok(0)
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => code,
    };
    if err_code != 0 {
        let ret_out = isink.out;
        *out = ret_out;
        return Err(os::Errno { code: err_code });
    }
    if !isink.stopped && isink.cursor < data.len() {
        let hit_lim = {
            let from = isink.cursor;
            emit_unmatched_gap(&mut isink, data, from, data.len())
        };
        isink.cursor = if hit_lim {
            isink.last_full_end
        } else {
            data.len()
        };
    }
    let counted_at: usize = if opts.line_number { isink.cursor } else { 0 };
    let hit = HumanHit {
        matched_lines: isink.matched_lines,
        last_full_end: isink.last_full_end,
        counted_at,
        number: isink.number,
        matches: 0,
    };
    let ret_out = isink.out;
    *out = ret_out;
    Ok(hit)
}

/// Streams plain matching (or `-v` inverted) lines of `data` directly into `out` with zero `Vec<LineMatch>` alloc.
pub fn scan_human_block(
    data: &[u8],
    path: &[u8],
    first_line: usize,
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    out: Vec<u8>,
) -> Result<(HumanHit, Vec<u8>), os::Errno> {
    if budget_spent(limit) || data.is_empty() {
        return Ok((
            HumanHit {
                matched_lines: 0,
                last_full_end: 0,
                counted_at: 0,
                number: first_line,
                matches: 0,
            },
            out,
        ));
    }
    if opts.invert {
        let mut inv_out = out;
        let hit = scan_invert_human_block(data, path, first_line, opts, e, limit, &mut inv_out)?;
        return Ok((hit, inv_out));
    }
    let flags = MatchFlags {
        fold: opts.ignore_case,
        word: opts.word,
        spans: false,
        crlf: opts.crlf,
        ascii_fold: query_no_unicode(opts),
        pike_spans: false,
        anchor_hit: usize::MAX,
    };
    let need_sep = opts.with_filename || opts.line_number;
    let fsep = field_sep_bytes(opts);
    let sep_byte: u8 = if need_sep && fsep.len() == 1 {
        fsep[0]
    } else {
        0
    };
    let sep_buf = if need_sep && sep_byte == 0 {
        display_sep(fsep, true)
    } else {
        Vec::new()
    };
    let mut hs = HumanSink {
        out,
        path: display_path(path, opts.with_filename),
        sep_byte,
        sep: sep_buf,
        show_path: opts.with_filename,
        show_line: opts.line_number,
        trim: opts.trim,
        counted_at: 0,
        number: first_line,
        matched_lines: 0,
        last_full_end: 0,
        path_sep_added: false,
    };
    let _ = drive_engine(data, e, flags, limit, &mut hs)?;
    let hit = HumanHit {
        matched_lines: hs.matched_lines,
        last_full_end: hs.last_full_end,
        counted_at: hs.counted_at,
        number: hs.number,
        matches: 0,
    };
    Ok((hit, hs.out))
}

/// Direct zero-allocation `-o` twin of `scan_human_block_reuse`.
pub fn scan_only_match_block_reuse(
    data: &[u8],
    path_buf: &mut Vec<u8>,
    first_line: usize,
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    out: &mut Vec<u8>,
) -> Result<HumanHit, os::Errno> {
    let orig_len = path_buf.len();
    let flags = MatchFlags {
        fold: opts.ignore_case,
        word: opts.word,
        spans: true,
        pike_spans: opts_needs_pike_spans(opts, e),
        crlf: opts.crlf,
        ascii_fold: query_no_unicode(opts),
        anchor_hit: usize::MAX,
    };
    let need_sep = opts.with_filename || opts.line_number;
    let fsep = field_sep_bytes(opts);
    let sep_byte: u8 = if need_sep && fsep.len() == 1 {
        fsep[0]
    } else {
        0
    };
    let sep = if need_sep && sep_byte == 0 {
        display_sep(fsep, true)
    } else {
        Vec::new()
    };
    let taken_out = std::mem::take(out);
    *out = Vec::new();
    let taken_path = std::mem::take(path_buf);
    *path_buf = Vec::new();
    let mut oms = OnlyMatchSink {
        out: taken_out,
        path: taken_path,
        sep_byte,
        sep,
        show_path: opts.with_filename,
        show_line: opts.line_number,
        counted_at: 0,
        number: first_line,
        matched_lines: 0,
        last_line_end: 0,
        last_full_end: 0,
        has_open: false,
        full: false,
        spans_buf: Vec::new(),
        path_sep_added: false,
        matches: 0,
    };
    let res = match (|| -> Result<Result<(), i32>, os::Errno> {
        let _ = drive_engine(data, e, flags, limit, &mut oms)?;
        Ok(Ok(()))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let hit = HumanHit {
        matched_lines: oms.matched_lines,
        last_full_end: oms.last_full_end,
        counted_at: oms.counted_at,
        number: oms.number,
        matches: oms.matches,
    };
    let ro = oms.out;
    let mut rp = oms.path;
    rp.truncate(orig_len);
    *out = ro;
    *path_buf = rp;
    match res {
        Ok(_) => Ok(hit),
        Err(code) => Err(os::Errno { code }),
    }
}

/// Zero-allocation variant of `scan_human_block` that borrows a caller-owned reusable `path_buf`
/// (moving it into `HumanSink` and returning it untouched) so non-matching files allocate nothing.
pub fn scan_human_block_reuse(
    data: &[u8],
    path_buf: &mut Vec<u8>,
    first_line: usize,
    opts: &Options,
    e: &Engine,
    limit: Option<usize>,
    out: &mut Vec<u8>,
) -> Result<HumanHit, os::Errno> {
    if budget_spent(limit) || data.is_empty() {
        return Ok(HumanHit {
            matched_lines: 0,
            last_full_end: 0,
            counted_at: 0,
            number: first_line,
            matches: 0,
        });
    }
    if opts.only_matching {
        return scan_only_match_block_reuse(data, path_buf, first_line, opts, e, limit, out);
    }
    if opts.invert {
        return scan_invert_human_block(data, &path_buf[..], first_line, opts, e, limit, out);
    }
    let orig_path_len = path_buf.len();
    let flags = MatchFlags {
        fold: opts.ignore_case,
        word: opts.word,
        spans: false,
        crlf: opts.crlf,
        ascii_fold: query_no_unicode(opts),
        pike_spans: false,
        anchor_hit: usize::MAX,
    };
    let need_sep = opts.with_filename || opts.line_number;
    let fsep = field_sep_bytes(opts);
    let sep_byte: u8 = if need_sep && fsep.len() == 1 {
        fsep[0]
    } else {
        0
    };
    let sep_buf = if need_sep && sep_byte == 0 {
        display_sep(fsep, true)
    } else {
        Vec::new()
    };
    let taken_out = std::mem::take(out);
    *out = Vec::new();
    let taken_path = std::mem::take(path_buf);
    *path_buf = Vec::new();
    let mut hs = HumanSink {
        out: taken_out,
        path: taken_path,
        sep_byte,
        sep: sep_buf,
        show_path: opts.with_filename,
        show_line: opts.line_number,
        trim: opts.trim,
        counted_at: 0,
        number: first_line,
        matched_lines: 0,
        last_full_end: 0,
        path_sep_added: false,
    };
    let drive_res = match (|| -> Result<Result<(), i32>, os::Errno> {
        let _ = drive_engine(data, e, flags, limit, &mut hs)?;
        Ok(Ok(()))
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => Err(code),
    };
    let hit = HumanHit {
        matched_lines: hs.matched_lines,
        last_full_end: hs.last_full_end,
        counted_at: hs.counted_at,
        number: hs.number,
        matches: 0,
    };
    let ret_out = hs.out;
    let mut ret_path = hs.path;
    ret_path.truncate(orig_path_len);
    *out = ret_out;
    *path_buf = ret_path;
    match drive_res {
        Ok(_) => Ok(hit),
        Err(code) => Err(os::Errno { code }),
    }
}

/// Non-matching lines for `-v`, reported whole with no submatches up to `limit`.
pub fn invert(data: &[u8], found: &Scan, limit: Option<usize>) -> Scan {
    let mut out: Vec<LineMatch> = Vec::new();
    if budget_spent(limit) {
        return Scan {
            lines: out,
            binary: false,
        };
    }
    let mut at: usize = 0;
    let mut number: usize = 1;
    let mut k: usize = 0;
    while at < data.len() {
        let end = find_byte(data, at, data.len(), NL);
        let full_end: usize = if end < data.len() { end + 1 } else { end };
        if k < found.lines.len() && found.lines[k].number == number {
            k += 1;
        } else {
            out.push(LineMatch {
                number,
                start: at,
                text_end: end,
                full_end,
                matches: Vec::new(),
            });
            if reached_limit(out.len(), limit) {
                break;
            }
        }
        if full_end == end && end == data.len() {
            break;
        }
        at = full_end;
        number += 1;
    }
    Scan {
        lines: out,
        binary: false,
    }
}
