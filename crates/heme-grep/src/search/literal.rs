//! Match sinks and the literal scanners that drive them: the monomorphized `MatchSink` trait,
//! zero-alloc line counters (-c, -l, -q), direct human emission, the collecting sink, and
//! whole-buffer literal scans including simple Unicode case folding.
use crate::*;

/// Monomorphized match consumer shared by every literal, alternation, and regex scanner.
/// `CountSink` counts matched lines in a register with zero heap allocation, skipping
/// `line_begin` and newline counting; `CollectSink` lazily counts lines and records `LineMatch`.
pub trait MatchSink {
    fn on_span(
        &mut self,
        data: &[u8],
        at: usize,
        end: usize,
        spans: bool,
        limit: Option<usize>,
    ) -> usize;
    fn on_empty(&mut self, data: &[u8], spans: bool, byte_mode: bool, limit: Option<usize>);
    fn on_regex_line(
        &mut self,
        data: &[u8],
        start: usize,
        line_end: usize,
        m: &heme_regex::Matcher,
        ascii_m: Option<&heme_regex::Matcher>,
        anchor: Option<&AnchorWindow>,
        flags: MatchFlags,
        limit: Option<usize>,
    ) -> bool;
    fn on_regex_tail(
        &mut self,
        data: &[u8],
        from: usize,
        p: usize,
        line_end: usize,
        m: &heme_regex::Matcher,
        ascii_m: Option<&heme_regex::Matcher>,
        flags: MatchFlags,
        limit: Option<usize>,
    ) -> bool;
}

/// Inline newline finder: slices `data[from..to]` upfront to drop per-chunk bounds checks,
/// scans 32-byte AVX2 chunks, and finishes short tails with one overlapping 32-byte load.
#[inline(always)]
pub fn find_nl_in(data: &[u8], from: usize, to: usize) -> usize {
    if from >= to || to > data.len() {
        return to;
    }
    let s = &data[from..to];
    let len = s.len();
    let mut at: usize = 0;
    let vnl = U8x32::splat(NL);
    while len.wrapping_sub(at) >= 32 {
        let m = U8x32::load(s, at).eq(vnl).bitmask();
        if m != 0 {
            return from
                .wrapping_add(at)
                .wrapping_add((m as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    if at < len {
        if len >= 32 {
            let base = len.wrapping_sub(32);
            let m = U8x32::load(s, base).eq(vnl).bitmask() as usize;
            let bits = m.wrapping_shr(at.wrapping_sub(base) as u32);
            if bits != 0 {
                return from
                    .wrapping_add(at)
                    .wrapping_add(bits.trailing_zeros() as usize);
            }
            return to;
        } else if to >= 32 {
            let base = to.wrapping_sub(32);
            let m = U8x32::load(data, base).eq(vnl).bitmask() as usize;
            let bits = m.wrapping_shr(from.wrapping_add(at).wrapping_sub(base) as u32);
            if bits != 0 {
                return from
                    .wrapping_add(at)
                    .wrapping_add(bits.trailing_zeros() as usize);
            }
            return to;
        }
        while at < len {
            if s[at] == NL {
                return from.wrapping_add(at);
            }
            at = at.wrapping_add(1);
        }
    }
    to
}

/// Inline newline counter between two byte offsets: slices `data[from..to]` upfront to drop the
/// SCEV bounds-check prologue, packs paired 32-byte AVX2 masks into one 64-bit `popcnt`, and
/// finishes short tails with one masked overlapping 32-byte load.
#[inline(always)]
pub fn count_nl_between(data: &[u8], from: usize, to: usize) -> usize {
    if from >= to || to > data.len() {
        return 0;
    }
    let s = &data[from..to];
    let len = s.len();
    if len >= 8192 {
        return count_byte_avx2(s, NL);
    }
    let mut at: usize = 0;
    let mut n: usize = 0;
    let vnl = U8x32::splat(NL);
    if len >= 64 {
        let limit64 = len.wrapping_sub(64);
        while at <= limit64 {
            let m0 = U8x32::load(s, at).eq(vnl).bitmask();
            let m1 = U8x32::load(s, at.wrapping_add(32)).eq(vnl).bitmask();
            n = n.wrapping_add((m0 as usize | ((m1 as usize) << 32)).count_ones() as usize);
            at = at.wrapping_add(64);
        }
    }
    while len.wrapping_sub(at) >= 32 {
        let m = U8x32::load(s, at).eq(vnl).bitmask();
        n = n.wrapping_add(m.count_ones() as usize);
        at = at.wrapping_add(32);
    }
    if at < len {
        if len >= 32 {
            let base = len.wrapping_sub(32);
            let m = U8x32::load(s, base).eq(vnl).bitmask() as usize;
            n = n
                .wrapping_add((m.wrapping_shr(at.wrapping_sub(base) as u32)).count_ones() as usize);
        } else if to >= 32 {
            let base = to.wrapping_sub(32);
            let m = U8x32::load(data, base).eq(vnl).bitmask() as usize;
            n = n.wrapping_add(
                (m.wrapping_shr(from.wrapping_add(at).wrapping_sub(base) as u32)).count_ones()
                    as usize,
            );
        } else {
            while at < len {
                if s[at] == NL {
                    n = n.wrapping_add(1);
                }
                at = at.wrapping_add(1);
            }
        }
    }
    n
}

/// Zero-allocation line counter for `-c` (without `-o`), `-l`, and `-q`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountSink {
    pub count: usize,
}

impl MatchSink for CountSink {
    #[inline]
    fn on_span(
        &mut self,
        data: &[u8],
        _at: usize,
        end: usize,
        _spans: bool,
        limit: Option<usize>,
    ) -> usize {
        self.count += 1;
        if reached_limit(self.count, limit) {
            return data.len();
        }
        let line_end = find_nl_in(data, end, data.len());
        if line_end >= data.len() {
            data.len()
        } else {
            line_end + 1
        }
    }
    fn on_empty(&mut self, data: &[u8], _spans: bool, _byte_mode: bool, limit: Option<usize>) {
        self.count += clamp_limit(count_lines(data), limit);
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
        limit: Option<usize>,
    ) -> bool {
        let te = crlf_text_end(data, start, line_end, flags.crlf);
        if !regex_line_is_match_anchored(&data[start..te], m, ascii_m, anchor, flags.anchor_hit) {
            return false;
        }
        self.count += 1;
        reached_limit(self.count, limit)
    }
    #[inline]
    fn on_regex_tail(
        &mut self,
        data: &[u8],
        _from: usize,
        p: usize,
        line_end: usize,
        m: &heme_regex::Matcher,
        ascii_m: Option<&heme_regex::Matcher>,
        flags: MatchFlags,
        limit: Option<usize>,
    ) -> bool {
        let te = crlf_text_end(data, p, line_end, flags.crlf);
        if !regex_line_is_match(&data[p..te], m, ascii_m) {
            return false;
        }
        self.count += 1;
        reached_limit(self.count, limit)
    }
}

/// Direct zero-allocation human line renderer (`path:line:text\n`) for plain mode without
/// color, `-o`, `-v`, `--json`, or context: writes matching lines while hot in L1 cache and
/// skips `count_byte(NL)` completely when `show_line` is false.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HumanSink {
    pub out: Vec<u8>,
    /// Owned, not `view [u8]`: a struct holding a view cannot be mutated through a `mut` parameter
    /// (the BIR lender check kills the held loan), and it stays empty when `show_path` is false so
    /// the plain single-file renderer allocates nothing.
    pub path: Vec<u8>,
    /// Single-byte fast separator (avoids heap alloc on the common `":"` separator).
    pub sep_byte: u8,
    /// Multi-byte separator fallback (empty when `sep_byte != 0`).
    pub sep: Vec<u8>,
    /// Whether the separator was appended to `path` (reused as the whole `path:sep` prefix).
    pub path_sep_added: bool,
    pub show_path: bool,
    pub show_line: bool,
    pub trim: bool,
    pub counted_at: usize,
    pub number: usize,
    pub matched_lines: usize,
    pub last_full_end: usize,
}

/// Formats unsigned decimal `x` (plus optional single-byte `sep` when `with_sep` is true)
/// without a stack-slice `memmove`: packs up to 8 output bytes into one little-endian `u64`
/// store (`push_u64_le` + `truncate`), falling back to `Bytes.push_u64` for larger values.
#[inline(always)]
pub fn push_u64_sep_direct(out: &mut Vec<u8>, x: usize, sep: u8, with_sep: bool) {
    let fast_cap: usize = if with_sep { 10_000_000 } else { 100_000_000 };
    if x < fast_cap {
        let mut w: usize = if with_sep { sep as usize } else { 0 };
        let mut n: usize = if with_sep { 1 } else { 0 };
        let mut v = x;
        loop {
            let q = v / 10;
            w = (w << 8) | ((v.wrapping_sub(q.wrapping_mul(10))).wrapping_add(48));
            n = n.wrapping_add(1);
            if q == 0 {
                break;
            }
            v = q;
        }
        let base = out.len();
        out.extend_from_slice(&w.to_le_bytes());
        out.truncate(base.wrapping_add(n));
        return;
    }
    push_u64(out, x);
    if with_sep {
        out.push(sep);
    }
}

/// Formats unsigned decimal `x` straight into `out` without a stack-slice `memmove`.
#[inline]
pub fn push_u64_direct(out: &mut Vec<u8>, x: usize) {
    push_u64_sep_direct(out, x, 0, false);
}

#[inline]
pub fn push_sep(out: &mut Vec<u8>, sep: &[u8]) {
    if sep.len() == 1 {
        out.push(sep[0]);
    } else {
        out.extend_from_slice(sep);
    }
}

/// The body of one printed line: `line` with `-o`'s leading whitespace trimmed by `trim`, and a
/// newline appended when the record had none. Shared by `emit_human_line` and the sinks that
/// write straight into their own buffer.
#[inline]
pub fn push_human_line_body(out: &mut Vec<u8>, line: &[u8], trim: bool) {
    if trim {
        let body_end: usize = if !line.is_empty() && line[line.len() - 1] == NL {
            line.len() - 1
        } else {
            line.len()
        };
        let mut start: usize = 0;
        while start < body_end && is_trim_ws(line[start]) {
            start += 1;
        }
        out.extend_from_slice(&line[start..]);
        if line.is_empty() || line[line.len() - 1] != NL {
            out.push(NL);
        }
        return;
    }
    out.extend_from_slice(line);
    if line.is_empty() || line[line.len() - 1] != NL {
        out.push(NL);
    }
}

#[inline]
pub fn emit_human_line(
    out: &mut Vec<u8>,
    path: &[u8],
    sep: &[u8],
    show_path: bool,
    show_line: bool,
    number: usize,
    line: &[u8],
    trim: bool,
) {
    if show_path {
        out.extend_from_slice(path);
        push_sep(out, sep);
    }
    if show_line {
        push_u64_direct(out, number);
        push_sep(out, sep);
    }
    push_human_line_body(out, line, trim);
}

#[inline]
pub fn human_record(
    s: &mut HumanSink,
    data: &[u8],
    start: usize,
    line_end: usize,
    limit: Option<usize>,
) -> bool {
    let mut line_no = s.number;
    if s.show_line && start > s.counted_at {
        line_no += count_nl_between(data, s.counted_at, start);
    }
    let full_end: usize = if line_end < data.len() {
        line_end + 1
    } else {
        line_end
    };
    if s.show_line {
        s.counted_at = full_end;
        s.number = if full_end > line_end {
            line_no + 1
        } else {
            line_no
        };
    }
    // Append the separator to the owned path once per file so every emitted line copies the
    // whole `path:sep` prefix without re-branching on the separator.
    if s.show_path && !s.path_sep_added {
        s.path_sep_added = true;
        if s.sep_byte != 0 {
            s.path.push(s.sep_byte);
        } else {
            let sep = &s.sep[..];
            s.path.extend_from_slice(sep);
        }
    }
    let line = &data[start..full_end];
    reserve_record(&mut s.out, s.path.len() + 21 + s.sep.len() + line.len() + 1);
    if s.show_path {
        s.out.extend_from_slice(&s.path[..]);
    }
    if s.show_line {
        if s.sep_byte != 0 {
            push_u64_sep_direct(&mut s.out, line_no, s.sep_byte, true);
        } else {
            push_u64_direct(&mut s.out, line_no);
            s.out.extend_from_slice(&s.sep[..]);
        }
    }
    if s.trim {
        push_human_line_body(&mut s.out, line, true);
    } else {
        s.out.extend_from_slice(line);
        if line_end >= data.len() {
            s.out.push(NL);
        }
    }
    s.matched_lines += 1;
    s.last_full_end = full_end;
    reached_limit(s.matched_lines, limit)
}

impl MatchSink for HumanSink {
    #[inline(always)]
    fn on_span(
        &mut self,
        data: &[u8],
        at: usize,
        end: usize,
        _spans: bool,
        limit: Option<usize>,
    ) -> usize {
        let start: usize = if at == self.last_full_end {
            at
        } else {
            line_begin(data, at)
        };
        let line_end = find_nl_in(data, end, data.len());
        if !self.show_line && !self.show_path && !self.trim {
            let full_end: usize = if line_end < data.len() {
                line_end + 1
            } else {
                line_end
            };
            reserve_record(&mut self.out, full_end - start + 1);
            self.out.extend_from_slice(&data[start..full_end]);
            if line_end >= data.len() {
                self.out.push(NL);
            }
            self.matched_lines += 1;
            self.last_full_end = full_end;
            return if reached_limit(self.matched_lines, limit) || line_end >= data.len() {
                data.len()
            } else {
                full_end
            };
        }
        if human_record(self, data, start, line_end, limit) || line_end >= data.len() {
            data.len()
        } else {
            line_end + 1
        }
    }
    fn on_empty(&mut self, data: &[u8], _spans: bool, _byte_mode: bool, limit: Option<usize>) {
        if budget_spent(limit) {
            return;
        }
        let mut at: usize = 0;
        while at < data.len() {
            let end = find_nl_in(data, at, data.len());
            let full_end: usize = if end < data.len() { end + 1 } else { end };
            if self.show_path {
                let shown = &self.path[..];
                self.out.extend_from_slice(shown);
                if self.sep_byte != 0 {
                    self.out.push(self.sep_byte);
                } else {
                    let sep = &self.sep[..];
                    self.out.extend_from_slice(sep);
                }
            }
            if self.show_line {
                push_u64_direct(&mut self.out, self.number);
                if self.sep_byte != 0 {
                    self.out.push(self.sep_byte);
                } else {
                    let sep = &self.sep[..];
                    self.out.extend_from_slice(sep);
                }
            }
            let line = &data[at..full_end];
            push_human_line_body(&mut self.out, line, self.trim);
            self.matched_lines += 1;
            self.last_full_end = full_end;
            if self.show_line {
                self.counted_at = full_end;
                if full_end > end {
                    self.number += 1;
                }
            }
            if reached_limit(self.matched_lines, limit) || (full_end == end && end == data.len()) {
                break;
            }
            at = full_end;
        }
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
        limit: Option<usize>,
    ) -> bool {
        let te = crlf_text_end(data, start, line_end, flags.crlf);
        if !regex_line_is_match_anchored(&data[start..te], m, ascii_m, anchor, flags.anchor_hit) {
            return false;
        }
        human_record(self, data, start, line_end, limit)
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
        limit: Option<usize>,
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
        human_record(self, data, start, line_end, limit)
    }
}

/// Direct zero-allocation renderer for plain `-o` (non-empty patterns): writes `path:line:match\n`
/// straight into `out`, reusing `spans_buf` across regex lines without allocating `LineMatch`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlyMatchSink {
    pub out: Vec<u8>,
    pub path: Vec<u8>,
    pub sep_byte: u8,
    pub sep: Vec<u8>,
    pub path_sep_added: bool,
    pub show_path: bool,
    pub show_line: bool,
    pub counted_at: usize,
    pub number: usize,
    pub matched_lines: usize,
    pub matches: usize,
    pub last_line_end: usize,
    pub last_full_end: usize,
    pub has_open: bool,
    pub full: bool,
    pub spans_buf: Vec<heme_regex::Span>,
}

#[inline]
pub fn om_push_prefix(s: &mut OnlyMatchSink) {
    reserve_record(&mut s.out, 0);
    if s.show_path {
        if !s.path_sep_added {
            s.path_sep_added = true;
            if s.sep_byte != 0 {
                s.path.push(s.sep_byte);
            } else {
                s.path.extend_from_slice(&s.sep[..]);
            }
        }
        s.out.extend_from_slice(&s.path[..]);
    }
    if s.show_line {
        if s.sep_byte != 0 {
            push_u64_sep_direct(&mut s.out, s.number, s.sep_byte, true);
        } else {
            push_u64_direct(&mut s.out, s.number);
            s.out.extend_from_slice(&s.sep[..]);
        }
    }
}

#[inline]
pub fn om_regex_slice(
    s: &mut OnlyMatchSink,
    data: &[u8],
    start: usize,
    line_end: usize,
    slice: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    anchor: Option<&AnchorWindow>,
    flags: MatchFlags,
    limit: Option<usize>,
) -> bool {
    s.spans_buf.clear();
    let mut used_anchor = false;
    if slice.len() >= ANCHOR_MIN_LINE
        && let Some(aw) = anchor
        && anchor_usable(slice, aw)
    {
        used_anchor = true;
        let subs =
            anchor_line_spans_from(slice, aw, flags.anchor_hit, m, ascii_m, flags.pike_spans);
        for k in 0..subs.len() {
            s.spans_buf.push(heme_regex::Span {
                lo: subs[k].start,
                hi: subs[k].end,
            });
        }
    }
    if !used_anchor {
        if flags.pike_spans {
            if !regex_line_is_match(slice, m, ascii_m) {
                return false;
            }
            let psp = heme_regex::pike_find_all_bytes_raw(m, slice);
            for k in 0..psp.len() {
                s.spans_buf.push(psp[k]);
            }
        } else if !m.has_flat_dfa()
            && let Some(am) = ascii_m
            && is_ascii(slice)
        {
            am.find_all_bytes_into(slice, &mut s.spans_buf);
        } else {
            m.find_all_bytes_into(slice, &mut s.spans_buf);
        }
    }
    let n = s.spans_buf.len();
    if n == 0 {
        return false;
    }
    if s.show_line && start > s.counted_at {
        s.number += count_nl_between(data, s.counted_at, start);
        s.counted_at = start;
    }
    for k in 0..n {
        let sp = s.spans_buf[k];
        if s.show_path || s.show_line {
            om_push_prefix(s);
        }
        reserve_record(&mut s.out, sp.hi - sp.lo + 1);
        s.out.extend_from_slice(&slice[sp.lo..sp.hi]);
        s.out.push(NL);
    }
    s.matched_lines += 1;
    s.matches += n;
    s.last_line_end = line_end;
    s.last_full_end = if line_end < data.len() {
        line_end + 1
    } else {
        line_end
    };
    s.has_open = true;
    reached_limit(s.matched_lines, limit)
}

impl MatchSink for OnlyMatchSink {
    #[inline]
    fn on_span(
        &mut self,
        data: &[u8],
        at: usize,
        end: usize,
        _spans: bool,
        limit: Option<usize>,
    ) -> usize {
        if !self.show_path && !self.show_line && limit.is_none() {
            // Non-zero hit sentinel skips per-hit newline scans (is_direct_only_match excludes --stats/--json/-c/-l/-L/-q).
            self.matched_lines = 1;
            self.matches += 1;
            reserve_record(&mut self.out, end - at + 1);
            self.out.extend_from_slice(&data[at..end]);
            self.out.push(NL);
            return end;
        }
        if !self.has_open || at > self.last_line_end {
            if self.full {
                return data.len();
            }
            let start: usize = if self.has_open && at == self.last_full_end {
                at
            } else {
                line_begin(data, at)
            };
            if self.show_line && start > self.counted_at {
                self.number += count_nl_between(data, self.counted_at, start);
                self.counted_at = start;
            }
            self.last_line_end = find_nl_in(data, end, data.len());
            self.last_full_end = if self.last_line_end < data.len() {
                self.last_line_end + 1
            } else {
                self.last_line_end
            };
            self.has_open = true;
            self.matched_lines += 1;
            if reached_limit(self.matched_lines, limit) {
                self.full = true;
            }
        }
        if self.show_path || self.show_line {
            om_push_prefix(self);
        }
        self.matches += 1;
        reserve_record(&mut self.out, end - at + 1);
        self.out.extend_from_slice(&data[at..end]);
        self.out.push(NL);
        end
    }
    fn on_empty(&mut self, _data: &[u8], _spans: bool, _byte_mode: bool, _limit: Option<usize>) {}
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
        limit: Option<usize>,
    ) -> bool {
        om_regex_slice(
            self,
            data,
            start,
            line_end,
            &data[start..line_end],
            m,
            ascii_m,
            anchor,
            flags,
            limit,
        )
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
        limit: Option<usize>,
    ) -> bool {
        let start: usize = if flags.pike_spans || self.show_line {
            if p == from || data[p - 1] == NL {
                p
            } else {
                line_begin(data, p)
            }
        } else {
            p
        };
        om_regex_slice(
            self,
            data,
            start,
            line_end,
            if flags.pike_spans {
                &data[start..line_end]
            } else {
                &data[p..line_end]
            },
            m,
            ascii_m,
            None,
            flags,
            limit,
        )
    }
}

/// Collecting sink recording `LineMatch` entries and lazy 1-based line numbers.
/// Counts newlines in `data[from..to]`, stopping early at `cap` when `cap > 0` and the gap is wide
/// (`>= 8192` bytes) so context mode without `-n` skips O(file_bytes) newline counting between rare hits.
#[inline]
pub fn advance_line_no(data: &[u8], from: usize, to: usize, line_cap: usize) -> usize {
    if line_cap == usize::MAX {
        return 0;
    }
    if line_cap > 0 && to > from && to - from >= 8192 {
        let mut at = from;
        let mut n: usize = 0;
        while n < line_cap && at < to {
            let nl = find_byte(data, at, to, NL);
            if nl >= to {
                break;
            }
            n += 1;
            at = nl + 1;
        }
        return n;
    }
    count_byte_avx2(&data[from..to], NL)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectSink {
    pub lines: Vec<LineMatch>,
    pub counted_at: usize,
    pub line: usize,
    pub line_end: usize,
    pub number: usize,
    pub line_cap: usize,
    pub crlf: bool,
    pub open: bool,
    pub full: bool,
}

impl CollectSink {
    pub fn new() -> CollectSink {
        CollectSink {
            lines: Vec::new(),
            counted_at: 0,
            line: 0,
            line_end: 0,
            number: 1,
            line_cap: 0,
            crlf: false,
            open: false,
            full: false,
        }
    }
}

impl Default for CollectSink {
    fn default() -> Self {
        Self::new()
    }
}

impl MatchSink for CollectSink {
    #[inline]
    fn on_span(
        &mut self,
        data: &[u8],
        at: usize,
        end: usize,
        spans: bool,
        limit: Option<usize>,
    ) -> usize {
        if !self.open || at > self.line_end {
            if self.full {
                return data.len();
            }
            let start = line_begin(data, at);
            self.number += advance_line_no(data, self.counted_at, start, self.line_cap);
            self.counted_at = start;
            self.line = start;
            self.line_end = find_byte(data, end, data.len(), NL);
            let full_end: usize = if self.line_end < data.len() {
                self.line_end + 1
            } else {
                self.line_end
            };
            self.lines.push(LineMatch {
                number: self.number,
                start,
                text_end: self.line_end,
                full_end,
                matches: Vec::new(),
            });
            self.open = true;
            if reached_limit(self.lines.len(), limit) {
                self.full = true;
            }
        }
        if spans {
            self.lines.last_mut().unwrap().matches.push(Submatch {
                start: at - self.line,
                end: end - self.line,
            });
            end
        } else {
            if self.full || self.line_end >= data.len() {
                data.len()
            } else {
                self.line_end + 1
            }
        }
    }
    fn on_empty(&mut self, data: &[u8], spans: bool, _byte_mode: bool, limit: Option<usize>) {
        if budget_spent(limit) {
            return;
        }
        let mut at: usize = 0;
        let mut number: usize = 1;
        while at < data.len() {
            let end = find_byte(data, at, data.len(), NL);
            let te = crlf_text_end(data, at, end, self.crlf);
            let full_end: usize = if end < data.len() { end + 1 } else { end };
            let matches = if spans {
                empty_line_spans(&data[at..te], full_end > end)
            } else {
                Vec::new()
            };
            self.lines.push(LineMatch {
                number,
                start: at,
                text_end: te,
                full_end,
                matches,
            });
            if reached_limit(self.lines.len(), limit) || (full_end == end && end == data.len()) {
                break;
            }
            at = full_end;
            number += 1;
        }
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
        limit: Option<usize>,
    ) -> bool {
        record_regex_line(
            data,
            start,
            line_end,
            m,
            ascii_m,
            anchor,
            flags,
            limit,
            self.line_cap,
            &mut self.counted_at,
            &mut self.number,
            &mut self.lines,
        )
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
        limit: Option<usize>,
    ) -> bool {
        record_regex_tail(
            data,
            from,
            p,
            line_end,
            m,
            ascii_m,
            flags,
            limit,
            self.line_cap,
            &mut self.counted_at,
            &mut self.number,
            &mut self.lines,
        )
    }
}

/// Zero-width byte boundary spans for an empty pattern `""`, matching `rg 16.0.0`: one empty
/// match per byte (not per UTF-8 scalar), plus the trailing `line.len..line.len` span only when the
/// line ends with `\n` (`has_nl`).
pub fn empty_line_spans(line: &[u8], has_nl: bool) -> Vec<Submatch> {
    let mut out = Vec::with_capacity(line.len() + 1);
    let mut pos: usize = 0;
    while pos < line.len() {
        out.push(Submatch {
            start: pos,
            end: pos,
        });
        pos += 1;
    }
    if has_nl {
        out.push(Submatch {
            start: line.len(),
            end: line.len(),
        });
    }
    out
}

/// Drops a trailing zero-width match right at EOF when a line has no trailing `\n`,
/// matching `rg 15.2.0` for `""`, `a*`, `$`, etc.
pub fn trim_eof_empty_span(subs: &mut Vec<Submatch>, body_len: usize, has_nl: bool) {
    if has_nl || subs.is_empty() {
        return;
    }
    let last_idx = subs.len() - 1;
    let last = subs[last_idx];
    if last.start == body_len && last.end == body_len {
        subs.truncate(last_idx);
    }
}

/// Whole-buffer literal scan using simple Unicode case folding (`ſ`/`K`/non-ASCII under `-i`).
pub fn drive_literal_uni_fold<S: MatchSink>(
    data: &[u8],
    fn_: &FoldNeedle,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    let mut search: usize = 0;
    while search < data.len() {
        match find_uni_fold(data, search, data.len(), fn_) {
            None => {
                break;
            }
            Some(sm) => {
                if flags.word && !word_ok(data, sm.start, sm.end) {
                    let dec = decode_utf8_at(data, sm.start);
                    search = sm.start + (if dec.width > 0 { dec.width } else { 1 });
                    continue;
                }
                search = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
            }
        }
    }
}

pub fn init_uni_fold_cache(n: usize) -> Vec<Submatch> {
    let mut cached = Vec::with_capacity(n);
    for _i in 0..n {
        cached.push(Submatch {
            start: NO_POS,
            end: NO_POS,
        });
    }
    cached
}

/// Cached per-branch multi-literal search under simple Unicode case folding (fallback when `-i`
/// crosses `ſ`/`K` or non-ASCII on non-ASCII data). Caches each branch's next word-valid hit
/// `(start, end)` (or `(data.len, data.len)` at EOF) and advances a branch only when its cached
/// `start` is `NO_POS` or falls before the monotonically advancing `cursor` — O(needles * data.len).
pub fn next_uni_fold_any_view(
    data: &[u8],
    cursor: usize,
    fns: &[FoldNeedle],
    cached: &mut [Submatch],
    word: bool,
) -> Option<Submatch> {
    let mut best_start = data.len();
    let mut best_end: usize = 0;
    for i in 0..fns.len() {
        let mut st = cached[i].start;
        let mut en = cached[i].end;
        if st == NO_POS || st < cursor {
            let mut from = cursor;
            st = data.len();
            en = data.len();
            while from < data.len() {
                match find_uni_fold(data, from, data.len(), &fns[i]) {
                    None => {
                        break;
                    }
                    Some(sm) => {
                        if !word || word_ok(data, sm.start, sm.end) {
                            st = sm.start;
                            en = sm.end;
                            break;
                        }
                        let dec = decode_utf8_at(data, sm.start);
                        from = sm.start + (if dec.width > 0 { dec.width } else { 1 });
                    }
                }
            }
            cached[i] = Submatch { start: st, end: en };
        }
        if st < data.len() && st < best_start {
            best_start = st;
            best_end = en;
        }
    }
    if best_start >= data.len() {
        None
    } else {
        Some(Submatch {
            start: best_start,
            end: best_end,
        })
    }
}

pub fn build_fold_needles(needles: &[Vec<u8>]) -> Vec<FoldNeedle> {
    let mut out = Vec::with_capacity(needles.len());
    for i in 0..needles.len() {
        if let Some(fn_) = build_fold_needle(&needles[i][..]) {
            out.push(fn_);
        }
    }
    out
}

pub fn all_have_fold_anchor(fns: &[FoldNeedle]) -> bool {
    for i in 0..fns.len() {
        if !fns[i].has_anchor {
            return false;
        }
    }
    true
}

pub fn drive_literals_uni_fold_view<S: MatchSink>(
    data: &[u8],
    fview: &[FoldNeedle],
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if fview.is_empty() {
        return;
    }
    if fview.len() >= 2 && fview.len() <= 4 && all_have_fold_anchor(fview) {
        let mut search: usize = 0;
        while search < data.len() {
            match find_uni_fold_small(data, search, data.len(), fview, flags.word) {
                None => {
                    break;
                }
                Some(sm) => {
                    search = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
                }
            }
        }
        return;
    }
    let mut cached = init_uni_fold_cache(fview.len());
    let mut search: usize = 0;
    while search < data.len() {
        match next_uni_fold_any_view(data, search, fview, &mut cached, flags.word) {
            None => {
                break;
            }
            Some(sm) => {
                search = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
            }
        }
    }
}

pub fn drive_literals_uni_fold<S: MatchSink>(
    data: &[u8],
    needles: &[Vec<u8>],
    pre: &[FoldNeedle],
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    if !pre.is_empty() {
        drive_literals_uni_fold_view(data, pre, flags, limit, sink);
        return;
    }
    let built = build_fold_needles(needles);
    drive_literals_uni_fold_view(data, &built[..], flags, limit, sink);
}

/// Drives a pre-expanded `s`/`S`/`ſ` and `k`/`K`/`K` folded `regex.Teddy` automaton in one SIMD pass.
pub fn drive_sk_teddy<S: MatchSink>(
    data: &[u8],
    td: &heme_regex::Teddy,
    fns: &[FoldNeedle],
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if budget_spent(limit) {
        return;
    }
    let mut p: usize = 0;
    while p < data.len() {
        match td.find_at(data, p) {
            None => {
                break;
            }
            Some(mm) => {
                let mut hi = mm.hi;
                if flags.word && !word_ok(data, mm.lo, hi) {
                    let mut found = NO_POS;
                    if word_left_ok(data, mm.lo) {
                        for i in 0..fns.len() {
                            let e = uni_fold_end_at(data, mm.lo, data.len(), &fns[i].scalars[..]);
                            if e != NO_POS && word_right_ok(data, e) {
                                found = e;
                                break;
                            }
                        }
                    }
                    if found == NO_POS {
                        let dec = decode_utf8_at(data, mm.lo);
                        p = mm.lo + (if dec.width > 0 { dec.width } else { 1 });
                        continue;
                    }
                    hi = found;
                }
                p = sink.on_span(data, mm.lo, hi, flags.spans, limit);
            }
        }
    }
}

/// Single-pass ASCII `-i` scan for needles containing `s`/`k`: caches each `ſ`/`K` twin offset
/// so every byte of `data` is checked for twins at most once (eliminating O(hits * len) rescans).
pub fn drive_literal_ascii_sk<S: MatchSink>(
    data: &[u8],
    needle: &[u8],
    fn_: &FoldNeedle,
    pr: LitScanProbe,
    want_s: bool,
    want_k: bool,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    let scalars = &fn_.scalars[..];
    let mut search: usize = 0;
    let mut twin = next_ascii_fold_twin_for(data, 1, data.len(), want_s, want_k);
    while search < data.len() {
        let span_end: usize = if twin >= data.len() {
            data.len()
        } else {
            line_begin(data, twin)
        };
        while search < span_end {
            let at = find_fold_with_probe(data, search, span_end, needle, pr);
            if at >= span_end {
                search = span_end;
                break;
            }
            let end = at + needle.len();
            if flags.word && !word_ok(data, at, end) {
                search = at + 1;
                continue;
            }
            search = sink.on_span(data, at, end, flags.spans, limit);
        }
        if search >= data.len() || twin >= data.len() {
            break;
        }
        let le = find_byte(data, twin, data.len(), NL);
        if search <= le {
            let mut p = search;
            while p < le {
                let end = uni_fold_end_at(data, p, le, scalars);
                if end != NO_POS {
                    if flags.word && !word_ok(data, p, end) {
                        let dec = decode_utf8_at(data, p);
                        p += if dec.width > 0 { dec.width } else { 1 };
                        continue;
                    }
                    p = sink.on_span(data, p, end, flags.spans, limit);
                    if p >= data.len() {
                        return;
                    }
                } else {
                    let dec = decode_utf8_at(data, p);
                    p += if dec.width > 0 { dec.width } else { 1 };
                }
            }
            search = if p > le {
                p
            } else if le < data.len() {
                le + 1
            } else {
                data.len()
            };
        }
        if search < data.len() && twin < search {
            twin = next_ascii_fold_twin_for(data, search, data.len(), want_s, want_k);
        }
    }
}

/// Whole-buffer literal scan into `sink` (recomputes the probe when no cached one is given).
pub fn drive_literal_with<S: MatchSink>(
    data: &[u8],
    needle: &[u8],
    pre: Option<&FoldNeedle>,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    drive_literal_cached_with(data, needle, pre, None, false, flags, limit, sink);
}

/// Whole-buffer literal scan using a compile-time cached `LitScanProbe` and newline flag when
/// available, falling back to per-call computation for direct/test callers. Dispatches ASCII
/// `s`/`k` `-i` needles through `drive_literal_ascii_sk` (single twin pass).
pub fn drive_literal_cached_with<S: MatchSink>(
    data: &[u8],
    needle: &[u8],
    pre: Option<&FoldNeedle>,
    probe: Option<LitScanProbe>,
    has_nl_known: bool,
    flags: MatchFlags,
    limit: Option<usize>,
    sink: &mut S,
) {
    if needle.is_empty() {
        if !flags.word && !budget_spent(limit) {
            sink.on_empty(data, flags.spans, flags.ascii_fold, limit);
        }
        return;
    }
    if budget_spent(limit) {
        return;
    }
    let pr = match probe {
        Some(p) => {
            if has_nl_known {
                return;
            }
            p
        }
        None => {
            if find_byte(needle, 0, needle.len(), NL) < needle.len() {
                return;
            }
            make_lit_probe(needle, flags.fold)
        }
    };
    if !flags.fold && pr.has_pair {
        drive_exact_pair_plan(data, needle, pr, flags, limit, sink);
        return;
    }
    if flags.fold && !flags.ascii_fold && needs_uni_fold(needle) {
        if is_ascii(needle) {
            let (want_s, want_k) = needle_sk_flags(needle);
            match pre {
                Some(fn_) => {
                    drive_literal_ascii_sk(
                        data, needle, fn_, pr, want_s, want_k, flags, limit, sink,
                    );
                    return;
                }
                None => {
                    if let Some(fn_) = build_fold_needle(needle) {
                        drive_literal_ascii_sk(
                            data, needle, &fn_, pr, want_s, want_k, flags, limit, sink,
                        );
                        return;
                    }
                }
            }
        } else {
            match pre {
                Some(fn_) => {
                    drive_literal_uni_fold(data, fn_, flags, limit, sink);
                    return;
                }
                None => {
                    if let Some(fn_) = build_fold_needle(needle) {
                        drive_literal_uni_fold(data, &fn_, flags, limit, sink);
                        return;
                    }
                }
            }
        }
    }
    let mut search: usize = 0;
    while search < data.len() {
        let at = find_lit_probe(data, search, data.len(), needle, flags.fold, pr);
        if at >= data.len() {
            break;
        }
        let end = at + needle.len();
        if flags.word && !word_ok(data, at, end) {
            search = at + 1;
            continue;
        }
        search = sink.on_span(data, at, end, flags.spans, limit);
    }
}
